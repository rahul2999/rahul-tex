// node test/desktop.cjs <VS Code executable> <Rahul TeX CLI> [unpacked extension directory]
'use strict';
const fs = require('node:fs/promises');
const assert = require('node:assert/strict');
const os = require('node:os');
const path = require('node:path');
const { spawn } = require('node:child_process');

async function run() {
  const [code, cli, extension = path.resolve(__dirname, '..')] = process.argv.slice(2);
  if (!code || !cli) throw new Error('Provide the VS Code desktop executable and Rahul TeX CLI paths.');
  const directory = await fs.realpath(await fs.mkdtemp(path.join(os.tmpdir(), 'rahul-tex-host-')));
  const workspace = path.join(directory, 'workspace');
  try {
    await fs.mkdir(workspace);
    const args = ['--user-data-dir=' + path.join(directory, 'profile'), '--extensions-dir=' + path.join(directory, 'extensions'),
      '--extensionDevelopmentPath=' + path.resolve(extension), '--extensionTestsPath=' + path.join(__dirname, 'host.cjs'),
      '--disable-workspace-trust', '--disable-updates', '--skip-welcome', '--skip-release-notes', workspace];
    const env = { ...process.env, RAHUL_TEX_HOST_TEST_ROOT: workspace, RAHUL_TEX_HOST_TEST_NODE: process.execPath, RAHUL_TEX_HOST_TEST_CLI: path.resolve(cli) };
    delete env.ELECTRON_RUN_AS_NODE;
    await new Promise((resolve, reject) => {
      const proc = spawn(code, args, { env, stdio: 'inherit' });
      proc.once('error', reject);
      proc.once('exit', (code, signal) => code === 0 ? resolve() : reject(new Error('VS Code exited with ' + (signal || code))));
    });
    const recorded = await fs.readFile(path.join(workspace, 'cache-paths'), 'utf8');
    const [first] = recorded.trim().split('\n');
    await assert.rejects(fs.stat(JSON.parse(first)), { code: 'ENOENT' });
  } finally {
    await fs.rm(directory, { recursive: true, force: true, maxRetries: 3 });
  }
}
run().catch(error => { console.error(error.message); process.exitCode = 1; });
