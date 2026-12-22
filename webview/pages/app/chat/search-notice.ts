/**
 * The line under an answer whose web searches all failed: it says so, and leads to the setting for
 * a search service. A failed search is never shown as one that found sources.
 */
import type { Part } from '../core/api';
import { openConnections } from '../core/connections';
import { privateNow } from './composer/private-badge';
import { h } from '../ui/h';
import { icon } from '../ui/icons';
import { button } from '../ui/ui';

/** The backend's mark for a search no engine answered (`chat/grounding/search.rs`). */
const CODE = '[web-search-failed]';

/** A search failed and none of this reply's searches worked. */
export function searchFailed(parts: Part[]): boolean {
  const searches = parts.filter((p): p is Extract<Part, { kind: 'tool' }> => p.kind === 'tool' && p.name === 'web_search');
  return searches.some((p) => p.isError && p.output?.includes(CODE)) && !searches.some((p) => !p.isError && p.output !== null);
}

/** An error as the reader sees it, without the mark. */
export function withoutCode(output: string): string {
  return output.replace(`${CODE} `, '');
}

export function searchNotice(parts: Part[], open: () => void = () => openConnections('web-search'), isPrivate: () => Promise<boolean> = privateNow): HTMLElement | null {
  if (!searchFailed(parts)) return null;
  const hint = h('div', { class: 'hint' }, 'No web pages were used.');
  const action = h('div', {}, button({ label: 'Web search settings', onClick: open }));
  // Outside Private, say what fixes it. On Private, nobody is sent to a search service.
  void isPrivate().then(
    (on) => {
      if (on) return;
      hint.textContent = 'No web pages were used. A free search key fixes this and takes about two minutes.';
      action.replaceChildren(button({ label: 'Set up a free key', onClick: open }));
    },
    () => {}
  );
  return h('div', { class: 'error-card' }, icon('globe', 16), h('div', { class: 'grow' }, h('strong', {}, 'The web search did not work'), hint), action);
}
