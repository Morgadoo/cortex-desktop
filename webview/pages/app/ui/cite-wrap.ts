/**
 * A citation is a chip, which the browser may move to the next line alone: its opening parenthesis
 * then ends a line with nothing after it, or its full stop starts one. Here each chip takes the
 * marks that touch it along (the styles are `.cite-keep`'s).
 */

/** The opening marks at the end of `before`, with a French quote's own space. */
export function opening(before: string): string {
  return /[([{«“‘"'¿¡]+\u00a0?$/.exec(before)?.[0] ?? '';
}

/** The closing marks at the start of `after`. */
export function closing(after: string): string {
  return /^\u00a0?[)\]}»”’"'.,;:!?…]+/.exec(after)?.[0] ?? '';
}

export function keepMarksWithCites(root: ParentNode): void {
  for (const cite of root.querySelectorAll<HTMLElement>('.cite')) {
    const before = cite.previousSibling;
    const after = cite.nextSibling;
    const open = before instanceof Text ? opening(before.data) : '';
    const close = after instanceof Text ? closing(after.data) : '';
    if (!open && !close) continue;
    const keep = document.createElement('span');
    keep.className = 'cite-keep';
    cite.before(keep);
    if (open) (before as Text).data = (before as Text).data.slice(0, -open.length);
    if (close) (after as Text).data = (after as Text).data.slice(close.length);
    keep.append(open, cite, close);
  }
}
