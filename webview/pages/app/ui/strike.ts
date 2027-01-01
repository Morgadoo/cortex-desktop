/**
 * Only `~~` strikes text through. GFM takes a single `~` too, and an answer that says "~4.000 € in
 * winter and ~8.000 € in summer" lost what stood between them. For each `marked` the app has: its
 * own and the document editor's, which is another version.
 */
export const ONLY_TWO_TILDES = {
  tokenizer: {
    // `false` leaves it to marked; no token leaves the character as text.
    del: (src: string): undefined | false => (/^~(?!~)/.test(src) ? undefined : false),
  },
};
