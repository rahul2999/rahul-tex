'use strict';

// Offsets use UTF-16, matching TextDocument.positionAt. Scan once per typing
// pause. The compiler checks larger documents and project-wide semantics on save.
const MAX_CHARS = 256 * 1024;
const MAX_DIAGNOSTICS = 50;
const literal = new Set(['verbatim', 'verbatim*', 'Verbatim', 'minted', 'lstlisting', 'comment']);

function scan(text) {
  const issues = [];
  const braces = [];
  const environments = [];
  let main = false;
  let urlBrace = -1;
  const tokens = /[\\{}%]/g;
  const command = /[a-zA-Z@]+/y;
  const environment = /\s*\{([a-zA-Z][\w*@-]*)\}/y;
  function report(start, end, message) {
    if (issues.length < MAX_DIAGNOSTICS) issues.push({ start, end, message });
  }

  let token;
  while ((token = tokens.exec(text)) !== null) {
    const start = token.index;
    const ch = token[0];
    if (ch === '%') {
      if (urlBrace >= 0) continue;
      const newline = text.indexOf('\n', tokens.lastIndex);
      tokens.lastIndex = newline < 0 ? text.length : newline + 1;
    } else if (ch === '{') {
      braces.push(start);
    } else if (ch === '}') {
      if (braces.length === urlBrace) urlBrace = -1;
      if (braces.length) braces.pop();
      else report(start, start + 1, 'Closing brace has no opening brace in this file.');
    } else {
      command.lastIndex = tokens.lastIndex;
      const word = command.exec(text);
      if (!word) {
        tokens.lastIndex++; // Escaped control symbol, including %, braces or a backslash.
        continue;
      }
      tokens.lastIndex = command.lastIndex;
      const name = word[0];
      if (name === 'documentclass' && !braces.length) main = true;
      if (urlBrace < 0 && (name === 'url' || name === 'nolinkurl' || name === 'href')) {
        let next = tokens.lastIndex;
        while (next < text.length && /\s/.test(text[next])) next++;
        if (text[next] === '{') urlBrace = braces.length + 1;
      }
      if (name === 'verb') {
        if (text[tokens.lastIndex] === '*') tokens.lastIndex++;
        const delimiter = text[tokens.lastIndex];
        if (delimiter && !/\s/.test(delimiter)) {
          let end = tokens.lastIndex + 1;
          while (end < text.length && text[end] !== delimiter && text[end] !== '\n') end++;
          tokens.lastIndex = text[end] === delimiter ? end + 1 : end;
        }
      }
      if (name !== 'begin' && name !== 'end') continue;
      environment.lastIndex = tokens.lastIndex;
      const match = environment.exec(text);
      if (!match) continue;
      const env = match[1];
      const end = environment.lastIndex;
      tokens.lastIndex = end;
      if (name === 'begin' && literal.has(env)) {
        // A literal environment ends on its own line.
        const closing = new RegExp('^[ \\t]*\\\\end\\{' + env.replace('*', '\\*') + '\\}[ \\t]*(?=%|\\r?$)', 'gm');
        closing.lastIndex = end;
        if (closing.exec(text)) tokens.lastIndex = closing.lastIndex;
        else {
          report(start, end, 'Missing \\end{' + env + '}.');
          break;
        }
      } else if (braces.length === 0) {
        // An environment token in a braced argument may belong to a macro definition.
        if (name === 'begin') environments.push({ start, end, env });
        else {
          const open = environments.pop();
          if (!open) report(start, end, 'No matching \\begin{' + env + '} in this file.');
          else if (open.env !== env) report(start, end, 'Expected \\end{' + open.env + '} here.');
        }
      }
    }
  }
  for (const start of braces) report(start, start + 1, 'Missing closing brace in this file.');
  for (const open of environments) report(open.start, open.end, 'Missing \\end{' + open.env + '}.');
  return { main, issues };
}

module.exports = { scan, MAX_CHARS };
