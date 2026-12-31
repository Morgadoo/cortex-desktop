/** One line about a repository's packages, for its project's page; it opens the page of packages. */
import { callQuiet } from '../core/call';
import type { PackagesReport } from '../core/generated/ipc';
import { navigate } from '../core/state';
import { h } from '../ui/h';
import { repositoryLine } from './packages-model';

/** Read once for all the repositories of a panel, which draws itself again often. */
let last: { at: number; report: Promise<PackagesReport | null> } | null = null;
const FRESH = 60_000;

function report(): Promise<PackagesReport | null> {
  if (!last || Date.now() - last.at > FRESH) last = { at: Date.now(), report: callQuiet<PackagesReport>('chat_packages_report').then((r) => r ?? null) };
  return last.report;
}

/** Empty until it is read, and when the repository has no packages or could not be read. */
export function packagesLine(repoId: string): HTMLElement {
  const el = h('div', { class: 'packages-line' });
  void report().then((all) => {
    const line = all && repositoryLine(all, repoId);
    if (line) el.append(h('button', { type: 'button', class: 'link-btn', on: { click: () => navigate({ kind: 'page', page: 'packages' }) } }, line));
  });
  return el;
}
