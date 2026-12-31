/**
 * The first, pure half of rendering model output (ui/markdown.ts does the rest): writing blocks
 * and maths are swapped for placeholders, then Markdown becomes an HTML string, not yet
 * sanitised and never inserted here. Pure, so the streaming render's tests can compare a
 * block-by-block conversion with a whole one in Node.
 */
import { marked } from 'marked';
import { ONLY_TWO_TILDES } from './strike';

marked.setOptions({ gfm: true, breaks: false });
marked.use(ONLY_TWO_TILDES);
// The sanitiser takes every input out of model output: a list's boxes go through as a mark, which
// ui/markdown.ts turns into boxes of the app's own.
marked.use({ renderer: { checkbox: ({ checked }) => `<span data-task="${checked ? 'done' : 'open'}"></span>` } });

/** A formula taken out of the text, drawn where its `@@MATHn@@` placeholder is. */
export interface Formula {
  tex: string;
  display: boolean;
}

/**
 * LaTeX in answers: `$$…$$` and `\[…\]` as blocks, `\(…\)` and `$…$` inline (a `$` amount like
 * "$5 and $10" is left alone). Math inside code is untouched. Each formula is swapped for a
 * placeholder before Markdown runs, then rendered as MathML, which WebKit draws natively.
 */
export function extractMath(text: string): { text: string; formulas: Formula[] } {
  const formulas: Formula[] = [];
  const keep = (tex: string, display: boolean) => {
    formulas.push({ tex: tex.trim(), display });
    return `@@MATH${formulas.length - 1}@@`;
  };
  // Code fences and inline code pass through as they are.
  const parts = text.split(/(```[\s\S]*?(?:```|$)|`[^`\n]+`)/g);
  const out = parts.map((part, i) => {
    if (i % 2 === 1) return part;
    return part
      .replace(/\$\$([\s\S]+?)\$\$/g, (_, tex: string) => keep(tex, true))
      .replace(/\\\[([\s\S]+?)\\\]/g, (_, tex: string) => keep(tex, true))
      .replace(/\\\(([\s\S]+?)\\\)/g, (_, tex: string) => keep(tex, false))
      .replace(/(^|[^\\$\w])\$(?!\s)([^$\n]+?)(?<!\s)\$(?![\w$])/g, (whole, lead: string, tex: string) =>
        // Plain amounts ("$5") are not math: a formula has a letter, a backslash or an operator.
        /^[\d.,\s]+$/.test(tex) ? whole : `${lead}${keep(tex, false)}`
      );
  });
  return { text: out.join(''), formulas };
}

/**
 * Takes `:::writing` … `:::` blocks (Open WebUI's writing blocks: a draft to send or publish) out
 * of the text, leaving a placeholder for each. A block still being written runs to the end.
 */
export function extractWriting(text: string): { text: string; blocks: string[] } {
  const blocks: string[] = [];
  const out = text.replace(/^:::writing[^\n]*\n([\s\S]*?)(?:\n:::[ \t]*(?=\n|$)|$(?![\s\S]))/gm, (_, body: string) => {
    blocks.push(body);
    return `\n<div data-writing="${blocks.length - 1}"></div>\n`;
  });
  return { text: out, blocks };
}

/** The HTML Markdown makes of `text` (unsanitised), with the formulas and writing blocks taken out of it. */
export function markdownSource(text: string, options: { breaks?: boolean } = {}): { html: string; math: { formulas: Formula[] }; writing: { blocks: string[] } } {
  const writing = extractWriting(text);
  const math = extractMath(writing.text);
  // `breaks` keeps single line breaks, for documents where lines matter (poems, notes, canvases).
  const html = marked.parse(math.text, { async: false, breaks: options.breaks ?? false }) as string;
  return { html, math, writing };
}
