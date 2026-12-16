/**
 * Ligações (Connections), the one place where connections are set up (R2.8): your connectors,
 * the catalogue, calendars and contacts, the web search engine, messengers and your own MCP and
 * OpenAPI servers. Settings sets up none of them. Also the placeholder pages for what is not
 * built yet.
 */
import { api, newId, type ConnectorManifest } from '../core/api';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { confirmDialog, toast } from '../ui/overlay';
import { navigate, state, type Page, type View } from '../core/state';
import { showAdvanced } from '../core/prefs';
import { CONNECTION_GROUPS, connectionsView, groupOf, openConnections, type ConnectionGroup } from '../core/connections';
import { listen } from '../../../shared/tauri';
import { CONNECTOR_CATEGORIES, FEATURED_MCP_SERVERS, RESERVED_CONNECTIONS, type ConnectorCatalogEntry } from '../../../shared/connector-catalog';
import { button, card, emptyState, segmented } from '../ui/ui';
import { openInstructions } from './instructions';
import { call, reported, shown } from '../core/call';
import { openEmailSetup } from './email-setup';
import { calendarCard } from './connections/calendars';
import { searchCard } from './connections/web-search';
import { discordCard, slackCard, telegramCard } from './connections/messengers';
import { mcpCard, openApiCard } from './connections/custom';

// ---------------------------------------------------------------------------------------------

function pageHeader(title: string, subtitle: string, ...actions: (HTMLElement | null)[]): HTMLElement {
  return h('header', { class: 'page-header' }, h('div', {}, h('h1', {}, title), h('p', { class: 'muted' }, subtitle)), h('div', { class: 'page-actions' }, actions));
}

const READINESS: Record<string, string> = {
  ready: 'Ready',
  blocked: 'Needs setup',
  needs_auth: 'Sign-in needed',
};

/** The Email connector's id, kept from when it reached only Proton Mail Bridge. */
const EMAIL_CONNECTOR = 'proton_mail';

/** Connectors the user has expanded, kept while the list re-renders. */
const openConnectors = new Set<string>();

/** Draws cards that load on their own; one that fails says so in its place, the others still draw. */
async function cards(...load: (() => Promise<HTMLElement> | HTMLElement)[]): Promise<HTMLElement[]> {
  return Promise.all(
    load.map(async (draw) => {
      try {
        return await draw();
      } catch (e) {
        return card(h('p', { class: 'error-text' }, String(e)));
      }
    })
  );
}

export class ConnectionsPage {
  readonly el = h('div', { class: 'page connections-page' });
  readonly key = 'page:connections';
  /** The view this page last followed: a new one (a link, back, a tab) may name another group. */
  private view: View = state.view;
  private group: ConnectionGroup = groupOf(state.view);
  /** Whether Custom is listed: "Show advanced options" as last drawn. */
  private advanced = showAdvanced.get();
  private groupBar = h('div', { class: 'connections-groups' });
  private body = h('div', { class: 'connections-body' });
  /** Each group's content, drawn the first time it is shown and kept while the page is open. */
  private drawn = new Map<ConnectionGroup, HTMLElement>();
  private connectors: ConnectorManifest[] = [];
  private filter = '';
  private tab: 'enabled' | 'all' | 'catalog' = 'all';
  private list = h('div', { class: 'connector-list' });
  private tabs = h('div', { class: 'tabs' });
  private unlisten: Promise<() => void>;

  constructor() {
    // Everyone could add an MCP server from here before; it stays one click away, in Custom.
    const add = button({ variant: 'primary', icon: 'plus', label: 'Add MCP server', onClick: () => openConnections('custom') });
    this.el.append(pageHeader('Connections', 'What the assistant can reach beyond this computer: your apps, the web, messengers and your own servers.', add), this.groupBar, this.body);
    this.unlisten = listen('connectors:changed', () => void this.load());
    this.showGroup();
    void this.load();
  }

  /** The groups as tabs; Custom is advanced, so it shows with the switch on or when asked for. */
  private showGroup() {
    const shownGroups = CONNECTION_GROUPS.filter((g) => g.id !== 'custom' || showAdvanced.get() || this.group === 'custom');
    clear(
      this.groupBar,
      // Kept in the view without a history entry, so back leaves the page rather than the tab.
      segmented(
        shownGroups.map((g) => ({ value: g.id, label: g.label })),
        this.group,
        (g) => navigate(connectionsView(g), false)
      )
    );
    let content = this.drawn.get(this.group);
    if (!content) {
      content = h('div', { class: 'connections-group' });
      this.drawn.set(this.group, content);
      void this.drawGroup(this.group, content);
    }
    clear(this.body, content);
  }

  private async drawGroup(group: ConnectionGroup, into: HTMLElement) {
    if (group === 'apps') {
      const search = h('input', { class: 'input search-input', placeholder: 'Search connectors…' });
      search.addEventListener('input', () => {
        this.filter = search.value.toLowerCase();
        this.render();
      });
      const calendars = h('div', {});
      into.append(h('div', { class: 'toolbar' }, h('div', { class: 'search-wrap' }, icon('search', 16), search)), this.tabs, this.list, calendars);
      clear(calendars, await cards(calendarCard));
      return;
    }
    const drawn = group === 'web-search' ? await cards(searchCard) : group === 'messengers' ? await cards(telegramCard, slackCard, discordCard) : await cards(() => mcpCard(() => void this.load()), openApiCard);
    into.append(...drawn);
  }

  private renderTabs() {
    clear(
      this.tabs,
      (['all', 'enabled', 'catalog'] as const).map((t) =>
        h(
          'button',
          {
            class: `tab${this.tab === t ? ' active' : ''}`,
            on: {
              click: () => {
                this.tab = t;
                this.renderTabs();
                this.render();
              },
            },
          },
          t === 'all' ? `Yours ${this.connectors.length}` : t === 'enabled' ? `Enabled ${this.connectors.filter((c) => c.enabled).length}` : `Catalog ${FEATURED_MCP_SERVERS.length}`
        )
      )
    );
  }

  async load() {
    try {
      this.connectors = await api.connectors();
    } catch (e) {
      clear(this.list, emptyState('plug', 'Connectors are unavailable', String(e)));
      return;
    }
    this.renderTabs();
    this.render();
  }

  private render() {
    if (this.tab === 'catalog') {
      this.renderCatalog();
      return;
    }
    const shown = this.connectors.filter((c) => (this.tab === 'all' || c.enabled) && (!this.filter || `${c.display_name} ${c.description ?? ''}`.toLowerCase().includes(this.filter)));
    if (!shown.length) {
      clear(this.list, emptyState('plug', 'Bring your tools to the AI', 'Connect apps and data sources so the assistant can search, answer and act with the context you use every day.'));
      return;
    }
    clear(
      this.list,
      shown.map((c) => this.row(c))
    );
  }

  /**
   * Ready-made MCP servers that run locally or can be self-hosted, grouped by category, then the
   * reserved connection types (the Hub), shown but not yet possible to add.
   */
  private renderCatalog() {
    const installed = new Set(this.connectors.map((c) => c.id));
    const matches = (e: ConnectorCatalogEntry) => !this.filter || `${e.name} ${e.description}`.toLowerCase().includes(this.filter);
    const entries = [...FEATURED_MCP_SERVERS, ...RESERVED_CONNECTIONS].filter(matches);
    const groups = CONNECTOR_CATEGORIES.map((cat) => ({ cat, items: entries.filter((e) => e.category === cat.id) })).filter((g) => g.items.length);
    clear(
      this.list,
      groups.length ? null : emptyState('plug', 'No match', 'Try another search.'),
      groups.flatMap((g) => [
        h('div', { class: 'section-title' }, g.cat.label),
        h(
          'div',
          { class: 'catalog-grid' },
          g.items.map((entry) => (entry.availability === 'soon' ? this.reservedCard(entry) : this.catalogCard(entry, installed.has(entry.id))))
        ),
      ])
    );
  }

  /** A connection type that is reserved but not built (the Hub): marked, and nothing to press. */
  private reservedCard(entry: ConnectorCatalogEntry): HTMLElement {
    return h(
      'div',
      { class: 'catalog-card reserved', 'data-type': entry.type ?? '' },
      h('img', { class: 'connector-icon', src: entry.iconSrc, alt: '' }),
      h('div', { class: 'catalog-text' }, h('strong', {}, entry.name), h('small', { class: 'muted' }, entry.description)),
      h('button', { class: 'btn btn-secondary btn-sm', disabled: true, title: 'Not available yet' }, 'Coming soon')
    );
  }

  private catalogCard(entry: ConnectorCatalogEntry, installed: boolean): HTMLElement {
    const action = installed ? h('span', { class: 'status-badge ok' }, 'Added') : h('button', { class: 'btn btn-secondary btn-sm' }, icon('plus', 14), 'Add');
    if (action instanceof HTMLButtonElement) {
      action.addEventListener('click', async () => {
        action.disabled = true;
        const id = entry.server_id ?? entry.id.replace(/^mcp-/, '');
        const signsIn = !entry.command && entry.auth !== 'none';
        try {
          await call('save_mcp_server', {
            server: entry.command
              ? { id, display_name: entry.name, description: entry.description, transport: 'stdio', command: entry.command, args: entry.args ?? [], env: {}, secret_env: [] }
              : {
                  id,
                  display_name: entry.name,
                  description: entry.description,
                  transport: 'http',
                  url: entry.url,
                  auth: signsIn ? { type: 'oauth', scopes: [] } : { type: 'none' },
                  request_headers: {},
                },
          });
          toast(signsIn ? `${entry.name} added. Connect it to sign in.` : `${entry.name} added.`);
          this.tab = 'all';
          this.renderTabs();
          await reported(this.load());
        } catch {
          action.disabled = false;
        }
      });
    }
    return h('div', { class: 'catalog-card' }, h('img', { class: 'connector-icon', src: entry.iconSrc, alt: '' }), h('div', { class: 'catalog-text' }, h('strong', {}, entry.name), h('small', { class: 'muted' }, entry.description)), action);
  }

  private row(c: ConnectorManifest): HTMLElement {
    const toggle = h('input', { type: 'checkbox', class: 'switch', checked: c.enabled, title: c.enabled ? 'Disable' : 'Enable' });
    toggle.addEventListener('change', async () => {
      try {
        await reported(api.setConnectorEnabled(c.id, toggle.checked));
        c.enabled = toggle.checked;
        this.renderTabs();
      } catch {
        toggle.checked = !toggle.checked;
      }
    });
    const ready = c.readiness.state === 'ready';
    // Stays open across re-renders (a policy change reloads the list).
    const details = h('details', { class: 'connector', open: openConnectors.has(c.id) });
    details.addEventListener('toggle', () => (details.open ? openConnectors.add(c.id) : openConnectors.delete(c.id)));
    details.append(
      h(
        'summary',
        {},
        c.icon?.startsWith('data:')
          ? h('img', { class: 'connector-icon', src: c.icon, alt: '' })
          : h('span', { class: 'connector-icon fallback' }, icon(c.id === 'bash' ? 'terminal' : c.id === 'filesystem' ? 'file' : c.id === 'browser' ? 'globe' : 'plug', 18)),
        h('span', { class: 'connector-text' }, h('strong', {}, c.display_name), h('small', { class: 'muted' }, c.description ?? `${c.tools.length} tools`)),
        h('span', { class: `status-badge ${ready ? 'ok' : 'warn'}` }, READINESS[c.readiness.state] ?? c.readiness.state),
        c.id === EMAIL_CONNECTOR ? this.emailButton(c, ready) : !ready && c.id.startsWith('mcp-') ? this.connectButton(c) : null,
        toggle
      ),
      h(
        'div',
        { class: 'tool-list' },
        !ready && c.readiness.reason ? h('p', { class: 'hint' }, c.readiness.reason) : null,
        // As on Vibe's connector page: read-only and interactive functions apart, each group with
        // its own "Always allow", and every function's own setting under it.
        (
          [
            ['Interactive', c.tools.filter((t) => !t.read_only)],
            ['Read-only', c.tools.filter((t) => t.read_only)],
          ] as const
        )
          .filter(([, tools]) => tools.length)
          .map(([label, tools]) => {
            const selects: HTMLSelectElement[] = [];
            const rows = tools.map((t) => {
              const select = h(
                'select',
                { class: 'input small' },
                h('option', { value: 'auto_approve', selected: t.policy === 'auto_approve' }, 'Allow'),
                h('option', { value: 'ask', selected: t.policy === 'ask' }, 'Ask'),
                h('option', { value: 'disable', selected: t.policy === 'disable' }, 'Off')
              );
              selects.push(select);
              select.addEventListener('change', () => {
                void reported(api.setToolPolicy(c.id, t.name, select.value)).catch(shown);
                all.checked = selects.every((x) => x.value === 'auto_approve');
              });
              return h('div', { class: 'tool-row' }, h('div', {}, h('strong', {}, t.title ?? t.name), h('small', { class: 'muted' }, t.description)), select);
            });
            const all = h('input', { type: 'checkbox', class: 'switch', checked: tools.every((t) => t.policy === 'auto_approve'), title: `Always allow every ${label.toLowerCase()} function` });
            all.addEventListener('change', async () => {
              const value = all.checked ? 'auto_approve' : 'ask';
              try {
                await reported(Promise.all(tools.map((t) => api.setToolPolicy(c.id, t.name, value))));
                selects.forEach((x) => (x.value = value));
              } catch {
                // Already shown.
              }
            });
            return h(
              'div',
              { class: 'tool-group' },
              h(
                'div',
                { class: 'tool-group-head' },
                h('strong', {}, `${label} functions`),
                h('span', { class: 'muted' }, String(tools.length)),
                h('span', { class: 'spacer' }),
                h('label', { class: 'tool-group-all' }, h('span', {}, 'Always allow'), all)
              ),
              rows
            );
          }),
        h(
          'div',
          { class: 'tool-list-foot' },
          this.disconnectButton(c, ready),
          c.id.startsWith('mcp-') ? this.removeButton(c) : null,
          h('button', { class: 'btn btn-secondary btn-sm', on: { click: () => void this.load().then(() => toast('Tools refreshed.')) } }, icon('retry', 14), 'Refresh tools')
        )
      )
    );
    return details;
  }

  /** Starts the connector's sign-in (OAuth in the browser) or connection, which can be cancelled. */
  private connectButton(c: ConnectorManifest): HTMLElement {
    const button = h('button', { class: 'btn btn-secondary btn-sm' }, 'Connect');
    const cancel = h('button', { class: 'btn btn-secondary btn-sm', hidden: true }, 'Cancel');
    let attempt: string | null = null;
    button.addEventListener('click', async (e) => {
      e.preventDefault();
      e.stopPropagation();
      attempt = newId();
      button.textContent = 'Connecting…';
      button.disabled = true;
      cancel.hidden = false;
      try {
        await reported(api.connectConnector(c.id, attempt));
        toast(`${c.display_name} connected.`);
      } catch {
        // Already shown.
      }
      attempt = null;
      await this.load();
    });
    cancel.addEventListener('click', (e) => {
      e.preventDefault();
      e.stopPropagation();
      if (attempt) void reported(api.cancelConnection(c.id, attempt)).catch(shown);
    });
    return h('span', { class: 'connector-actions' }, button, cancel);
  }

  /** Opens the Email connector's server settings. */
  private emailButton(c: ConnectorManifest, ready: boolean): HTMLElement {
    return h(
      'button',
      {
        class: 'btn btn-secondary btn-sm',
        on: {
          click: (e) => {
            e.preventDefault();
            e.stopPropagation();
            void openEmailSetup(c).then(() => this.load());
          },
        },
      },
      ready || c.auth?.config ? 'Settings' : 'Set up'
    );
  }

  /** Forgets what the connector signed in with: tokens, keys, or the Email account and password. */
  private disconnectButton(c: ConnectorManifest, ready: boolean): HTMLElement | null {
    if (!c.capabilities?.credentials || !(ready || c.auth?.config)) return null;
    const button = h('button', { class: 'btn btn-danger btn-sm' }, 'Disconnect');
    button.addEventListener('click', async () => {
      const body = c.id === EMAIL_CONNECTOR ? 'The account’s settings and its password are deleted from this device.' : 'Its stored sign-in, tokens and keys are deleted from this device. Connect again to use it.';
      if (!(await confirmDialog(`Disconnect ${c.display_name}?`, body, 'Disconnect'))) return;
      try {
        await reported(api.disconnectConnector(c.id));
        toast(`${c.display_name} disconnected.`);
      } catch {
        // Already shown.
      }
      await this.load();
    });
    return button;
  }

  /** Removes an MCP server, with its stored secrets and the tools it listed. */
  private removeButton(c: ConnectorManifest): HTMLElement {
    const button = h('button', { class: 'btn btn-danger btn-sm' }, icon('trash', 14), 'Remove');
    button.addEventListener('click', async () => {
      if (!(await confirmDialog(`Remove ${c.display_name}?`, 'The server, its stored credentials and its tool settings are deleted. You can add it again later.', 'Remove'))) return;
      try {
        await reported(api.removeMcpServer(c.id.replace(/^mcp-/, '')));
        openConnectors.delete(c.id);
        toast(`${c.display_name} removed.`);
      } catch {
        // Already shown.
      }
      await this.load();
    });
    return button;
  }

  /** Follows the view: a link, back or forward, or a group's tab may name another group. */
  update() {
    if (state.view === this.view && showAdvanced.get() === this.advanced) return;
    this.view = state.view;
    this.advanced = showAdvanced.get();
    const group = groupOf(state.view);
    // Another group starts at its top, not where the last one was scrolled to.
    if (group !== this.group) this.el.scrollTop = 0;
    this.group = group;
    this.showGroup();
  }

  dispose() {
    void this.unlisten.then((f) => f());
  }
}

/** Sections that exist in the navigation but have no local implementation yet. */
const PLACEHOLDERS: Record<Page, { title: string; subtitle: string; icon: string; empty: string; body: string }> = {
  connections: { title: 'Connections', subtitle: '', icon: 'plug', empty: '', body: '' },
  chats: { title: 'Chats', subtitle: '', icon: 'chat', empty: '', body: '' },
  resources: { title: 'Resources', subtitle: '', icon: 'outputs', empty: '', body: '' },
  projects: { title: 'Projects', subtitle: '', icon: 'folder', empty: '', body: '' },
  skills: {
    title: 'Skills',
    subtitle: 'Reusable instructions the assistant can follow. Set them up once, use them whenever you need.',
    icon: 'skill',
    empty: 'No skills yet',
    body: 'Local skills are on the roadmap. Until then, put standing guidance in Instructions or in a project.',
  },
  scheduled: {
    title: 'Scheduled tasks',
    subtitle: 'Run prompts on a schedule.',
    icon: 'clock',
    empty: 'Nothing scheduled',
    body: 'Scheduled prompts are coming to the native app. The scheduling engine is in place; prompts and runs are next.',
  },
  workflows: {
    title: 'Workflows',
    subtitle: 'Step-by-step recipes for work you repeat.',
    icon: 'workflow',
    empty: 'No workflows yet',
    body: 'Create one from the + menu.',
  },
  apps: {
    title: 'Apps',
    subtitle: 'Small apps the assistant builds for you.',
    icon: 'apps',
    empty: 'No apps yet',
    body: 'This section is a preview and not available yet.',
  },
  agents: {
    title: 'Agents',
    subtitle: 'Assistants with their own instructions, tools and model.',
    icon: 'sparkle',
    empty: 'No agents yet',
    body: 'Agents are not available yet. Projects already give a set of conversations shared instructions.',
  },
  knowledge: {
    title: 'Knowledge',
    subtitle: 'What the assistant remembers about you.',
    icon: 'book',
    empty: 'No knowledge yet',
    body: 'Memory is not available yet. Give the assistant access to a folder instead from the + menu.',
  },
  libraries: {
    title: 'Libraries',
    subtitle: 'Document collections the assistant can search.',
    icon: 'library',
    empty: 'No libraries yet',
    body: 'Libraries are not available yet. Give the assistant access to a folder of documents from the + menu.',
  },
};

export class PlaceholderPage {
  readonly el = h('div', { class: 'page' });
  readonly key: string;
  constructor(page: Page) {
    this.key = `page:${page}`;
    const info = PLACEHOLDERS[page];
    const instructions = h('button', { class: 'btn btn-primary', on: { click: () => void openInstructions() } }, icon('book', 16), 'Instructions');
    this.el.append(pageHeader(info.title, info.subtitle, page === 'skills' || page === 'knowledge' ? instructions : null), emptyState(info.icon, info.empty, info.body));
  }
  update() {}
}
