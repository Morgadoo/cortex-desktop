/**
 * Ligações (Connections), the one place where connections are set up (R2.8): your connectors,
 * the catalogue, calendars and contacts, the web search engine, messengers and your own MCP and
 * OpenAPI servers. Settings sets up none of them. Also the placeholder pages for what is not
 * built yet.
 */
import { api, newId, type ConnectorManifest } from '../core/api';
import { clear, h } from '../ui/h';
import { byConnection, connectionName, connectionPurpose, connectionSearchText, notReady } from '../core/connection-names';
import { icon } from '../ui/icons';
import { confirmDialog, toast } from '../ui/overlay';
import { navigate, state, type View } from '../core/state';
import { showAdvanced } from '../core/prefs';
import { activateAfterSetup, advancedParts, CONNECTION_GROUPS, connectionActive, connectionsView, groupOf, openConnections, showsContainerEngine, type ConnectionGroup } from '../core/connections';
import { listen } from '../../../shared/tauri';
import { CONNECTOR_CATEGORIES, FEATURED_MCP_SERVERS, RESERVED_CONNECTIONS, type ConnectorCatalogEntry } from '../../../shared/connector-catalog';
import { replaceStrip } from '../ui/tabs';
import { button, card, emptyState, segmented, tabs } from '../ui/ui';
import { call, reported, shown } from '../core/call';
import { openEmailSetup } from './email-setup';
import { calendarRow } from './connections/calendars';
import { containersCard } from './connections/containers';
import { searchCard } from './connections/web-search';
import { feedsCard } from './connections/feeds';
import { discordRow, slackRow, telegramRow } from './connections/messengers';
import { mcpCard, openApiCard } from './connections/custom';
import { openCatalogSetup } from './connections/catalog-setup';
import { serverFor } from './connections/catalog-servers';
import { plural } from '../core/plural';
import { fold } from '../core/fold';
import { translate } from '../core/i18n';
import { openSettings } from '../settings/index';

// ---------------------------------------------------------------------------------------------

function pageHeader(title: string, subtitle: string, ...actions: (HTMLElement | null)[]): HTMLElement {
  return h('header', { class: 'page-header' }, h('div', {}, h('h1', {}, title), h('p', { class: 'muted' }, subtitle)), h('div', { class: 'page-actions' }, actions));
}

/** The Email connector's id, kept from when it reached only Proton Mail Bridge. */
const EMAIL_CONNECTOR = 'email';

/** What sets up a built-in connection: the folders in Settings, and the one switch of commands. */
const SET_UP: Record<string, () => Promise<void>> = {
  filesystem: () => openSettings('privacy', 'files'),
  bash: async () => (await import('../settings/permissions')).openCommandsSetup(),
};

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
  private groups: HTMLElement = h('div');
  private groupBar = h('div', { class: 'connections-groups' }, this.groups);
  private body = h('div', { class: 'connections-body' });
  /** Each group's content, drawn the first time it is shown and kept while the page is open. */
  private drawn = new Map<ConnectionGroup, HTMLElement>();
  private connectors: ConnectorManifest[] = [];
  private filter = '';
  private tab: 'enabled' | 'all' | 'catalog' = 'all';
  private list = h('div', { class: 'connector-list' });
  /** After the apps: calendars and contacts, which are files or links and not a connector. */
  private own = h('div', { class: 'connector-list' });
  private rows = h('div', { class: 'connector-list' }, this.list, this.own);
  /** The container engine agents' machines run in, where something needs it. */
  private engine = h('div', { class: 'connections-group' });
  /** How many calendars and contact lists are set up. */
  private calendars = 0;
  private tabs: HTMLElement = h('div', { class: 'tabs' });
  private unlisten: Promise<() => void>;

  constructor() {
    // MCP is a programmer's word (UX audit M3, U3-06): the button shows with advanced options on,
    // and Custom stays reachable from Ctrl+K and the settings search.
    this.el.append(pageHeader('Connections', 'What the assistant can reach beyond this computer: your apps, the web, messengers and your own servers.', this.addButton), this.groupBar, this.body);
    this.unlisten = listen('connectors:changed', () => void this.load());
    this.showGroup();
    void this.load();
  }

  /** "Add MCP server", shown with advanced options on (`update` keeps it in step). */
  private addButton = button({ variant: 'primary', icon: 'plus', label: 'Add MCP server', onClick: () => openConnections('custom') });

  /** The groups as tabs; Custom is advanced, so it shows with the switch on or when asked for. */
  private showGroup() {
    // On Custom the form itself is there, under the same name.
    this.addButton.hidden = !advancedParts(showAdvanced.get()).addMcpServer || this.group === 'custom';
    const shownGroups = CONNECTION_GROUPS.filter((g) => g.id !== 'custom' || advancedParts(showAdvanced.get()).customTab || this.group === 'custom');
    this.groups = replaceStrip(
      this.groups,
      // Kept in the view without a history entry, so back leaves the page rather than the tab.
      segmented(
        shownGroups.map((g) => ({ value: g.id, label: g.label })),
        this.group,
        (g) => navigate(connectionsView(g), false),
        { label: 'Connections', panel: this.body }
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
      const search = h('input', { class: 'input search-input', placeholder: 'Search connections…' });
      search.addEventListener('input', () => {
        this.filter = search.value.toLowerCase();
        this.render();
      });
      // The search is for long lists: advanced options only (M3). Apps is drawn again when they change.
      this.filter = '';
      const toolbar = advancedParts(showAdvanced.get()).search ? h('div', { class: 'toolbar' }, h('div', { class: 'search-wrap' }, icon('search', 16), search)) : null;
      into.append(...(toolbar ? [toolbar] : []), this.tabs, this.rows, this.engine);
      // What asks for an engine finds it here; to anyone else it is not named, nor looked for.
      clear(this.engine, showsContainerEngine(showAdvanced.get(), state.agents) ? await cards(containersCard) : []);
      const calendars = calendarRow((sources) => {
        this.calendars = sources;
        this.renderTabs();
        this.render();
      });
      clear(this.own, await cards(() => calendars));
      return;
    }
    const drawn = group === 'web-search' ? await cards(searchCard, feedsCard) : group === 'messengers' ? await cards(telegramRow, slackRow, discordRow) : await cards(() => mcpCard(() => void this.load()), openApiCard);
    into.append(...drawn);
  }

  private renderTabs() {
    this.tabs = replaceStrip(
      this.tabs,
      tabs(
        [
          { value: 'all', label: 'Your apps', count: this.connectors.length + 1 },
          { value: 'enabled', label: 'Turned on', count: this.connectors.filter(connectionActive).length + (this.calendars ? 1 : 0) },
          { value: 'catalog', label: 'Catalog', count: FEATURED_MCP_SERVERS.length },
        ],
        this.tab,
        (tab) => {
          this.tab = tab;
          this.render();
        },
        { label: 'Your apps', panel: this.rows }
      )
    );
  }

  async load() {
    try {
      this.connectors = (await api.connectors()).sort(byConnection);
    } catch (e) {
      clear(this.list, emptyState('plug', 'Connections are unavailable', String(e)));
      return;
    }
    this.renderTabs();
    this.render();
  }

  private render() {
    const named = !this.filter || fold(['Calendars and contacts', translate('Calendars and contacts')].join(' ')).includes(fold(this.filter));
    this.own.hidden = this.tab === 'catalog' || (this.tab === 'enabled' && !this.calendars) || !named;
    this.engine.hidden = this.tab !== 'all' || Boolean(this.filter);
    if (this.tab === 'catalog') {
      this.renderCatalog();
      return;
    }
    const shown = this.connectors.filter((c) => (this.tab === 'all' || connectionActive(c)) && (!this.filter || connectionSearchText(c).includes(this.filter)));
    if (!shown.length) {
      if (!this.own.hidden) return void clear(this.list);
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
        // A self-hosted server needs its address and a token first.
        if (entry.setup) {
          if (await openCatalogSetup(entry)) {
            this.tab = 'all';
            this.renderTabs();
            await reported(this.load());
          }
          return;
        }
        action.disabled = true;
        const signsIn = !entry.command && entry.auth !== 'none';
        try {
          await call('save_mcp_server', { server: serverFor(entry, entry.url ?? '') });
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
    const blocked = c.readiness.state === 'blocked';
    const active = connectionActive(c);
    const toggle = h('input', { type: 'checkbox', class: 'switch', checked: active, title: active ? 'Disable' : 'Enable' });
    toggle.addEventListener('change', async () => {
      try {
        await reported(api.setConnectorEnabled(c.id, toggle.checked));
        c.enabled = toggle.checked;
        toggle.title = c.enabled ? 'Disable' : 'Enable';
        this.renderTabs();
        if (this.tab === 'enabled') this.render();
      } catch {
        toggle.checked = !toggle.checked;
      }
    });
    const ready = c.readiness.state === 'ready';
    // Stays open across re-renders (a policy change reloads the list).
    const details = h('details', { class: 'connector', open: openConnectors.has(c.id) });
    details.addEventListener('toggle', () => (details.open ? openConnectors.add(c.id) : openConnectors.delete(c.id)));
    const mcp = !ready && c.id.startsWith('mcp-');
    const settings = c.id === EMAIL_CONNECTOR && !blocked && (ready || c.auth?.config);
    const label = mcp ? 'Connect' : settings ? 'Settings' : 'Set up';
    const action = !ready || settings ? h('button', { class: 'btn btn-secondary btn-sm' }, label) : null;
    if (action && !mcp) {
      action.addEventListener('click', (e) => {
        e.preventDefault();
        e.stopPropagation();
        const setUp = SET_UP[c.id];
        if (c.id === EMAIL_CONNECTOR) void this.configure(c, () => openEmailSetup(c));
        else if (setUp) void this.configure(c, setUp);
        else details.open = true;
      });
    }
    // One thing to do per row: its button says what is missing, or its switch that it works.
    const badge = ready || blocked ? null : h('span', { class: 'status-badge warn' }, 'Sign-in needed');
    details.append(
      h(
        'summary',
        {},
        c.icon?.startsWith('data:')
          ? h('img', { class: 'connector-icon', src: c.icon, alt: '' })
          : h('span', { class: 'connector-icon fallback' }, icon(c.id === 'bash' ? 'terminal' : c.id === 'filesystem' ? 'file' : c.id === 'browser' ? 'globe' : 'plug', 18)),
        h('span', { class: 'connector-text' }, h('strong', {}, connectionName(c)), h('small', { class: 'muted' }, connectionPurpose(c) ?? plural(c.tools.length, { one: '{0} tool', other: '{0} tools' }))),
        badge,
        mcp && action ? this.connectButton(c, action) : action,
        blocked ? null : toggle
      ),
      h(
        'div',
        { class: 'tool-list' },
        !ready && c.readiness.reason ? h('p', { class: 'hint' }, notReady(c.readiness.reason)) : null,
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
  private connectButton(c: ConnectorManifest, button: HTMLButtonElement): HTMLElement {
    const cancel = h('button', { class: 'btn btn-secondary btn-sm', hidden: true }, 'Cancel');
    let attempt: string | null = null;
    button.addEventListener('click', async (e) => {
      e.preventDefault();
      e.stopPropagation();
      attempt = newId();
      button.textContent = 'Connecting…';
      button.disabled = true;
      cancel.hidden = false;
      const id = attempt;
      await this.configure(c, async () => {
        await api.connectConnector(c.id, id);
        toast(`${connectionName(c)} connected.`);
      });
      attempt = null;
    });
    cancel.addEventListener('click', (e) => {
      e.preventDefault();
      e.stopPropagation();
      if (attempt) void reported(api.cancelConnection(c.id, attempt)).catch(shown);
    });
    return h('span', { class: 'connector-actions' }, button, cancel);
  }

  /** Editing an already configured connection must not turn it back on. */
  private async configure(c: ConnectorManifest, setup: () => Promise<void>) {
    const run =
      c.readiness.state === 'blocked' && !c.enabled
        ? activateAfterSetup(
            setup,
            async () => (await api.connectors()).find((item) => item.id === c.id),
            () => api.setConnectorEnabled(c.id, true)
          )
        : setup();
    await reported(run).catch(shown);
    await this.load();
  }

  /** Forgets what the connector signed in with: tokens, keys, or the Email account and password. */
  private disconnectButton(c: ConnectorManifest, ready: boolean): HTMLElement | null {
    if (!c.capabilities?.credentials || !(ready || c.auth?.config)) return null;
    const button = h('button', { class: 'btn btn-danger btn-sm' }, 'Disconnect');
    button.addEventListener('click', async () => {
      const body = c.id === EMAIL_CONNECTOR ? 'The account’s settings and its password are deleted from this device.' : 'Its stored sign-in, tokens and keys are deleted from this device. Connect again to use it.';
      if (!(await confirmDialog(`Disconnect ${connectionName(c)}?`, body, 'Disconnect'))) return;
      try {
        await reported(api.disconnectConnector(c.id));
        toast(`${connectionName(c)} disconnected.`);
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
      if (!(await confirmDialog(`Remove ${connectionName(c)}?`, 'The server, its stored credentials and its tool settings are deleted. You can add it again later.', 'Remove'))) return;
      try {
        await reported(api.removeMcpServer(c.id.replace(/^mcp-/, '')));
        openConnectors.delete(c.id);
        toast(`${connectionName(c)} removed.`);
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
    // Apps holds a card with an advanced setting (Podman / Docker): draw it again.
    if (showAdvanced.get() !== this.advanced) this.drawn.delete('apps');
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
