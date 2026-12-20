/** Only resolve citations and edits from successful note tools in the same turn. */
import type { Part } from '../core/api';
import { call, shown } from '../core/call';
import { h } from '../ui/h';
import { openNote } from '../ui/note-source';
import { toast } from '../ui/overlay';
import { button } from '../ui/ui';

type Hit = { kind: string; source: string; path: string; line: number; cite: string; hash: string };

export function linkNotes(el: HTMLElement, parts: Part[], project: string | null) {
  const hits = new Map<string, Hit>();
  for (const part of parts) {
    if (part.kind !== 'tool' || part.isError || !part.output) continue;
    if (!['notes_read', 'notes_search', 'search_project', 'notes_patch', 'notes_append', 'notes_create'].includes(part.name)) continue;
    try {
      const data = JSON.parse(part.output) as { results?: Hit[]; path?: string; undo?: string };
      for (const hit of data.results ?? []) if (hit.kind === 'note') hits.set(hit.cite, hit);
      if (data.undo && data.path) {
        const undo = button({
          label: 'Undo',
          icon: 'undo',
          onClick: () => {
            void call<boolean>('chat_vault_undo', { id: data.undo })
              .then((ok) => {
                if (ok) undo.replaceWith(h('span', {}, 'Undone'));
                else toast('Cannot undo: the note changed or its folder is unavailable.');
              })
              .catch(shown);
          },
        });
        el.append(h('div', { class: 'project-repository' }, h('span', { class: 'no-translate' }, data.path), undo));
      }
    } catch {
      // Truncated tool output cannot authorize a link.
    }
  }
  for (const pill of el.querySelectorAll<HTMLElement>('.cite-note[data-note]')) {
    const hit = hits.get(pill.dataset.note ?? '');
    if (hit) pill.replaceWith(h('button', { class: 'cite cite-doc no-translate', on: { click: () => void openNote(project, hit.source, hit.path, hit.line, hit.hash).catch(shown) } }, `${hit.path}:${hit.line}`));
  }
}
