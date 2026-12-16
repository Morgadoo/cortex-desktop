// Types for the part of i18n-source.mjs the interface's tests use (webview/pages/app/core/i18n-rule.test.ts).

/** A piece of interface text built from pieces: where, which rule, and the literal. */
export interface Concatenation {
  line: number;
  rule: 'plus' | 'suffix' | 'count' | 'piece' | 'split';
  text: string;
}

export function concatenations(src: string): Concatenation[];
