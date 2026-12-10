'use strict';

const { execFile } = require('node:child_process');
const fs = require('node:fs/promises');
const { constants } = require('node:fs');
const path = require('node:path');

const isVersionPin = file => path.basename(file) === '.rahul-tex-version';

function within(folder, file) {
  const relative = path.relative(folder, file);
  return !path.isAbsolute(relative) && relative !== '..' && !relative.startsWith('..' + path.sep);
}

// Rust canonicalizes Windows input files to extended-length paths. Keep the
// editor's workspace spelling so diagnostics and watched documents share a URI.
function workspacePath(state, file) {
  if (within(state.root, file)) return file;
  if (!state.canonicalRoot) return undefined;
  const root = path.toNamespacedPath(state.canonicalRoot);
  const target = path.toNamespacedPath(file);
  if (within(root, target)) return path.join(state.root, path.relative(root, target));
  // A loose document can inherit a pin above its directory. Only accept that named ancestor.
  if (!state.workspaceRoot && isVersionPin(file) && within(path.dirname(target), root)) {
    return path.resolve(state.canonicalRoot, path.relative(root, target));
  }
  return undefined;
}

class CliSetupError extends Error {}

async function executable(setting) {
  if (path.isAbsolute(setting)) return setting;
  if (!setting || /[\\/]/.test(setting)) throw new CliSetupError('Set rahulTex.executablePath to an absolute CLI path or a name on PATH.');
  const name = process.platform === 'win32' && !path.extname(setting) ? setting + '.exe' : setting;
  for (const dir of (process.env.PATH || '').split(path.delimiter)) {
    if (!path.isAbsolute(dir)) continue;
    const file = path.join(dir, name);
    try {
      await fs.access(file, constants.X_OK);
      if ((await fs.stat(file)).isFile()) return file;
    } catch { /* Continue searching PATH. */ }
  }
  throw new CliSetupError('Rahul TeX CLI was not found. Install the CLI or set rahulTex.executablePath to the built executable.');
}

async function runCompiler(kind, main, root, setting, signal, registries = [], cacheDirectory) {
  const program = await executable(setting);
  signal.throwIfAborted();
  const args = [kind, '--json'];
  if (root) args.push('--project-root', root);
  for (const registry of registries) args.push('--registry', registry);
  args.push('--', main);
  const env = { ...process.env, RAHUL_TEX_SESSION_CACHE: cacheDirectory || '' };
  return new Promise((resolve, reject) => {
    execFile(program, args, { env, cwd: root ?? path.dirname(main), signal, windowsHide: true, maxBuffer: 1024 * 1024 }, (error, stdout, stderr) => {
      if (signal.aborted) return reject(signal.reason);
      if (error && error.code !== 1) {
        if (error.code === 'ENOENT' || error.code === 'EACCES') {
          return reject(new CliSetupError('Cannot launch ' + program + '. Check the CLI path and executable permissions.'));
        }
        if (error.code === 2) return reject(new CliSetupError('This CLI needs support for check and --json. Rebuild or update Rahul TeX.'));
        return reject(new Error('Could not run the Rahul TeX CLI: ' + (error.code || error.message)));
      }
      let result;
      try { result = JSON.parse(stdout); } catch { /* Explain incompatible installations below. */ }
      const valid = result && result.ok === !error && Array.isArray(result.inputs) && result.inputs.every(file => typeof file === 'string') && Array.isArray(result.diagnostics) &&
        result.diagnostics.every(d => d && typeof d.file === 'string' && typeof d.message === 'string') &&
        (result.ok ? (kind === 'build' ? result.pdf === main.replace(/\.(tex|rv|md)$/i, '.pdf') : result.pdf === null) : result.diagnostics.length > 0);
      if (!valid) return reject(new CliSetupError('Unexpected compiler result. Check rahulTex.executablePath and use a CLI with check and --json support.'));
      resolve({ ...result, log: stderr.trim() });
    });
  });
}

// CLI columns count Unicode scalars; VS Code ranges count UTF-16 code units.
function characterOffset(line, column) {
  let offset = 0;
  let n = 1;
  for (const ch of line) {
    if (n++ >= column) break;
    offset += ch.length;
  }
  return offset;
}

module.exports = { CliSetupError, runCompiler, characterOffset, within, workspacePath, isVersionPin };
