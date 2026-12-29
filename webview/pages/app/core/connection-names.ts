/** What a connection is called and what it is for, in the words of who uses it. */
import { translate } from './i18n';

/** The app's own connections; the engine's manifests name them as a developer would ("Filesystem", "Shell"). */
const BUILT_IN: Record<string, { name: string; purpose: string }> = {
  filesystem: { name: 'Files', purpose: 'Read and change files in the folders you share.' },
  browser: { name: 'Browser', purpose: 'Open web pages and read them for you.' },
  email: { name: 'Email', purpose: 'Read, search and write email.' },
  bash: { name: 'Commands', purpose: 'Run commands on this computer.' },
};

type Named = { id: string; display_name: string; description?: string | null };

export function connectionName(c: Named): string {
  return BUILT_IN[c.id]?.name ?? c.display_name;
}

/** `null` for one that does not say. */
export function connectionPurpose(c: Named): string | null {
  return c.description || BUILT_IN[c.id]?.purpose || null;
}

/** Why the app's own connections are not ready, as the engine says it, in the words of the page. */
const NOT_READY: Record<string, string> = {
  'Add folders first': 'Share a folder first.',
  'Add a folder to grant access': 'Share a folder first.',
  'Enable shell access': 'Turn commands on first.',
  'Not connected': 'Not connected yet.',
};

export const notReady = (reason: string): string => NOT_READY[reason] ?? reason;

/** The app's own first, in one order, then the person's by name: the engine lists them in any order. */
export function byConnection(a: Named, b: Named): number {
  const place = (c: Named) => (BUILT_IN[c.id] ? Object.keys(BUILT_IN).indexOf(c.id) : Number.MAX_SAFE_INTEGER);
  return place(a) - place(b) || a.display_name.localeCompare(b.display_name);
}

/** What a search looks in: the name and the purpose as read, and the original name. */
export function connectionSearchText(c: Named): string {
  const read = [connectionName(c), connectionPurpose(c) ?? ''].map((text) => translate(text) ?? text);
  return [...read, c.display_name].join(' ').toLowerCase();
}
