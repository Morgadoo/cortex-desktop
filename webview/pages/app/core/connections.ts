/**
 * Ligações (Connections), the one place where connections are set up (R2.8): its groups, the
 * view that opens it at one, and the words that tell the settings search someone is looking for
 * a connection there. No DOM here, so it is unit-tested.
 */
import type { ConnectorManifest } from './api';
import { fold } from './fold';
import { translate } from './i18n';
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

/** Whether someone asked for the container engine's card here since the app opened. */
let engineAsked = false;

/** Opens Ligações at the card of Podman and Docker: for what needs an engine and finds none. */
export function openContainerEngine(): void {
  engineAsked = true;
  openConnections('apps');
}

/**
 * Whether Ligações shows the card of Podman and Docker (change `settings-in-order`, D5): with
 * advanced options, when someone was sent to it, or when an agent has a machine of its own. To
 * anyone else it is a program they never heard of, before their own calendars.
 */
export function showsContainerEngine(advanced: boolean, agents: readonly { machine?: unknown }[], asked = engineAsked): boolean {
  return advanced || asked || agents.some((a) => a.machine);
}

/** Opens Ligações, at `group` when given: what every entry point to a connection calls. */
export function openConnections(group?: ConnectionGroup): void {
  navigate(connectionsView(group));
}

/**
 * Words each group answers to in the settings search: the labels and keywords of the settings
 * that used to set these up there, so a habit of searching Settings still finds them. One string
 * each, as a setting's keywords, so the strings catalogue takes it and each language has its own.
 */
export const GROUP_WORDS: Record<ConnectionGroup, string> = {
  apps: 'connections connectors ligações apps calendars ics ical contacts vcard vcf google proton outlook icloud schedule agenda email mail imap gmail browser',
  'web-search': 'web search searxng brave tavily engine internet online rss atom feeds news opml',
  messengers: 'messengers telegram slack discord bot phone mobile channel message remote',
  custom: 'custom mcp context protocol servers openapi swagger rest api tool',
};

/** Whether a settings search is about the container engine, by its names: those of the products. */
export function aboutContainerEngine(query: string): boolean {
  return /^(podman|docker|containers?)$/.test(fold(query).trim());
}

/**
 * The group of Ligações a settings search is about, when every word typed is one of a group's
 * words (or the start of one), in English or in the interface language, with or without its
 * accents; `null` otherwise. Groups are tried from the most specific.
 */
export function connectionGroupFor(query: string, translated: (text: string) => string | null = translate): ConnectionGroup | null {
  const words = fold(query).split(/\s+/).filter(Boolean);
  if (!words.length) return null;
  if (aboutContainerEngine(query)) return 'apps';
  for (const group of ['custom', 'messengers', 'web-search', 'apps'] as const) {
    const known = fold(`${GROUP_WORDS[group]} ${translated(GROUP_WORDS[group]) ?? ''}`).split(/\s+/);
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
