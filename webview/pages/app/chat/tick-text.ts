/** The boxes of a Markdown list (`- [ ]`, `- [x]`) in an answer's text. Pure, so it is unit-tested. */

const ITEM = /^([ \t]*(?:>[ \t]*)*(?:[-*+]|\d{1,9}[.)])[ \t]+\[)([ xX])(?=\][ \t]+\S)/;
const FENCE = /^[ \t]*(?:>[ \t]*)*(`{3,}|~{3,})/;

/** Where each box's mark is in `text`, in order. Those in a block of code are not boxes. */
export function boxes(text: string): number[] {
  const found: number[] = [];
  let at = 0;
  let fence = '';
  for (const line of text.split('\n')) {
    const mark = FENCE.exec(line)?.[1];
    if (mark && !fence) fence = mark;
    else if (mark && mark[0] === fence[0] && mark.length >= fence.length) fence = '';
    else if (!fence) {
      const item = ITEM.exec(line);
      if (item) found.push(at + item[1]!.length);
    }
    at += line.length + 1;
  }
  return found;
}

/** `text` with box number `nth` ticked or not. */
export function ticked(text: string, nth: number, on: boolean): string {
  const at = boxes(text)[nth];
  return at === undefined ? text : text.slice(0, at) + (on ? 'x' : ' ') + text.slice(at + 1);
}
