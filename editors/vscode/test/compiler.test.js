'use strict';

const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs/promises');
const os = require('node:os');
const path = require('node:path');
const { runCompiler, CliSetupError } = require('../compiler');

async function fixture(t) {
  const root = await fs.mkdtemp(path.join(os.tmpdir(), 'rahul-tex-cli-test-'));
  t.after(() => fs.rm(root, { recursive: true, force: true }));
  return {
    root,
    check: (executable = process.execPath) =>
      runCompiler('check', path.join(root, 'sample.tex'), root, executable, new AbortController().signal)
  };
}

test('an unavailable configured executable reports a setup error with the path', async t => {
  const { root, check } = await fixture(t);
  const missing = path.join(root, 'missing-cli');
  await assert.rejects(check(missing), error => error instanceof CliSetupError && error.message.includes(missing));
});

test('wrong command syntax or an incompatible response points to CLI setup', async t => {
  const { root, check } = await fixture(t);
  // Node runs the file named "check" with the same arguments as the real CLI.
  for (const script of ['process.exit(2)', 'console.log("not a JSON result")']) {
    await fs.writeFile(path.join(root, 'check'), script);
    await assert.rejects(check(), CliSetupError);
  }
});

test('ordinary document errors keep their source location and compiler output', async t => {
  const { root, check } = await fixture(t);
  const error = { file: path.join(root, 'chapter.tex'), line: 2, column: 4, category: 'source', message: 'Unknown command' };
  const result = { ok: false, pdf: null, inputs: [error.file], diagnostics: [error] };
  await fs.writeFile(path.join(root, 'response.json'), JSON.stringify(result));
  await fs.writeFile(path.join(root, 'check'),
    'console.log(JSON.stringify(require("./response.json"))); console.error("compiler detail"); process.exitCode = 1;');
  assert.deepEqual(await check(), { ...result, log: 'compiler detail' });
});

for (const kind of ['build', 'check']) {
  test(kind + ' forwards registry roots in order before the filename', async t => {
    const { root } = await fixture(t);
    const main = path.join(root, 'sample.tex');
    const registries = ['https://first.example/ctan', 'https://second.example'];
    await fs.writeFile(path.join(root, kind),
      'console.log(JSON.stringify({ ok: true, inputs: [], diagnostics: [], pdf: ' +
      JSON.stringify(kind === 'build' ? path.join(root, 'sample.pdf') : null) +
      ' })); console.error(JSON.stringify(process.argv.slice(2)));');
    const { log } = await runCompiler(kind, main, root, process.execPath, new AbortController().signal, registries);
    assert.deepEqual(JSON.parse(log), ['--json', '--project-root', root, '--registry', registries[0], '--registry', registries[1], '--', main]);
  });
}
