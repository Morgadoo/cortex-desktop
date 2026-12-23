/** Shared attribution and correction history for Library and project facts. */
import type { Memory } from '../core/api';
import { navigate, state } from '../core/state';
import { h } from '../ui/h';
import { icon } from '../ui/icons';
import { iconButton } from '../ui/ui';
import { shortDate } from '../core/locale';

export function memoryChat(id?: string | null) {
  return id && state.conversations.some((c) => c.id === id) ? iconButton({ icon: 'chat', title: 'Open the chat it came from', size: 'sm', onClick: () => navigate({ kind: 'chat', id }) }) : null;
}

function origin(source: string) {
  return source === 'assistant' ? 'Saved by the assistant' : source === 'user' ? 'Added by you' : 'Unknown source';
}

export function memoryOrigin(item: Memory) {
  const label = origin(item.source);
  return h('span', { title: label, 'aria-label': label }, icon(item.source === 'assistant' ? 'sparkle' : item.source === 'user' ? 'user' : 'book', 16));
}

export function memoryText(item: Memory) {
  const text = h('div', { class: 'memory-text' }, item.text);
  if (item.previous?.length) {
    text.append(
      h(
        'details',
        { class: 'muted' },
        h('summary', {}, 'History'),
        [...item.previous].reverse().map((old) => h('p', {}, old.text, h('br'), origin(old.source), ' · ', shortDate(old.createdAt), memoryChat(old.conversation)))
      )
    );
  }
  return text;
}
