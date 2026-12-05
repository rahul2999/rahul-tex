// Install the packaged VSIX, then exercise it with the CLI extracted from its archive.
'use strict';
const path = require('node:path');
const { execFileSync } = require('node:child_process');
const { downloadAndUnzipVSCode, runVSCodeCommand } = require('@vscode/test-electron');
const manifest = require('../../editors/vscode/package.json');

async function test() {
  const [binary] = process.argv.slice(2);
  if (!binary) throw new Error('Provide the path to the unpacked CLI');
  const options = { version: manifest.engines.vscode.replace(/^\^/, ''), cachePath: path.resolve('target/vscode-test') };
  const code = await downloadAndUnzipVSCode(options);
  const extensions = 'target/release-editor/extensions';
  const vsix = 'dist/rahul-tex-' + manifest.version + '.vsix';
  await runVSCodeCommand(['--user-data-dir=target/release-editor/profile', '--extensions-dir=' + extensions,
    '--install-extension', vsix, '--force'], options);
  const installed = path.join(extensions, manifest.publisher + '.' + manifest.name + '-' + manifest.version);
  execFileSync(process.execPath, ['editors/vscode/test/desktop.cjs', code, binary, installed], { stdio: 'inherit' });
}

test().catch(error => { console.error(error); process.exitCode = 1; });
