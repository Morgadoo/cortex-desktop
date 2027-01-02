/**
 * What a reply really got something from: what its searches found, the pages it opened and the
 * saved pages it read. A link alone is none of them, as a model can write any address.
 */
import type { Part } from '../core/api';
import { hostOf, pageOf } from '../ui/favicon';

type Row = Record<string, unknown>;

/** Tools that open the address they are given. */
const OPENS = ['browser__fetch', 'browser__navigate', 'browser_view', 'browser_act', 'video_evidence'];

const rows = (list: unknown): Row[] => (Array.isArray(list) ? list.filter((x): x is Row => Boolean(x) && typeof x === 'object') : []);

/** The address a page saved to a library starts with (`add_web_page`, libraries.rs). */
const savedFrom = (text: unknown) => /^Source: (https?:\S+)/.exec(String(text))?.[1];

function addresses(name: string, args: Row, output: string): unknown[] {
  if (name === 'read_document') return [savedFrom(output.replace(/^# .*, part 1 of \d+\n\n/, ''))];
  let got: Row = {};
  try {
    got = rows([JSON.parse(output)])[0] ?? {};
  } catch {
    // Cut because it was long: what was opened is still in the arguments.
  }
  if (OPENS.includes(name)) return [args.url, got.url, got.final_url];
  if (name === 'web_search') return rows(got.results).map((r) => r.url);
  if (name === 'feeds_read') return rows(got.feeds).flatMap((f) => rows(f.items).map((i) => i.link));
  if (name === 'search_library') return rows(got.passages).map((p) => p.passage === 0 && savedFrom(p.text));
  if (name === 'search_project') return rows(got.results).map((r) => r.kind === 'library' && savedFrom(r.text));
  return [];
}

/** The sites of `urls` (`hostOf`), which may be asked for their icon, and the pages (`pageOf`), for their preview. */
export function sitesAndPages(urls: unknown[]): ReadonlySet<string> {
  return new Set(urls.filter((url): url is string => typeof url === 'string' && /^https?:/.test(url)).flatMap((url) => [hostOf(url), pageOf(url)]));
}

export function sourceSites(parts: Part[]): ReadonlySet<string> {
  return sitesAndPages(parts.flatMap((p) => (p.kind === 'tool' && p.output !== null && !p.isError ? addresses(p.name, p.arguments, p.output) : [])));
}
