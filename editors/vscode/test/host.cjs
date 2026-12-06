// Executed by desktop VS Code inside the disposable test workspace.
'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
const { execFileSync } = require('node:child_process');
const vscode = require('vscode');

async function until(predicate, description) {
  for (let i = 0; i < 120; i++) {
    if (await predicate()) return;
    await new Promise(resolve => setTimeout(resolve, 50));
  }
  assert.fail('Timed out waiting for ' + description);
}

exports.run = async () => {
  const root = process.env.RAHUL_TEX_HOST_TEST_ROOT;
  const { workspace, window, commands, Uri, languages } = vscode;
  assert.ok(root && workspace.workspaceFolders?.length === 1);
  assert.equal(path.relative(await fs.realpath(workspace.workspaceFolders[0].uri.fsPath), await fs.realpath(root)), '');
  assert.ok(workspace.isTrusted);
  const edition = path.join(root, 'edition');
  await fs.mkdir(edition);
  const main = Uri.file(path.join(edition, 'survey.rv'));
  const child = Uri.file(path.join(root, 'chapter.tex'));
  const pdf = path.join(edition, 'survey.pdf');
  const tex = '\\documentclass{article}\n\\begin{document}\\input{chapter}\\end{document}';
  await fs.writeFile(main.fsPath, tex);
  await fs.writeFile(child.fsPath, 'Clear skies.');
  const settings = workspace.getConfiguration('rahulTex', main);
  await settings.update('executablePath', process.env.RAHUL_TEX_HOST_TEST_CLI, vscode.ConfigurationTarget.Global);
  const source = await workspace.openTextDocument(main);
  assert.equal(source.languageId, 'latex');
  await window.showTextDocument(source);
  await commands.executeCommand('rahulTex.check');
  await assert.rejects(fs.stat(pdf), { code: 'ENOENT' });
  const previewTabs = () => window.tabGroups.all.flatMap(g => g.tabs).filter(t =>
    t.input instanceof vscode.TabInputCustom && t.input.viewType === 'vscode.pdfPreview' && path.relative(t.input.uri.fsPath, pdf) === '');
  await commands.executeCommand('rahulTex.buildPreview');
  await until(() => previewTabs().length === 1, 'side-by-side PDF editor');
  assert.ok(window.tabGroups.all.length >= 2);
  const first = await fs.readFile(pdf);
  assert.ok(first.toString('ascii', 0, 5) === '%PDF-');

  const pin = Uri.file(path.join(root, '.rahul-tex-version'));
  const cliVersion = execFileSync(process.env.RAHUL_TEX_HOST_TEST_CLI, ['--version'], { encoding: 'utf8' })
    .trim().replace(/^rahul-tex /, '');
  await fs.writeFile(pin.fsPath, '999.0.0\n');
  for (const command of ['rahulTex.check', 'rahulTex.buildPreview']) {
    await commands.executeCommand(command, main);
    const [diagnostic] = languages.getDiagnostics(pin);
    assert.equal(diagnostic?.code, 'version');
    assert.ok(diagnostic.message.includes('999.0.0') && diagnostic.message.includes(cliVersion));
    assert.equal(diagnostic.range.start.line, 0);
    assert.deepEqual(await fs.readFile(pdf), first);
    assert.equal(previewTabs().length, 1);
  }
  const pinDoc = await workspace.openTextDocument(pin);
  const pinEditor = await window.showTextDocument(pinDoc, vscode.ViewColumn.One);
  await pinEditor.edit(e => e.replace(pinDoc.lineAt(0).range, cliVersion));
  await pinDoc.save();
  await until(() => languages.getDiagnostics(pin).length === 0, 'version pin correction');
  await commands.executeCommand('rahulTex.check', main);
  assert.equal(languages.getDiagnostics(pin).length, 0);

  const chapter = await workspace.openTextDocument(child);
  assert.equal(chapter.languageId, 'latex');
  const editor = await window.showTextDocument(chapter, vscode.ViewColumn.One);
  await editor.edit(e => e.insert(chapter.lineAt(0).range.end, '}'));
  const diagnostics = () => languages.getDiagnostics(child);
  await until(() => diagnostics().some(d => d.source === 'Rahul TeX syntax' && d.range.start.character === 12), 'live warning before save');
  await editor.edit(e => e.replace(chapter.lineAt(0).range, 'é \\unknowncmd'));
  await chapter.save();
  await until(() => diagnostics().some(d => d.source === 'Rahul TeX' && d.range.start.character === 2), 'included-file compiler diagnostic on save');
  await commands.executeCommand('rahulTex.buildPreview');
  assert.deepEqual(await fs.readFile(pdf), first);
  assert.equal(previewTabs().length, 1);

  await editor.edit(e => e.replace(chapter.lineAt(0).range, 'Rain and wind.'));
  await commands.executeCommand('rahulTex.buildPreview');
  assert.ok(!chapter.isDirty);
  assert.notDeepEqual(await fs.readFile(pdf), first);
  await until(() => diagnostics().length === 0, 'stale diagnostics to clear');
  assert.equal(previewTabs().length, 1);
  const expectedDir = path.join(root, 'expected');
  await fs.mkdir(expectedDir);
  const latestText = 'Both previews show this revision.';
  await fs.writeFile(path.join(expectedDir, 'main.tex'), tex);
  await fs.writeFile(path.join(expectedDir, 'chapter.tex'), latestText);
  execFileSync(process.env.RAHUL_TEX_HOST_TEST_CLI, ['build', 'main.tex'], { cwd: expectedDir });
  const expectedPdf = await fs.readFile(path.join(expectedDir, 'main.pdf'));
  await settings.update('rebuildPreviewOnSave', true, vscode.ConfigurationTarget.Workspace);
  await settings.update('checkOnSave', false, vscode.ConfigurationTarget.Workspace);
  const secondMain = Uri.file(path.join(edition, 'other.tex'));
  const secondPdf = path.join(edition, 'other.pdf');
  await fs.writeFile(secondMain.fsPath, tex);
  await commands.executeCommand('rahulTex.buildPreview', secondMain);
  const otherTabs = () => window.tabGroups.all.flatMap(g => g.tabs).filter(t =>
    t.input instanceof vscode.TabInputCustom && path.relative(t.input.uri.fsPath, secondPdf) === '');
  await until(() => otherTabs().length === 1, 'second project preview');
  await window.showTextDocument(chapter, vscode.ViewColumn.One);
  const changeChapter = async text => {
    assert.ok(await editor.edit(e => e.replace(chapter.lineAt(0).range, text)));
    assert.ok(await chapter.save());
  };
  await changeChapter('First revision.');
  await changeChapter(latestText);
  await until(async () => {
    return expectedPdf.equals(await fs.readFile(pdf)) && expectedPdf.equals(await fs.readFile(secondPdf));
  }, 'both open projects to rebuild after saving their shared chapter');
  const good = await fs.readFile(pdf);
  assert.equal(window.activeTextEditor.document.uri.toString(), child.toString());
  assert.equal(previewTabs().length, 1);

  await changeChapter('\\unknowncommand');
  await until(() => diagnostics().filter(d => d.source === 'Rahul TeX').length === 2, 'errors from both open projects');
  assert.deepEqual(await fs.readFile(pdf), good);
  assert.deepEqual(await fs.readFile(secondPdf), good);
  await window.tabGroups.close(otherTabs());
  await until(() => otherTabs().length === 0, 'second preview to close');
  await changeChapter('Only the open preview should change.');
  await until(async () => !(await fs.readFile(pdf)).equals(good), 'remaining preview to recover');
  assert.deepEqual(await fs.readFile(secondPdf), good);
  assert.equal(otherTabs().length, 0);
  assert.equal(window.activeTextEditor.document.uri.toString(), child.toString());

  await settings.update('mainFile', 'edition/survey.rv', vscode.ConfigurationTarget.Workspace);
  await commands.executeCommand('rahulTex.check');
  assert.ok(!languages.getDiagnostics(main).some(d => d.severity === vscode.DiagnosticSeverity.Error));
  await settings.update('executablePath', path.join(root, 'missing-cli'), vscode.ConfigurationTarget.Global);
  await commands.executeCommand('rahulTex.check');
  await until(() => languages.getDiagnostics(main).some(d => d.code === 'cli'), 'missing CLI diagnostic');
  await settings.update('executablePath', process.env.RAHUL_TEX_HOST_TEST_CLI, vscode.ConfigurationTarget.Global);
  await commands.executeCommand('rahulTex.check');
  assert.equal(languages.getDiagnostics(main).length, 0);
  // Record the environment seen by separate CLI processes during a check and a build.
  const recordCache = [
    "const fs = require('node:fs'), path = require('node:path');",
    "fs.appendFileSync('cache-paths', JSON.stringify(process.env.RAHUL_TEX_SESSION_CACHE) + '\\n');",
    "const kind = path.basename(process.argv[1]);",
    "const { status } = require('node:child_process').spawnSync(process.env.RAHUL_TEX_HOST_TEST_CLI, [kind, ...process.argv.slice(2)], { stdio: 'inherit' });",
    "process.exitCode = status ?? 1;"
  ].join('\n');
  for (const kind of ['check', 'build']) await fs.writeFile(path.join(root, kind), recordCache);
  await settings.update('executablePath', process.env.RAHUL_TEX_HOST_TEST_NODE, vscode.ConfigurationTarget.Global);
  await commands.executeCommand('rahulTex.check', main);
  await commands.executeCommand('rahulTex.buildPreview', main);
  const paths = (await fs.readFile(path.join(root, 'cache-paths'), 'utf8')).trim().split('\n').map(value => JSON.parse(value));
  assert.equal(paths.length, 2);
  assert.ok(path.isAbsolute(paths[0]) && (await fs.stat(paths[0])).isDirectory());
  assert.equal(paths[0], paths[1]);

  // A slow executable lets the real command be canceled deterministically on every OS.
  await fs.writeFile(path.join(root, 'check'), "require('node:fs').writeFileSync('started', ''); setTimeout(() => {}, 15000);");
  await settings.update('executablePath', process.env.RAHUL_TEX_HOST_TEST_NODE, vscode.ConfigurationTarget.Global);
  await window.showTextDocument(source, vscode.ViewColumn.One);
  const checking = commands.executeCommand('rahulTex.check', main);
  await until(() => fs.stat(path.join(root, 'started')).then(() => true, () => false), 'slow check to start');
  await commands.executeCommand('rahulTex.cancelCompilation');
  await checking;
  assert.equal(languages.getDiagnostics(main).length, 0);
  await settings.update('executablePath', process.env.RAHUL_TEX_HOST_TEST_CLI, vscode.ConfigurationTarget.Global);
  await commands.executeCommand('rahulTex.buildPreview', main);
  assert.equal(previewTabs().length, 1);
  console.log('PASS: manual commands, live diagnostics, shared-input save builds, preview focus, cancellation and recovery');
};
