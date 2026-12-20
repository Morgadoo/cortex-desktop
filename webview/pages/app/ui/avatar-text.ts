/**
 * What an agent's avatar tile shows. An avatar is an emoji or one or two letters; emoji are the
 * system's (the Fluent pack is gone), and a system without an emoji font draws them as an empty
 * box. So an emoji the page cannot draw gives way to the agent's initial, on the same tile.
 */

/** Text with no letter or digit: an emoji or a symbol, which needs a font that has it. */
function isSymbol(text: string): boolean {
  return !/[\p{L}\p{N}]/u.test(text);
}

/** Whether the page draws `text` with a real glyph, cached per text. */
const drawable = new Map<string, boolean>();

/**
 * Draws `text` and a character no font has (a private-use one, which comes out as the empty
 * box) and compares the pixels: the same picture means the text came out as that box too.
 * Without a canvas (tests) the text is taken to show.
 */
function glyphShows(text: string): boolean {
  const known = drawable.get(text);
  if (known !== undefined) return known;
  const canvas = typeof document === 'undefined' ? null : document.createElement('canvas');
  const ctx = canvas?.getContext('2d', { willReadFrequently: true });
  if (!canvas || !ctx) return true;
  canvas.width = canvas.height = 32;
  const pixels = (t: string) => {
    ctx.clearRect(0, 0, 32, 32);
    ctx.font = '24px sans-serif';
    ctx.textBaseline = 'top';
    ctx.fillStyle = '#000';
    ctx.fillText(t, 0, 0);
    return ctx.getImageData(0, 0, 32, 32).data;
  };
  const drawn = pixels(text);
  const missing = pixels('\u{10FFFD}');
  const blank = drawn.every((v) => v === 0);
  const same = drawn.length === missing.length && drawn.every((v, i) => v === missing[i]);
  const shows = !blank && !same;
  drawable.set(text, shows);
  return shows;
}

/**
 * The tile's text for an agent: its avatar when the page can draw it, else the first letter of
 * its name. `shows` decides whether a symbol is drawn (the canvas check in the window).
 */
export function avatarText(avatar: string | undefined, name: string, shows: (text: string) => boolean = glyphShows): string {
  const text = (avatar ?? '').trim();
  const initial = name.trim().charAt(0).toUpperCase() || '?';
  if (!text) return initial;
  return isSymbol(text) && !shows(text) ? initial : text;
}

/** The avatar before a name in plain text (a list option): nothing when the page cannot draw it. */
export function avatarPrefix(avatar: string | undefined, shows: (text: string) => boolean = glyphShows): string {
  const text = (avatar ?? '').trim();
  if (text.startsWith('glyph:')) return '';
  if (text.startsWith('emoji:')) return avatarPrefix(text.slice(6), shows);
  return text && (!isSymbol(text) || shows(text)) ? `${text} ` : '';
}
