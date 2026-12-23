/**
 * The line under an answer whose web searches did not reach the web: all or some failed, or only
 * Wikipedia answered. It says so, and leads to the setting for a search service. A failed search
 * is never shown as one that found sources.
 */
import type { Part } from '../core/api';
import { openConnections } from '../core/connections';
import { plural } from '../core/plural';
import { privateNow } from './composer/private-badge';
import { h } from '../ui/h';
import { icon } from '../ui/icons';
import { button } from '../ui/ui';

/** The backend's mark for a search no engine answered (`chat/grounding/search.rs`). */
const CODE = '[web-search-failed]';

type ToolPart = Extract<Part, { kind: 'tool' }>;

/** A search the web did not answer, whose results are Wikipedia's alone (`chat/turn/builtins.rs`). */
export function fromWikipedia(part: Part): boolean {
  if (part.kind !== 'tool' || part.name !== 'web_search' || part.isError || !part.output) return false;
  try {
    return (JSON.parse(part.output) as { source?: unknown }).source === 'wikipedia';
  } catch {
    return false;
  }
}

const searchesOf = (parts: Part[]): ToolPart[] => parts.filter((p): p is ToolPart => p.kind === 'tool' && p.name === 'web_search');
const worked = (p: ToolPart) => !p.isError && p.output !== null;

/** A search failed and none of this reply's searches worked. */
export function searchFailed(parts: Part[]): boolean {
  const searches = searchesOf(parts);
  return searches.some((p) => p.isError && p.output?.includes(CODE)) && !searches.some(worked);
}

/** How many of the reply's searches no engine answered. */
export function failedSearches(parts: Part[]): number {
  return searchesOf(parts).filter((p) => p.isError && p.output?.includes(CODE)).length;
}

/** Wikipedia answered, and none of this reply's searches reached the web. */
export function onlyWikipedia(parts: Part[]): boolean {
  const answered = searchesOf(parts).filter(worked);
  return answered.length > 0 && answered.every(fromWikipedia);
}

/** An error as the reader sees it, without the mark. */
export function withoutCode(output: string): string {
  return output.replace(`${CODE} `, '');
}

export function searchNotice(parts: Part[], open: () => void = () => openConnections('web-search'), isPrivate: () => Promise<boolean> = privateNow): HTMLElement | null {
  const wikipedia = onlyWikipedia(parts);
  const failed = failedSearches(parts);
  if (!wikipedia && !failed) return null;
  // Some of the searches worked: one quiet line, as for Wikipedia, not an error.
  const some = !wikipedia && !searchFailed(parts);
  const quiet = wikipedia || some;
  const hint = wikipedia
    ? h('span', {}, 'The search only looked in Wikipedia.')
    : some
      ? h('span', {}, plural(failed, { one: '{0} web search did not work.', other: '{0} web searches did not work.' }))
      : h('div', { class: 'hint' }, 'No web pages were used.');
  const link = (label: string) => button({ label, onClick: open, ...(quiet ? { variant: 'link' as const, size: 'sm' as const } : {}) });
  const action = h(quiet ? 'span' : 'div', {}, link('Web search settings'));
  // Outside Private, say what fixes it. On Private, nobody is sent to a search service.
  void isPrivate().then(
    (on) => {
      if (on) return;
      if (!some) hint.textContent = wikipedia ? 'The search only looked in Wikipedia. A free search key covers the whole web.' : 'No web pages were used. A free search key fixes this and takes about two minutes.';
      action.replaceChildren(link('Set up a free key'));
    },
    () => {}
  );
  // Wikipedia or some searches answered: one quiet line, not an error.
  if (quiet) return h('p', { class: 'hint search-quiet' }, hint, ' ', action);
  return h('div', { class: 'error-card' }, icon('globe', 16), h('div', { class: 'grow' }, h('strong', {}, 'The web search did not work'), hint), action);
}
