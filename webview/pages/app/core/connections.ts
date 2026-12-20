/**
 * Ligações (Connections), the one place where connections are set up (R2.8): its groups, the
 * view that opens it at one, and the words that tell the settings search someone is looking for
 * a connection there. No DOM here, so it is unit-tested.
 */
import type { ConnectorManifest } from './api';
import { navigate, type View } from './state';

type ConnectionStatus = Pick<ConnectorManifest, 'enabled' | 'readiness'>;

/** A stored preference can be on before setup, or remain on after disconnecting. */
export function connectionActive(c: ConnectionStatus): boolean {
  return c.enabled && c.readiness.state !== 'blocked';
}

/** Closing setup can mean Cancel. Only honour the request to turn on after a fresh readiness check. */
export async function activateAfterSetup(setup: () => Promise<void>, refresh: () => Promise<ConnectionStatus | undefined>, enable: () => Promise<void>): Promise<void> {
  await setup();
  const current = await refresh();
  if (current?.readiness.state === 'ready' && !current.enabled) await enable();
}

/** The page's groups, in the order of its tabs (report 04 §3.4). */
export type ConnectionGroup = 'apps' | 'web-search' | 'messengers' | 'custom';

export const CONNECTION_GROUPS: readonly { id: ConnectionGroup; label: string; icon: string }[] = [
  { id: 'apps', label: 'Apps', icon: 'apps' },
  { id: 'web-search', label: 'Web search', icon: 'globe' },
  { id: 'messengers', label: 'Messengers', icon: 'chat' },
  { id: 'custom', label: 'Custom', icon: 'code' },
];

/** The view of Ligações, at `group` when given. */
export function connectionsView(group?: ConnectionGroup): View {
  return group ? { kind: 'page', page: 'connections', group } : { kind: 'page', page: 'connections' };
}

/** Opens Ligações, at `group` when given: what every entry point to a connection calls. */
export function openConnections(group?: ConnectionGroup): void {
  navigate(connectionsView(group));
}

/**
 * Words each group answers to in the settings search, lower case: the labels and keywords of the
 * settings that used to set these up there, so a habit of searching Settings still finds them.
 * One lower-case word each, which the strings catalogue does not take for interface text.
 */
const GROUP_WORDS: Record<ConnectionGroup, readonly string[]> = {
  apps: ['connections', 'connectors', 'ligações', 'apps', 'calendars', 'calendar', 'ics', 'ical', 'contacts', 'vcard', 'vcf', 'google', 'proton', 'outlook', 'icloud', 'schedule', 'agenda', 'email', 'imap'],
  'web-search': ['web', 'search', 'searxng', 'brave', 'tavily', 'engine', 'internet', 'rss', 'atom', 'feeds', 'opml'],
  messengers: ['messengers', 'telegram', 'slack', 'discord', 'bot', 'phone', 'mobile', 'channel', 'message', 'remote'],
  custom: ['custom', 'mcp', 'context', 'protocol', 'servers', 'openapi', 'swagger', 'rest', 'api', 'tool'],
};

/**
 * The group of Ligações a settings search is about, when every word typed is one of a group's
 * words (or the start of one); `null` otherwise. Groups are tried from the most specific.
 */
export function connectionGroupFor(query: string): ConnectionGroup | null {
  const words = query.trim().toLowerCase().split(/\s+/).filter(Boolean);
  if (!words.length) return null;
  for (const group of ['custom', 'messengers', 'web-search', 'apps'] as const) {
    const known = GROUP_WORDS[group];
    if (words.every((w) => known.some((k) => k.startsWith(w)) && w.length >= 3)) return group;
  }
  return null;
}

/**
 * The reserved Hub's text, kept here as well as in the shared catalogue so the interface's string
 * catalogue (built from this folder) translates it; a test keeps the two equal.
 */
export const HUB_TEXT = {
  label: 'Hub',
  description: 'Share sources, recipes and topics with your team through a shared folder or a Hub server.',
};

/** The group a view of Ligações opens at: Apps unless it names one. */
export function groupOf(view: View): ConnectionGroup {
  return view.kind === 'page' && view.group ? view.group : 'apps';
}

/**
 * What Ligações shows only with advanced options on (UX audit M3, U3-06): "Add MCP server" and
 * the Custom group's tab, the search over the apps, and the container engine's technical facts.
 * In simple mode a connection that needs setup offers "Set up" instead.
 */
export function advancedParts(advanced: boolean): { addMcpServer: boolean; search: boolean; customTab: boolean; engineFacts: boolean } {
  return { addMcpServer: advanced, search: advanced, customTab: advanced, engineFacts: advanced };
}
