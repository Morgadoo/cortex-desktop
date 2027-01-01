/**
 * The document editor's Markdown: which Tiptap extensions make up a document, and the round
 * trip Markdown → editor content → Markdown. Markdown is the stored source (decision B9); the
 * editor only ever holds a parsed copy of it.
 *
 * No DOM is needed here, so the frame (`frame.ts`) and the unit tests share it. Front matter (a
 * leading `---` block, as Marp decks have) is not something the editor can show, so it is cut
 * off before parsing and put back unchanged. `lossless` tells whether a round trip keeps the
 * document's structure; the frame reports it so the panel can warn before an edit rewrites
 * parts the editor cannot hold (raw HTML, footnotes).
 */
import type { AnyExtension, JSONContent } from '@tiptap/core';
import Image from '@tiptap/extension-image';
import { TaskItem, TaskList } from '@tiptap/extension-list';
import { TableKit } from '@tiptap/extension-table';
import { MarkdownManager } from '@tiptap/markdown';
import StarterKit from '@tiptap/starter-kit';
import { ONLY_TWO_TILDES } from '../../ui/strike';

/** The extensions of a document: what the toolbar can make, plus images already in the Markdown. */
export function documentExtensions(): AnyExtension[] {
  return [
    StarterKit.configure({
      // Markdown has no underline; Ctrl+U would make something the source cannot hold.
      underline: false,
      // Links are edited, not followed: a click inside the frame must not navigate it.
      link: { openOnClick: false, autolink: true, linkOnPaste: true },
    }),
    TaskList,
    TaskItem.configure({ nested: true }),
    TableKit.configure({ table: { resizable: false } }),
    Image.configure({ inline: false }),
  ];
}

let shared: MarkdownManager | null = null;

/** One parser and printer for every document: building one compiles the extensions' rules. */
function manager(): MarkdownManager {
  if (!shared) {
    shared = new MarkdownManager({ extensions: documentExtensions() });
    shared.instance.use(ONLY_TWO_TILDES);
  }
  return shared;
}

const FRONT_MATTER = /^---[ \t]*\r?\n[\s\S]*?\r?\n---[ \t]*(?:\r?\n|$)/;

/** A document split into its front matter (kept verbatim, possibly empty) and the Markdown the editor shows. */
export function splitFrontMatter(markdown: string): { front: string; body: string } {
  const match = FRONT_MATTER.exec(markdown);
  return match ? { front: match[0], body: markdown.slice(match[0].length) } : { front: '', body: markdown };
}

/** The editor's content for a document's Markdown body (front matter already cut off). */
export function fromMarkdown(body: string): JSONContent {
  return manager().parse(body);
}

/** The Markdown of the editor's content, with the front matter put back in front. */
export function toMarkdown(content: JSONContent, front = ''): string {
  // Only the ends are trimmed: blank lines inside a code block are its content.
  const body = manager()
    .serialize(content)
    .replace(/^\n+|\s+$/g, '');
  if (!front) return body ? `${body}\n` : '';
  const head = front.endsWith('\n') ? front : `${front}\n`;
  return body ? `${head}\n${body}\n` : head;
}

/** A document's Markdown after loading it into the editor and saving it again, unchanged. */
export function roundTrip(markdown: string): string {
  const { front, body } = splitFrontMatter(markdown);
  return toMarkdown(fromMarkdown(body), front);
}

/** Markdown as the HTML it renders to, with spacing that does not change what it shows collapsed. */
function rendered(markdown: string): string {
  // The parser's plain lexer and printer: the extensions' own tokens have no HTML printer.
  const { Lexer, Parser } = manager().instance;
  const html = Parser.parse(Lexer.lex(splitFrontMatter(markdown).body, { gfm: true }), { gfm: true });
  return (
    html
      .replace(/\s+/g, ' ')
      .replace(/>\s+</g, '><')
      .replace(/<p>\s*<\/p>/g, '')
      // A loose list (blank lines between items) becomes a tight one: only the spacing changes.
      .replace(/<\/?p>/g, '\u00b6')
      .replace(/\u00b6+/g, '\u00b6')
      .replace(/(<li>)\u00b6|\u00b6(<\/li>|<ul>|<ol>|<ol start="\d+">)/g, '$1$2')
      .trim()
  );
}

/**
 * Whether the editor keeps `markdown`'s structure: its round trip renders to the same HTML.
 * Spelling may change (`_x_` → `*x*`, `*` bullets → `-`); raw HTML, footnotes and anything
 * else the editor turns into text or drops make this false.
 */
export function lossless(markdown: string): boolean {
  const { front, body } = splitFrontMatter(markdown);
  const again = roundTrip(markdown);
  return splitFrontMatter(again).front === front && rendered(again) === rendered(body);
}
