/** Source decorations and UTF-8 edits for the local Markdown editor. */
import { autocompletion, type CompletionContext } from '@codemirror/autocomplete';
import { defaultKeymap, history, historyKeymap } from '@codemirror/commands';
import { markdown } from '@codemirror/lang-markdown';
import { EditorState, type Range } from '@codemirror/state';
import { Decoration, EditorView, keymap, WidgetType } from '@codemirror/view';
import { parser } from '@lezer/markdown';
import type { VaultTree } from '../core/generated/ipc';

export function sourcePatch(original: string, draft: string) {
  // CodeMirror represents every line break as one position. Map only the
  // changed range back to the original, including BOM and mixed line endings.
  const before = Array.from(original.replace(/\r\n?/g, '\n'));
  const after = Array.from(draft);
  let first = 0;
  while (first < before.length && before[first] === after[first]) first++;
  if (first === before.length && first === after.length) return null;
  let last = before.length;
  let until = after.length;
  while (last > first && until > first && before[last - 1] === after[until - 1]) {
    last--;
    until--;
  }
  const bytes = new TextEncoder();
  const raw = original.match(/\r\n|./gsu) ?? [];
  const start = bytes.encode(raw.slice(0, first).join('')).length;
  return { start, end: start + bytes.encode(raw.slice(first, last).join('')).length, text: after.slice(first, until).join('') };
}

export function completions(context: CompletionContext, tree: VaultTree) {
  const wiki = context.matchBefore(/\[\[[^[\]\n|#]*$/);
  if (wiki) {
    const suffix = context.state.sliceDoc(context.pos, context.pos + 2).match(/^\]{0,2}/)?.[0] ?? '';
    return {
      from: wiki.from + 2,
      options: tree.paths.map((path) => {
        const label = path.slice(0, -3);
        return { label, apply: label + ']]'.slice(suffix.length) };
      }),
    };
  }
  const tag = context.matchBefore(/(?:^|\s)#[\p{L}\p{N}_/-]*$/u);
  return tag ? { from: tag.from + tag.text.indexOf('#') + 1, options: tree.tags.map((label) => ({ label })) } : null;
}

type Mark = { from: number; to: number; kind: string };
export function marks(text: string) {
  const result: Mark[] = [];
  const excluded: Mark[] = [];
  parser.parse(text).iterate({
    enter({ name, from, to }) {
      if (/^(InlineCode|FencedCode|CodeBlock|Escape|Image|Link)$/.test(name)) {
        excluded.push({ from, to, kind: name });
        if (name === 'Image') result.push({ from, to, kind: 'embed' });
        return false;
      }
      const kind = /^(ATX|Setext)Heading/.test(name) ? 'heading' : name === 'StrongEmphasis' ? 'bold' : name === 'Emphasis' ? 'italic' : /^(HeaderMark|EmphasisMark)$/.test(name) ? 'syntax' : '';
      if (kind) result.push({ from, to, kind });
      return undefined;
    },
  });
  let skip = 0;
  for (const match of text.matchAll(/%%[\s\S]*?%%|!?\[\[[^\]\n]+\]\]|==[^\n]+?==|^>\s*\[![\w-]+\].*$|(?<![\p{L}\p{N}_/\\])#[\p{L}\p{N}_/-]+/gmu)) {
    const [raw] = match;
    const from = match.index;
    while ((excluded[skip]?.to ?? Infinity) <= from) skip++;
    if ((excluded[skip]?.from ?? Infinity) <= from) continue;
    if (/^#\p{N}+$/u.test(raw)) continue;
    const kind = raw.startsWith('!') ? 'embed' : raw.startsWith('[') ? 'wiki' : raw.startsWith('#') ? 'tag' : raw.startsWith('>') ? 'callout' : raw.startsWith('=') ? 'highlight' : 'comment';
    result.push({ from, to: from + raw.length, kind });
  }
  return result;
}

class Embed extends WidgetType {
  constructor(
    readonly raw: string,
    readonly render: (raw: string, el: HTMLElement) => void
  ) {
    super();
  }
  toDOM() {
    const el = document.createElement('span');
    el.className = 'note-embed';
    el.textContent = this.raw;
    this.render(this.raw, el);
    return el;
  }
}

export function noteEditor(parent: HTMLElement, doc: string, reading: boolean, tree: () => VaultTree, change: (draft: string) => void, follow: (raw: string, el?: HTMLElement) => void) {
  function decorate(state: EditorState) {
    const text = state.doc.toString();
    const ranges: Range<Decoration>[] = [];
    for (const { from, to, kind } of marks(text)) {
      const raw = text.slice(from, to);
      if (reading && kind === 'embed') {
        ranges.push(Decoration.replace({ widget: new Embed(raw, follow) }).range(from, to));
        continue;
      }
      const attributes = kind === 'wiki' || kind === 'embed' ? { 'data-wiki': raw } : undefined;
      ranges.push(Decoration.mark({ class: `note-${kind}`, attributes }).range(from, to));
      if (reading && (kind === 'wiki' || kind === 'highlight')) {
        const prefix = kind === 'wiki' ? Math.max(2, raw.indexOf('|') + 1) : 2;
        ranges.push(Decoration.replace({}).range(from, from + prefix), Decoration.replace({}).range(to - 2, to));
      }
    }
    return Decoration.set(ranges, true);
  }
  return new EditorView({
    parent,
    doc,
    extensions: [
      EditorView.cspNonce.of(document.querySelector<HTMLStyleElement>('#notes-style')?.nonce ?? ''),
      markdown(),
      EditorView.lineWrapping,
      EditorState.readOnly.of(reading),
      EditorView.editable.of(!reading),
      EditorView.decorations.compute(['doc'], decorate),
      EditorView.domEventHandlers({
        click(event) {
          const raw = (event.target as Element).closest<HTMLElement>('[data-wiki]')?.dataset.wiki;
          if (raw) follow(raw);
          return !!raw;
        },
      }),
      history(),
      keymap.of([...defaultKeymap, ...historyKeymap]),
      autocompletion({ override: [(context) => completions(context, tree())] }),
      EditorView.updateListener.of((update) => {
        if (update.docChanged) change(update.state.doc.toString());
      }),
    ],
  });
}
