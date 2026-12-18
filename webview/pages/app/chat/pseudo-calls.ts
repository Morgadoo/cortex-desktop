/**
 * Tool calls a model wrote as text. On the last step of a turn no tools are offered, and the
 * model library (rig-core, `tools_as_text`) writes the earlier calls into that request as
 * "[called tool NAME with {…}]"; a model sometimes copies the pattern into its answer
 * (openspec motion-and-streaming D10). Such text is never meant for the person, so the answer
 * leaves it out, also while it is still being written. Pure: tested in Node.
 */

const START = /\[called tool [\w.:-]+ with /g;

/** `text` without the "[called tool … with {…}]" pieces in it, whole or still being written. */
export function hidePseudoCalls(text: string): string {
  if (!text.includes('[called tool ')) return text;
  let out = '';
  let from = 0;
  START.lastIndex = 0;
  for (let m = START.exec(text); m; m = START.exec(text)) {
    const end = callEnd(text, m.index + m[0].length);
    out += text.slice(from, m.index);
    // Still being written: everything from it on is hidden for now.
    if (end < 0) return out.trimEnd();
    from = end;
    START.lastIndex = end;
  }
  return out + text.slice(from);
}

/** Where the call that starts its arguments at `at` ends (after its `]`), or -1 when it has not yet. */
function callEnd(text: string, at: number): number {
  if (text[at] !== '{') return text.indexOf(']', at) < 0 ? -1 : text.indexOf(']', at) + 1;
  let depth = 0;
  let quoted = false;
  for (let i = at; i < text.length; i++) {
    const c = text[i];
    if (quoted) {
      if (c === '\\') i++;
      else if (c === '"') quoted = false;
    } else if (c === '"') quoted = true;
    else if (c === '{' || c === '[') depth++;
    else if (c === '}' || c === ']') {
      depth--;
      if (depth === 0) return text[i + 1] === ']' ? i + 2 : i + 1;
    }
  }
  return -1;
}
