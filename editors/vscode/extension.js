'use strict';

const vscode = require('vscode');
const path = require('node:path');
const fs = require('node:fs/promises');
const { scan, MAX_CHARS } = require('./lint');
const { within, characterOffset, runCompiler } = require('./compiler');

const sourceFile = name => /\.(tex|rv)$/i.test(name);
const inputFile = name => /\.(tex|rv|sty|cls|bib|bst)$/i.test(name);
const config = uri => vscode.workspace.getConfiguration('rahulTex', uri);
const folderOf = uri => vscode.workspace.getWorkspaceFolder(uri)?.uri.fsPath;
const debounceMs = 180;

function activate(context) {
  const { workspace, window, languages, commands, Uri } = vscode;
  const add = disposable => context.subscriptions.push(disposable);
  const live = languages.createDiagnosticCollection('Rahul TeX syntax');
  const log = window.createOutputChannel('Rahul TeX');
  const status = window.createStatusBarItem(vscode.StatusBarAlignment.Right, 10);
  status.command = 'rahulTex.buildPreview';
  const projects = new Map();
  const timers = new Map();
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
    if (!within(folder, main) || !sourceFile(main)) throw new Error('rahulTex.mainFile must name a .tex or .rv file in this workspace folder.');
    return main;
  }

  async function selectMain(uri) {
    const folder = folderOf(uri);
    const files = await window.showOpenDialog({
      title: 'Select Main TeX Document', canSelectMany: false,
      defaultUri: Uri.file(folder || path.dirname(uri.fsPath)),
      filters: { 'TeX source': ['tex', 'rv'] }
    });
    if (!files?.length) return;
    const file = files[0].fsPath;
    if (!sourceFile(file) || (folder && !within(folder, file))) throw new Error('Select a .tex or .rv document in this workspace folder.');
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
      projects.set(main, { main, root: folderOf(uri) || path.dirname(main),
        diagnostics: languages.createDiagnosticCollection(), inputs: new Set([main]), stale: false, revision: 0 });
    }
    return projects.get(main);
  }

  function updateStatus() {
    const tab = window.tabGroups.activeTabGroup.activeTab;
    const file = window.activeTextEditor?.document.uri ?? tab?.input?.uri;
    if (file?.scheme === 'file') {
      const states = [...projects.values()].filter(state => state.preview && state.stale &&
        (state.preview.fsPath === file.fsPath || state.inputs.has(file.fsPath)));
      if (states.length === 1) {
        const state = states[0];
        status.text = '$(history) PDF out of date';
        status.tooltip = 'Rebuild the PDF for ' + state.main;
        status.command = { command: 'rahulTex.buildPreview', title: 'Build and Preview', arguments: [Uri.file(state.main)] };
        status.show();
        return;
      }
    }
    status.hide();
  }

  function workspacePath(state, file) {
    if (within(state.root, file)) return file;
    if (state.canonicalRoot && within(state.canonicalRoot, file)) {
      return path.join(state.root, path.relative(state.canonicalRoot, file));
    }
    return undefined;
  }

  async function publish(state, diagnostics, signal) {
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
    if (signal.aborted) return;
    state.diagnostics.clear();
    state.diagnostics.set([...groups.values()]);
  }

  async function saveInputs(doc, state) {
    const dirty = workspace.textDocuments.filter(d => d.isDirty && d.uri.scheme === 'file' && inputFile(d.fileName) && within(state.root, d.fileName));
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

  async function compile(doc, kind, manual) {
    if (!workspace.isTrusted) {
      if (manual) window.showWarningMessage('Trust the workspace to run the Rahul TeX compiler.');
      return;
    }
    const main = await findMain(doc, manual);
    if (!main) return;
    const state = project(main, doc.uri);
    if (state.manual) {
      if (!manual) state.pendingSave = doc;
      else window.setStatusBarMessage('Rahul TeX is already compiling this document', 2000);
      return;
    }
    state.controller?.abort();
    const controller = new AbortController();
    state.controller = controller;
    state.manual = manual;
    try {
      if (manual && !await saveInputs(doc, state)) return;
      state.pendingSave = undefined; // Saves completed above are included in this invocation.
      state.canonicalRoot ??= await fs.realpath(state.root);
      const revision = state.revision;
      const result = await runCompiler(kind, main, state.root, config(doc.uri).get('executablePath'), controller.signal);
      if (controller.signal.aborted) return;
      const inputs = result.inputs.map(file => workspacePath(state, file)).filter(Boolean);
      if (result.ok) state.inputs = new Set([main, ...inputs]);
      else for (const file of inputs) state.inputs.add(file);
      if (result.log) log.appendLine(result.log);
      if (state.revision === revision) await publish(state, result.diagnostics, controller.signal);
      if (controller.signal.aborted) return;
      if (result.ok && kind === 'build') {
        await openPreview(state, result.pdf);
        state.stale = state.revision !== revision || workspace.textDocuments.some(d => d.isDirty && state.inputs.has(d.fileName));
      } else if (!result.ok) {
        state.stale = true;
        if (manual) window.showWarningMessage('Rahul TeX found an error. See Problems.' + (state.preview ? ' The preview shows the last successful build.' : ''));
      } else if (manual) {
        window.setStatusBarMessage('$(check) Rahul TeX check passed', 2500);
      }
    } catch (error) {
      if (!controller.signal.aborted) {
        state.stale = true;
        await publish(state, [{ file: main, category: 'cli', message: error.message }], controller.signal);
        log.appendLine(error.message);
        if (manual) window.showErrorMessage(error.message);
      }
    } finally {
      if (state.controller === controller) {
        state.controller = undefined;
        state.manual = false;
        const pending = state.pendingSave;
        state.pendingSave = undefined;
        if (pending && !pending.isClosed && !controller.signal.aborted) {
          compile(pending, 'check', false).catch(e => log.appendLine(e.message));
        }
      }
      updateStatus();
    }
  }

  function command(id, handler) {
    add(commands.registerCommand('rahulTex.' + id, async uri => {
      try {
        let doc = uri instanceof Uri ? await workspace.openTextDocument(uri) : window.activeTextEditor?.document;
        if (doc?.isUntitled && doc.languageId === 'latex') {
          if (!await doc.save()) return;
          doc = window.activeTextEditor?.document;
        }
        if (!doc || doc.uri.scheme !== 'file' || !inputFile(doc.fileName)) {
          window.showInformationMessage('Open a saved .tex or .rv document, or a project input.');
          return;
        }
        return await handler(doc);
      } catch (error) { window.showErrorMessage(error.message); }
    }));
  }
  command('buildPreview', doc => compile(doc, 'build', true));
  command('check', doc => compile(doc, 'check', true));
  command('selectMain', doc => selectMain(doc.uri));

  add(workspace.onDidOpenTextDocument(liveLint));
  add(workspace.onDidChangeTextDocument(({ document: doc, contentChanges }) => {
    if (!contentChanges.length) return;
    liveLint(doc);
    if (doc.uri.scheme !== 'file' || !inputFile(doc.fileName)) return;
    for (const state of projects.values()) {
      if (!state.inputs.has(doc.fileName)) continue;
      state.revision++;
      state.stale = true;
      state.diagnostics.delete(doc.uri);
      if (!state.manual) state.controller?.abort();
    }
    updateStatus();
  }));
  add(workspace.onDidSaveTextDocument(doc => {
    if (doc.uri.scheme === 'file' && inputFile(doc.fileName) && config(doc.uri).get('checkOnSave')) {
      compile(doc, 'check', false).catch(e => log.appendLine(e.message));
    }
  }));
  function releaseClosedProjects() {
    const tabs = window.tabGroups.all.flatMap(group => group.tabs);
    for (const [main, state] of projects) {
      if (state.preview && !tabs.some(tab => tab.input instanceof vscode.TabInputCustom &&
          tab.input.uri.toString() === state.preview.toString())) state.preview = undefined;
      if (state.manual || state.preview || workspace.textDocuments.some(d => state.inputs.has(d.fileName))) continue;
      state.controller?.abort();
      state.diagnostics.dispose();
      projects.delete(main);
    }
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
      state.controller?.abort();
      state.diagnostics.dispose();
    }
    projects.clear();
    updateStatus();
  }
  add(workspace.onDidChangeConfiguration(event => {
    if (event.affectsConfiguration('rahulTex.mainFile') || event.affectsConfiguration('rahulTex.executablePath')) clearProjects();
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

module.exports = { activate };
