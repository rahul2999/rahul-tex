'use strict';

const vscode = require('vscode');
const path = require('node:path');
const os = require('node:os');
const fs = require('node:fs/promises');
const { scan, MAX_CHARS } = require('./lint');
const { within, workspacePath, characterOffset, runCompiler, CliSetupError, isVersionPin } = require('./compiler');

const sourceFile = name => /\.(tex|rv|md)$/i.test(name);
const inputFile = name => isVersionPin(name) || /\.(tex|rv|md|sty|cls|bib|bst)$/i.test(name);
const config = uri => vscode.workspace.getConfiguration('rahulTex', uri);
const folderOf = uri => vscode.workspace.getWorkspaceFolder(uri)?.uri.fsPath;
const debounceMs = 180;

let sessionCache;

function packageCache() {
  sessionCache ??= fs.mkdtemp(path.join(os.tmpdir(), 'rahul-tex-packages-')).catch(() => undefined);
  return sessionCache;
}

async function deactivate() {
  const directory = await sessionCache;
  sessionCache = undefined;
  if (directory) await fs.rm(directory, { recursive: true, force: true, maxRetries: 3 }).catch(() => {});
}

function activate(context) {
  const { workspace, window, languages, commands, Uri } = vscode;
  const add = disposable => context.subscriptions.push(disposable);
  const live = languages.createDiagnosticCollection('Rahul TeX syntax');
  const log = window.createOutputChannel('Rahul TeX', { log: true });
  const status = window.createStatusBarItem(vscode.StatusBarAlignment.Right, 10);
  status.name = 'Rahul TeX compilation';
  const projects = new Map();
  const timers = new Map();
  const assetWatchers = new Map();
  add(live);
  add(log);
  add(status);

  function liveLint(doc) {
    const key = doc.uri.toString();
    clearTimeout(timers.get(key));
    timers.delete(key);
    if (doc.languageId !== 'latex' || !config(doc.uri).get('lintOnType') ||
        doc.offsetAt(doc.lineAt(doc.lineCount - 1).range.end) > MAX_CHARS) {
      live.delete(doc.uri);
      return;
    }
    timers.set(key, setTimeout(() => {
      timers.delete(key);
      if (doc.isClosed) return;
      const diagnostics = scan(doc.getText()).issues.map(issue => {
        const range = new vscode.Range(doc.positionAt(issue.start), doc.positionAt(issue.end));
        const diagnostic = new vscode.Diagnostic(range, issue.message, vscode.DiagnosticSeverity.Warning);
        diagnostic.source = 'Rahul TeX syntax';
        return diagnostic;
      });
      live.set(doc.uri, diagnostics);
    }, debounceMs));
  }

  function mainSetting(uri) {
    const folder = folderOf(uri);
    const setting = config(uri).get('mainFile');
    if (!folder || !setting) return undefined;
    const main = path.resolve(folder, setting);
    if (!within(folder, main) || !sourceFile(main)) throw new Error('rahulTex.mainFile must name a .tex, .rv or .md file in this workspace folder.');
    return main;
  }

  async function selectMain(uri) {
    const folder = folderOf(uri);
    const files = await window.showOpenDialog({
      title: 'Select Main Document', canSelectMany: false,
      defaultUri: Uri.file(folder || path.dirname(uri.fsPath)),
      filters: { 'Document source': ['tex', 'rv', 'md'] }
    });
    if (!files?.length) return;
    const file = files[0].fsPath;
    if (!sourceFile(file) || (folder && !within(folder, file))) throw new Error('Select a .tex, .rv or .md document in this workspace folder.');
    if (folder) {
      const relative = path.relative(folder, file).split(path.sep).join('/');
      await config(uri).update('mainFile', relative, workspace.workspaceFolders.length > 1 ?
        vscode.ConfigurationTarget.WorkspaceFolder : vscode.ConfigurationTarget.Workspace);
    }
    return file;
  }

  async function findMain(doc, ask) {
    const selected = mainSetting(doc.uri);
    if (selected) return selected;
    if (/\.md$/i.test(doc.fileName)) return doc.fileName;
    if (sourceFile(doc.fileName)) {
      // Only inspect the preamble when identifying an entry point.
      const end = doc.positionAt(Math.min(64 * 1024, doc.offsetAt(doc.lineAt(doc.lineCount - 1).range.end)));
      const preamble = doc.getText(new vscode.Range(new vscode.Position(0, 0), end));
      if (scan(preamble).main) return doc.fileName;
    }
    const parents = [...projects.values()].filter(state => state.inputs.has(doc.fileName));
    if (parents.length === 1) return parents[0].main;
    return ask ? selectMain(doc.uri) : undefined;
  }

  function project(main, uri) {
    if (!projects.has(main)) {
      const workspaceRoot = folderOf(uri);
      projects.set(main, { main, workspaceRoot, root: workspaceRoot ?? path.dirname(main),
        diagnostics: languages.createDiagnosticCollection(), inputs: new Set([main]), stale: false, revision: 0 });
    }
    return projects.get(main);
  }

  let cancelTarget;
  function updateStatus() {
    const tab = window.tabGroups.activeTabGroup.activeTab;
    const file = window.activeTextEditor?.document.uri ?? tab?.input?.uri;
    const related = file?.scheme === 'file' ? [...projects.values()].filter(state =>
      state.preview?.fsPath === file.fsPath || state.inputs.has(file.fsPath)) : [];
    const running = related.filter(state => state.job?.manual);
    const target = running.length === 1 ? running[0].main : undefined;
    if (cancelTarget !== target) {
      cancelTarget = target;
      commands.executeCommand('setContext', 'rahulTex.canCancel', Boolean(target));
    }
    if (target) {
      status.text = running[0].job.kind === 'build' ? '$(sync~spin) Building PDF' : '$(sync~spin) Checking TeX';
      status.tooltip = 'Cancel compilation of ' + target;
      status.command = { command: 'rahulTex.cancelCompilation', title: 'Cancel Compilation', arguments: [target] };
      status.show();
      return;
    }
    const stale = related.filter(state => state.preview && state.stale);
    if (stale.length === 1) {
      status.text = '$(history) PDF out of date';
      status.tooltip = 'Rebuild the PDF for ' + stale[0].main;
      status.command = { command: 'rahulTex.buildPreview', title: 'Build and Preview', arguments: [Uri.file(stale[0].main)] };
      status.show();
      return;
    }
    status.hide();
  }

  // Watch files the CLI actually consumed, including graphics and project fonts.
  // A shared directory needs one watcher even when several documents use its assets.
  function syncAssetWatchers() {
    const directories = new Set();
    for (const state of projects.values()) {
      for (const file of state.inputs) if (!inputFile(file)) directories.add(path.dirname(file));
    }
    for (const [directory, watcher] of assetWatchers) {
      if (!directories.has(directory)) {
        watcher.dispose();
        assetWatchers.delete(directory);
      }
    }
    for (const directory of directories) {
      if (assetWatchers.has(directory)) continue;
      const watcher = workspace.createFileSystemWatcher(new vscode.RelativePattern(Uri.file(directory), '*'));
      watcher.onDidCreate(assetChanged);
      watcher.onDidChange(assetChanged);
      watcher.onDidDelete(assetChanged);
      assetWatchers.set(directory, watcher);
    }
  }

  function assetChanged(uri) {
    if (!workspace.isTrusted || inputFile(uri.fsPath)) return;
    for (const state of projects.values()) {
      if (!state.inputs.has(uri.fsPath)) continue;
      state.revision++;
      state.stale = true;
      if (saveAction(state)) scheduleSave(state);
    }
    updateStatus();
  }

  function hasUnsavedInputs(state) {
    return workspace.textDocuments.some(doc => doc.isDirty && state.inputs.has(doc.fileName));
  }

  async function publish(state, diagnostics, signal, revision) {
    const groups = new Map();
    for (const entry of diagnostics) {
      const origin = workspacePath(state, entry.file);
      const target = origin && inputFile(origin) ? origin : state.main;
      const uri = Uri.file(target);
      let range = new vscode.Range(0, 0, 0, 0);
      if (target === origin && Number.isInteger(entry.line) && Number.isInteger(entry.column)) {
        try {
          const doc = await workspace.openTextDocument(uri);
          const row = Math.max(0, Math.min(entry.line - 1, doc.lineCount - 1));
          const text = doc.lineAt(row).text;
          const start = characterOffset(text, entry.column);
          const width = start < text.length && text.codePointAt(start) > 0xffff ? 2 : 1;
          range = new vscode.Range(row, start, row, Math.min(text.length, start + width));
        } catch { /* Missing inputs can still be displayed in Problems. */ }
      }
      const diagnostic = new vscode.Diagnostic(range, entry.message, vscode.DiagnosticSeverity.Error);
      diagnostic.source = 'Rahul TeX';
      diagnostic.code = entry.category;
      if (!groups.has(target)) groups.set(target, [uri, []]);
      groups.get(target)[1].push(diagnostic);
    }
    // A save build reads disk even if the user has already started typing again.
    if (signal.aborted || state.revision !== revision || hasUnsavedInputs(state)) return;
    state.diagnostics.clear();
    state.diagnostics.set([...groups.values()]);
  }

  async function saveInputs(doc, state) {
    const dirty = workspace.textDocuments.filter(d => d.isDirty && d.uri.scheme === 'file' &&
      (state.inputs.has(d.fileName) || (inputFile(d.fileName) && within(state.root, d.fileName))));
    const others = dirty.filter(d => d !== doc && d.fileName !== state.main);
    if (others.length) {
      const choice = await window.showWarningMessage('Save ' + others.length + ' other edited TeX project input(s) before compiling?', { modal: true }, 'Save Inputs');
      if (choice !== 'Save Inputs') return false;
    }
    for (const d of dirty) if (!await d.save()) return false;
    return true;
  }

  async function openPreview(state, pdf) {
    const uri = Uri.file(pdf);
    const existing = window.tabGroups.all.find(group => group.tabs.some(tab =>
      tab.input instanceof vscode.TabInputCustom && tab.input.viewType === 'vscode.pdfPreview' &&
      tab.input.uri.toString() === uri.toString()));
    await commands.executeCommand('vscode.openWith', uri, 'vscode.pdfPreview', {
      viewColumn: existing?.viewColumn ?? vscode.ViewColumn.Beside, preserveFocus: true, preview: false
    });
    state.preview = uri;
  }

  function saveAction(state) {
    const options = config(Uri.file(state.main));
    if (state.preview && options.get('rebuildPreviewOnSave')) return 'build';
    if (options.get('checkOnSave')) return 'check';
  }

  function scheduleSave(state) {
    clearTimeout(state.saveTimer);
    state.pendingSave = true;
    if (state.commandPending || state.job) return;
    state.saveTimer = setTimeout(() => {
      state.pendingSave = false;
      const kind = saveAction(state);
      if (kind && workspace.isTrusted) startCompiler(state, kind, false);
    }, debounceMs);
  }

  async function saved(doc) {
    if (!workspace.isTrusted || doc.uri.scheme !== 'file' || !inputFile(doc.fileName)) return;
    // Markdown saves participate after a user selects or compiles the document.
    if (/\.md$/i.test(doc.fileName) && !projects.has(doc.fileName) && mainSetting(doc.uri) !== doc.fileName) return;
    if (isVersionPin(doc.fileName)) {
      // A newly created pin is not yet in the compiler's list of known inputs.
      for (const state of projects.values()) {
        const applies = state.inputs.has(doc.fileName) ||
          (within(path.dirname(doc.fileName), state.main) && (!state.workspaceRoot || within(state.workspaceRoot, doc.fileName)));
        if (applies && saveAction(state)) {
          scheduleSave(state);
        }
      }
      return;
    }
    const targets = new Set();
    for (const state of projects.values()) {
      if (state.inputs.has(doc.fileName) && state.preview && config(Uri.file(state.main)).get('rebuildPreviewOnSave')) {
        targets.add(state);
      }
    }
    if (config(doc.uri).get('checkOnSave') || config(doc.uri).get('rebuildPreviewOnSave')) {
      const main = await findMain(doc, false);
      if (main) {
        const state = projects.get(main);
        if (config(Uri.file(main)).get('checkOnSave') || state?.commandPending) targets.add(state ?? project(main, doc.uri));
      }
    }
    for (const state of targets) scheduleSave(state);
  }

  async function compile(doc, kind) {
    if (!workspace.isTrusted) {
      window.showWarningMessage('Trust the workspace to run the Rahul TeX compiler.');
      return;
    }
    const main = await findMain(doc, true);
    if (!main) return;
    const state = project(main, doc.uri);
    if (state.commandPending) {
      window.setStatusBarMessage('Rahul TeX is already compiling this document', 2000);
      return;
    }
    state.commandPending = true;
    clearTimeout(state.saveTimer);
    try {
      const active = state.job;
      if (active?.kind === kind && active.revision === state.revision && !active.controller.signal.aborted &&
          !state.pendingSave && !hasUnsavedInputs(state)) {
        active.manual = true;
        updateStatus();
        await active.done;
        return;
      }
      if (active?.kind === 'check') active.controller.abort();
      await active?.done;
      if (projects.get(main) !== state || !await saveInputs(doc, state)) return;
      if (projects.get(main) !== state) return;
      state.pendingSave = false;
      await startCompiler(state, kind, true);
    } finally {
      state.commandPending = false;
      if (projects.get(main) === state && state.pendingSave) scheduleSave(state);
      releaseClosedProjects();
    }
  }

  function startCompiler(state, kind, manual) {
    const job = { kind, manual, revision: state.revision, controller: new AbortController() };
    state.job = job;
    updateStatus();
    job.done = run(state, job).finally(() => {
      state.job = undefined;
      if (projects.get(state.main) === state && state.pendingSave && !state.commandPending) scheduleSave(state);
      updateStatus();
    });
    return job.done;
  }

  async function run(state, job) {
    const { kind, revision, controller: { signal } } = job;
    const { main } = state;
    try {
      state.canonicalRoot ??= await fs.realpath(state.root);
      const uri = Uri.file(main);
      const settings = config(uri);
      const result = await runCompiler(kind, main, state.workspaceRoot, settings.get('executablePath'), signal, settings.get('registries'), await packageCache());
      if (signal.aborted) return;
      const inputs = result.inputs.map(file => workspacePath(state, file)).filter(Boolean);
      if (result.ok) state.inputs = new Set([main, ...inputs]);
      else for (const file of inputs) state.inputs.add(file);
      syncAssetWatchers();
      if (result.log) log.warn(result.log);
      if (!result.ok) {
        for (const entry of result.diagnostics) log.error('[' + kind + '] ' + entry.file + ': ' + entry.message);
      } else if (job.manual) {
        log.info(kind === 'build' ? 'Wrote ' + result.pdf : 'Checked ' + main);
      }
      await publish(state, result.diagnostics, signal, revision);
      if (signal.aborted) return;
      if (result.ok && kind === 'build') {
        // The built-in PDF viewer watches the file. Only a manual build opens a tab.
        if (job.manual) await openPreview(state, result.pdf);
        state.stale = state.revision !== revision || hasUnsavedInputs(state);
      } else if (!result.ok) {
        state.stale = true;
        if (job.manual) {
          const pin = result.diagnostics.find(entry => entry.category === 'version');
          const message = (pin?.message ?? 'Rahul TeX found an error.') +
            (state.preview ? ' The preview shows the last successful build.' : '');
          const actions = pin ? ['Show Problems', 'Configure CLI'] : ['Show Problems'];
          window.showWarningMessage(message, ...actions).then(choice => {
            if (choice === 'Show Problems') commands.executeCommand('workbench.actions.view.problems');
            if (choice === 'Configure CLI') commands.executeCommand('workbench.action.openSettings', 'rahulTex.executablePath');
          });
        }
      } else if (job.manual) {
        window.setStatusBarMessage('$(check) Rahul TeX check passed', 2500);
      }
    } catch (error) {
      if (signal.aborted) return;
      state.stale = true;
      await publish(state, [{ file: main, category: 'cli', message: error.message }], signal, revision);
      log.error('[' + kind + '] ' + main + '\n' + error.message);
      if (job.manual) {
        const actions = error instanceof CliSetupError ? ['Configure CLI', 'Show Output'] : ['Show Output'];
        window.showErrorMessage(error.message, ...actions).then(choice => {
          if (choice === 'Configure CLI') commands.executeCommand('workbench.action.openSettings', 'rahulTex.executablePath');
          if (choice === 'Show Output') log.show(true);
        });
      }
    }
  }

  function command(id, handler) {
    add(commands.registerCommand('rahulTex.' + id, async uri => {
      try {
        let doc = uri instanceof Uri ? await workspace.openTextDocument(uri) : window.activeTextEditor?.document;
        if (doc?.isUntitled && ['latex', 'markdown'].includes(doc.languageId)) {
          if (!await doc.save()) return;
          doc = window.activeTextEditor?.document;
        }
        if (!doc || doc.uri.scheme !== 'file' || !inputFile(doc.fileName)) {
          window.showInformationMessage('Open a saved .tex, .rv or .md document, or a project input.');
          return;
        }
        return await handler(doc);
      } catch (error) { window.showErrorMessage(error.message); }
    }));
  }
  command('buildPreview', doc => compile(doc, 'build'));
  command('check', doc => compile(doc, 'check'));
  add(commands.registerCommand('rahulTex.showOutput', () => log.show(true)));
  add(commands.registerCommand('rahulTex.cancelCompilation', (main = cancelTarget) => {
    const state = projects.get(main);
    if (state?.job?.manual) {
      state.job.controller.abort();
      window.setStatusBarMessage('Rahul TeX compilation canceled', 2500);
    }
  }));
  command('selectMain', doc => selectMain(doc.uri));

  add(workspace.onDidOpenTextDocument(liveLint));
  add(workspace.onDidChangeTextDocument(({ document: doc, contentChanges }) => {
    if (!contentChanges.length) return;
    liveLint(doc);
    if (doc.uri.scheme !== 'file') return;
    for (const state of projects.values()) {
      if (!state.inputs.has(doc.fileName)) continue;
      state.revision++;
      state.stale = true;
      state.diagnostics.delete(doc.uri);
      if (!state.commandPending && state.job?.kind === 'check') state.job.controller.abort();
    }
    updateStatus();
  }));
  add(workspace.onDidSaveTextDocument(doc => {
    saved(doc).catch(error => log.error(error.message));
  }));
  function releaseClosedProjects() {
    const tabs = window.tabGroups.all.flatMap(group => group.tabs);
    for (const [main, state] of projects) {
      if (state.preview && !tabs.some(tab => tab.input instanceof vscode.TabInputCustom &&
          tab.input.uri.toString() === state.preview.toString())) state.preview = undefined;
      if (state.commandPending || state.preview || workspace.textDocuments.some(d => state.inputs.has(d.fileName))) continue;
      state.job?.controller.abort();
      clearTimeout(state.saveTimer);
      state.diagnostics.dispose();
      projects.delete(main);
    }
    syncAssetWatchers();
    updateStatus();
  }
  add(window.tabGroups.onDidChangeTabs(releaseClosedProjects));
  add(workspace.onDidCloseTextDocument(doc => {
    clearTimeout(timers.get(doc.uri.toString()));
    timers.delete(doc.uri.toString());
    live.delete(doc.uri);
    releaseClosedProjects();
  }));
  function clearProjects() {
    for (const state of projects.values()) {
      clearTimeout(state.saveTimer);
      state.job?.controller.abort();
      state.diagnostics.dispose();
    }
    projects.clear();
    syncAssetWatchers();
    updateStatus();
  }
  add(workspace.onDidChangeConfiguration(event => {
    if (event.affectsConfiguration('rahulTex.mainFile') || event.affectsConfiguration('rahulTex.executablePath') || event.affectsConfiguration('rahulTex.registries')) clearProjects();
    if (event.affectsConfiguration('rahulTex.lintOnType')) workspace.textDocuments.forEach(liveLint);
  }));
  add(workspace.onDidChangeWorkspaceFolders(clearProjects));
  add(window.onDidChangeActiveTextEditor(updateStatus));
  add({ dispose() {
    for (const timer of timers.values()) clearTimeout(timer);
    clearProjects();
  } });
  workspace.textDocuments.forEach(liveLint);
}

module.exports = { activate, deactivate };
