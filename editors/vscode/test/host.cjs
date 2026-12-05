// Executed by desktop VS Code inside the disposable test workspace.
'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const path = require('node:path');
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
  await settings.update('mainFile', 'edition/survey.rv', vscode.ConfigurationTarget.Workspace);
  await commands.executeCommand('rahulTex.check');
  assert.ok(!languages.getDiagnostics(main).some(d => d.severity === vscode.DiagnosticSeverity.Error));
  await settings.update('executablePath', path.join(root, 'missing-cli'), vscode.ConfigurationTarget.Global);
  await commands.executeCommand('rahulTex.check');
  await until(() => languages.getDiagnostics(main).some(d => d.code === 'cli'), 'missing CLI diagnostic');
  await settings.update('executablePath', process.env.RAHUL_TEX_HOST_TEST_CLI, vscode.ConfigurationTarget.Global);
  await commands.executeCommand('rahulTex.check');
  assert.equal(languages.getDiagnostics(main).length, 0);
  console.log('PASS: .rv/.tex language, check, preview, live lint, chapter errors, recovery and tab reuse');
};
