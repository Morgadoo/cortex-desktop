/** The files, chats and artifacts a sent message carries, as chips under its text instead of the markup. */
import { h } from '../ui/h';
import { icon } from '../ui/icons';
import { unquoted } from './attachment-block';

/** `text` without its attachments, and a chip for each; the app's own words in a chip are `app-text`, so they follow the interface's language. */
export function attachedFiles(text: string): { rest: string; files: HTMLElement[] } {
  const files: HTMLElement[] = [];
  let rest = text;
  // Attached text files read as file chips that open in place, not as raw markup. Only the name: how many
  // lines the reader made of a document tells a person nothing, and its pages are not known here.
  rest = rest
    .replace(/\n*<attachment name="([^"]*)">\n?([\s\S]*?)\n?<\/attachment>/g, (_, name: string, body: string) => {
      files.push(h('details', { class: 'bubble-file' }, h('summary', {}, icon('file', 14), h('span', {}, name)), h('pre', {}, unquoted(body))));
      return '';
    })
    .trim();
  // Artifacts and chats mentioned by reference (R5.10): a chip with the title, not the markup.
  rest = rest
    .replace(/\n*<(artifact|chat) id="[A-Za-z0-9_-]{1,80}"(?: title="([^"]*)")?\s*\/>/g, (_, tag: string, title: string | undefined) => {
      const chat = tag === 'chat';
      files.push(
        h(
          'div',
          { class: 'bubble-file app-text', title: chat ? 'A chat, read as what it holds allows' : 'An artifact, read as its classification allows' },
          icon(chat ? 'chat' : 'grid', 14),
          h('span', { class: 'no-translate' }, title || 'Untitled')
        )
      );
      return '';
    })
    .trim();
  // A library document, by reference too.
  rest = rest
    .replace(/\n*<document library="[^"]*" id="[^"]*" title="([^"]*)"\/>/g, (_, title: string) => {
      const why = 'A library document, read as its library allows';
      files.push(h('div', { class: 'bubble-file app-text', title: why }, icon('file', 14), h('span', { class: 'no-translate' }, title)));
      return '';
    })
    .trim();
  // Files kept in the Uploads library to be searched: chips too, without the note to the model.
  rest = rest
    .replace(/\n*\(Attached and kept in the "Uploads" library: ((?:"[^"]*"(?: \[[^\]]*\])?(?:, )?)*)\. Search it with search_library[^)]*\)/g, (_, list: string) => {
      for (const m of list.matchAll(/"([^"]+)"/g))
        files.push(
          h(
            'div',
            { class: 'bubble-file searched app-text', title: 'Kept in the Uploads library; the assistant searches it' },
            icon('library', 14),
            h('span', { class: 'no-translate' }, m[1]!),
            h('small', { class: 'muted app-text' }, 'Kept in Uploads')
          )
        );
      return '';
    })
    .trim();
  return { rest, files };
}
