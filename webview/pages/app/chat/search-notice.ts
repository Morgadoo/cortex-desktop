/**
 * The line under an answer whose web searches did not reach the web: all or some failed, or only
 * Wikipedia answered. The answer itself says that it could not search, so this is one quiet line:
 * what the answer rests on, and the way to a search service. A failed search is never shown as
 * one that found sources.
 */
import type { Part } from '../core/api';
import { openConnections } from '../core/connections';
import { plural } from '../core/plural';
import { privateNow } from './composer/private-badge';
import { h } from '../ui/h';
import { button } from '../ui/ui';

/** The backend's mark for a search no engine answered (`chat/grounding/search.rs`). */
const CODE = '[web-search-failed]';

/** What the backend says when no search service could be reached; a search key would not help. */
const OFFLINE = /there is no connection to the internet/;

/** Where the failure ends and the words for the model start. */
const FOR_THE_MODEL = / There are no results to cite.*$/s;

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

/** No search service could be reached, nor any page read: the links in the answer are from memory. */
export function nothingRead(parts: Part[]): boolean {
  return searchFailed(parts) && !parts.some((p) => p.kind === 'tool' && p.name.startsWith('browser__') && worked(p));
}

/** An error as the reader sees it: without the mark, and without what only the model is told. */
export function withoutCode(output: string): string {
  return output.startsWith(CODE) ? output.slice(CODE.length + 1).replace(FOR_THE_MODEL, '') : output;
}

/** What the backend says after a service's name (`Refusal`, `UNREACHED`), as a sentence to translate. */
const REASONS: [RegExp, (service: string, detail: string) => string][] = [
  [/^(\S+) could not be reached$/, (service) => `${service} could not be reached.`],
  [/^(\S+) returned no results$/, (service) => `${service} returned no results.`],
  [/^(\S+) sent a page about something else$/, (service) => `${service} sent a page about something else.`],
  [/^(\S+) asked for a robot check$/, (service) => `${service} wanted to check that you are not a robot.`],
  [/^the search engine you chose sends searches on to another server$/, () => 'The search engine you chose sends searches on to another server. Enter the address of that server if you trust it.'],
  [/^(\S+) refused the search \(HTTP (\d+)\)$/, (service, status) => `${service} refused the search (HTTP ${status}).`],
];

/**
 * Why a web search failed, a sentence for each service, so that each is translated; `null` for any
 * other output. A reason that is not in the list stays as the program gave it.
 */
export function searchReasons(output: string): string[] | null {
  if (!output.startsWith(CODE)) return null;
  const offline = 'There is no connection to the internet.';
  if (OFFLINE.test(output)) return [offline];
  const said = withoutCode(output)
    .replace(/^The web search did not work: /, '')
    .replace(/\.$/, '');
  return said.split('; ').map((reason) => {
    for (const [form, sentence] of REASONS) {
      const found = reason.match(form);
      if (found) return sentence(found[1]!, found[2] ?? '');
    }
    return reason;
  });
}

export function searchNotice(parts: Part[], open: () => void = () => openConnections('web-search'), isPrivate: () => Promise<boolean> = privateNow): HTMLElement | null {
  const wikipedia = onlyWikipedia(parts);
  const failed = failedSearches(parts);
  if (!wikipedia && !failed) return null;
  // Another search worked, or a page was read without one: only the searches that failed are counted.
  const some = !wikipedia && !nothingRead(parts);
  if (!wikipedia && !some && searchesOf(parts).every((p) => OFFLINE.test(p.output ?? ''))) return h('p', { class: 'hint search-quiet' }, 'No web pages were used: there is no connection to the internet.');
  const hint = h('span', {}, wikipedia ? 'The search only looked in Wikipedia.' : some ? plural(failed, { one: '{0} web search did not work.', other: '{0} web searches did not work.' }) : 'No web pages were used.');
  const link = (label: string) => button({ label, onClick: open, variant: 'link', size: 'sm' });
  const action = h('span', {}, link('Web search settings'));
  // Outside Private, say what fixes it. On Private, nobody is sent to a search service.
  void isPrivate().then(
    (on) => {
      if (on) return;
      if (!some) hint.textContent = wikipedia ? 'The search only looked in Wikipedia. A free search key covers the whole web.' : 'No web pages were used. A free search key fixes this and takes about two minutes.';
      action.replaceChildren(link('Set up a free key'));
    },
    () => {}
  );
  return h('p', { class: 'hint search-quiet' }, hint, ' ', action);
}
