'use strict';

const { test } = require('node:test');
const assert = require('node:assert/strict');
const path = require('node:path');
const { scan, MAX_CHARS } = require('../lint');
const { characterOffset, within, workspacePath } = require('../compiler');

test('reports UTF-16 ranges in the unsaved source', () => {
  const text = '🌿}\\begin{align}x\\end{equation}';
  const result = scan(text);
  assert.deepEqual(result.issues.map(i => text.slice(i.start, i.end)), ['}', '\\end{equation}']);
  assert.match(result.issues[1].message, /end\{align\}/);
});

test('checks missing ends and braces and caps routine diagnostics', () => {
  assert.equal(scan('\\begin{a}{').issues.length, 2);
  assert.equal(scan('}'.repeat(MAX_CHARS)).issues.length, 50);
  assert.equal(scan('\\begin{note}ok\\end{note}').issues.length, 0);
});

test('ignores comments, control symbols, verbatim, and macro bodies containing environment tokens', () => {
  const text = [
    '%\\documentclass{article}\\end{wrong}', '\\documentclass{report}',
    '\\newcommand{\\opening}{\\begin{tabular}}', '\\% \\{ \\} \\\\ % \\begin{bad}',
    '\\verb*|} %|', '\\begin{minted}{text}', '} % \\begin{bad}', '\\end{minted}',
    '\\begin{verbatim*}', '}', '  \\end{verbatim*}', '\\begin{document}ok\\end{document}'
  ].join('\n');
  assert.deepEqual(scan(text), { main: true, issues: [] });
  assert.equal(scan('% \\documentclass{article}').main, false);
  assert.equal(scan('\\begin{minted}{text}\nunclosed').issues.length, 1);
});

test('maps Unicode compiler columns and rejects sibling directories with a common prefix', () => {
  assert.equal(characterOffset('é🌿a', 3), 3);
  assert.equal(characterOffset('a', 99), 1);
  assert.equal(characterOffset('', 1), 0);
  const root = path.resolve('project');
  assert.equal(within(root, path.join(root, 'parts', 'ch.tex')), true);
  assert.equal(within(root, root + '-two/ch.tex'), false);
});

test('percent escapes in URL targets do not start comments', () => {
  assert.deepEqual(scan('\\href {https://example.test/a%20b}{caption} \\url{a%20b} % }').issues, []);
});

test('canonical included-file paths map back to the open workspace', () => {
  const root = path.resolve('edition');
  const canonicalRoot = path.resolve('storage', 'edition');
  const child = path.toNamespacedPath(path.join(canonicalRoot, 'a.tex'));
  assert.equal(workspacePath({ root, canonicalRoot }, child), path.join(root, 'a.tex'));
  assert.equal(workspacePath({ root, canonicalRoot }, path.resolve('elsewhere', 'a.tex')), undefined);
});

test('loose files can report inherited version pins, workspace folders bound diagnostics', () => {
  const parent = path.resolve('documents');
  const root = path.join(parent, 'edition');
  const state = { root, canonicalRoot: root };
  const pin = path.join(parent, '.rahul-tex-version');
  assert.equal(workspacePath(state, pin), pin);
  assert.equal(workspacePath({ ...state, workspaceRoot: root }, pin), undefined);
  assert.equal(workspacePath(state, path.join(parent, 'other', '.rahul-tex-version')), undefined);
  assert.equal(workspacePath(state, path.join(parent, 'other.tex')), undefined);
});
