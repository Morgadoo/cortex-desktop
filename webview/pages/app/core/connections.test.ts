/**
 * Guards Ligações as the one place where connections are set up (R2.8): no settings card or
 * module sets one up, every entry point opens Ligações, the settings search points there, and
 * the catalogue keeps the reserved Hub type.
 */
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { join, relative, sep } from 'node:path';
import { cwd } from 'node:process';
import test from 'node:test';
import CATALOG from '../../../shared/connector-catalog.json';
import { RESERVED_CONNECTIONS } from '../../../shared/connector-catalog';
import { aboutContainerEngine, activateAfterSetup, advancedParts, CONNECTION_GROUPS, HUB_TEXT, connectionActive, connectionGroupFor, connectionsView, groupOf, openConnections, showsContainerEngine } from './connections';
import { state } from './state';
import { SETTINGS } from '../settings/schema';

// The tests are bundled into a temporary folder and run from the repository's root.
const APP = join(cwd(), 'webview', 'pages', 'app');

/** Every interface source file, as a path under `pages/app` with `/` separators. */
function sources(): string[] {
  return readdirSync(APP, { recursive: true, withFileTypes: true })
    .filter((e) => e.isFile() && e.name.endsWith('.ts') && !e.name.endsWith('.test.ts') && !e.parentPath.includes('generated'))
    .map((e) => relative(APP, join(e.parentPath, e.name)).split(sep).join('/'));
}

const read = (file: string) => readFileSync(join(APP, file), 'utf8');

test('F52: blocked connections are off and excluded from Turned on even with a saved on preference', () => {
  const blocked = { enabled: true, readiness: { state: 'blocked' } };
  const ready = { enabled: true, readiness: { state: 'ready' } };
  assert.deepEqual([blocked, { ...blocked, enabled: false }, ready, { ...ready, enabled: false }].filter(connectionActive), [ready]);
});

test('F52: setup precedes activation and cancellation, missing connections and existing preferences cause no write', async () => {
  for (const state of ['blocked', 'needs_auth', 'missing', 'ready']) {
    for (const enabled of [false, true]) {
      const calls: string[] = [];
      await activateAfterSetup(
        async () => {
          calls.push('setup');
        },
        async () => {
          calls.push('refresh');
          return state === 'missing' ? undefined : { enabled, readiness: { state } };
        },
        async () => {
          calls.push('enable');
        }
      );
      assert.deepEqual(calls, state === 'ready' && !enabled ? ['setup', 'refresh', 'enable'] : ['setup', 'refresh']);
    }
  }
});

/** The backend commands that set up a connection: only Ligações may call them. */
const CONNECTION_COMMANDS = [
  'save_mcp_server',
  'chat_openapi_servers',
  'chat_add_openapi_server',
  'chat_refresh_openapi_server',
  'chat_delete_openapi_server',
  'chat_toggle_openapi_server',
  'chat_search_settings',
  'chat_save_search_settings',
  'chat_try_search_key',
  'chat_calendar_sources',
  'chat_set_calendar_sources',
  'chat_pick_calendar_file',
  'chat_telegram',
  'chat_save_telegram',
  'chat_set_telegram_token',
  'chat_slack',
  'chat_save_slack',
  'chat_set_slack_tokens',
  'chat_discord',
  'chat_save_discord',
  'chat_set_discord_token',
];

const isLigacoes = (file: string) => file === 'pages/connections.ts' || file.startsWith('pages/connections/');

test('only Ligações calls the commands that set up a connection', () => {
  const files = sources();
  assert.ok(files.includes('pages/connections.ts'), 'the scan sees the page');
  const callers = new Set<string>();
  for (const file of files) {
    const code = read(file);
    for (const command of CONNECTION_COMMANDS) {
      if (!code.includes(`'${command}'`)) continue;
      callers.add(command);
      assert.ok(isLigacoes(file), `${file} calls ${command}: set connections up in Ligações`);
    }
  }
  // The list names real calls, so a renamed command does not quietly leave the guard.
  assert.deepEqual([...callers].sort(), [...CONNECTION_COMMANDS].sort());
});

test('no settings section or card configures a connection', () => {
  const pattern = /web.?search|mcp|openapi|api tool|calendar|contacts|telegram|slack|discord|connector|connection/i;
  for (const s of SETTINGS) assert.ok(!pattern.test(`${s.id} ${s.label}`), `${s.id} belongs in Ligações`);
  assert.ok(!SETTINGS.some((s) => (s.section as string) === 'connections'), 'no Connections section');
  // The cards registry, as written: none of the moved cards is drawn in Settings.
  for (const file of sources().filter((f) => f.startsWith('settings/'))) {
    assert.ok(!/\b(searchCard|mcpCard|openApiCard|calendarCard|calendarRow|telegramRow|slackRow|discordRow)\b/.test(read(file)), `${file} draws a connection card`);
  }
});

test('every entry point opens Ligações', () => {
  for (const file of sources()) {
    assert.ok(!read(file).includes("page: 'connectors'"), `${file} opens the old Connectors page`);
  }
  for (const file of ['shell/search.ts', 'shell/sidebar.ts', 'chat/composer/plus-menu.ts', 'chat/home-view.ts', 'pages/libraries.ts', 'settings/dialog.ts', 'pages/connections.ts']) {
    assert.match(read(file), /openConnections\(/, `${file} opens Ligações through openConnections`);
  }
  // Ctrl+K reaches each group: its items name the group (`palette-items.ts`), and its runner
  // opens it through openConnections (`palette-run.ts`, tested in `palette-model.test.ts`).
  const palette = read('shell/palette-items.ts');
  for (const group of ['web-search', 'messengers', 'custom']) assert.ok(palette.includes(`{ kind: 'connections', group: '${group}' }`), `Ctrl+K opens ${group}`);
  assert.match(read('shell/palette-run.ts'), /fx\.openConnections\(action\.group\)/);
});

test('openConnections opens the page at the group asked for', () => {
  // `navigate` schedules a redraw; there is no window here.
  globalThis.requestAnimationFrame ??= () => 0;
  openConnections('messengers');
  assert.deepEqual(state.view, { kind: 'page', page: 'connections', group: 'messengers' });
  assert.equal(groupOf(state.view), 'messengers');
  openConnections();
  assert.deepEqual(state.view, { kind: 'page', page: 'connections' });
  assert.equal(groupOf(state.view), 'apps');
  assert.deepEqual(connectionsView('custom'), { kind: 'page', page: 'connections', group: 'custom' });
  assert.deepEqual(
    CONNECTION_GROUPS.map((g) => g.id),
    ['apps', 'web-search', 'messengers', 'custom']
  );
});

test('the container engine shows only where something needs it, or with advanced options', () => {
  const plain = { machine: undefined };
  assert.equal(showsContainerEngine(false, [plain], false), false);
  assert.equal(showsContainerEngine(true, [], false), true);
  assert.equal(showsContainerEngine(false, [], true), true, 'someone was sent to it');
  assert.equal(showsContainerEngine(false, [plain, { machine: {} }], false), true, 'an agent has a machine');
});

test('the settings search sends a search for a connection to its group', () => {
  assert.equal(connectionGroupFor('mcp'), 'custom');
  assert.equal(connectionGroupFor('OpenAPI'), 'custom');
  assert.equal(connectionGroupFor('telegram'), 'messengers');
  assert.equal(connectionGroupFor('disc'), 'messengers');
  assert.equal(connectionGroupFor('web search'), 'web-search');
  assert.equal(connectionGroupFor('brave'), 'web-search');
  assert.equal(connectionGroupFor('rss'), 'web-search');
  assert.equal(connectionGroupFor('OPML'), 'web-search');
  assert.equal(connectionGroupFor('calendar'), 'apps');
  assert.equal(connectionGroupFor('connectors'), 'apps');
  assert.equal(connectionGroupFor('Podman'), 'apps');
  assert.equal(aboutContainerEngine(' Docker '), true);
  assert.equal(aboutContainerEngine('dock'), false);
  for (const unrelated of ['', '  ', 'theme', 'vim keys', 'language', 'a', 'telegram theme']) assert.equal(connectionGroupFor(unrelated), null, unrelated);
});

test('a connection is found by its words in Portuguese too, with or without accents', () => {
  const pt: Record<string, string> = JSON.parse(readFileSync(join(cwd(), 'src-tauri', 'i18n', 'pt.json'), 'utf8'));
  const group = (query: string) => connectionGroupFor(query, (text) => pt[text] ?? null);
  for (const [query, id] of [
    ['calendário', 'apps'],
    ['calendario', 'apps'],
    ['contactos', 'apps'],
    ['telemóvel', 'messengers'],
    ['notícias', 'web-search'],
    ['pesquisa web', 'web-search'],
    ['calendar', 'apps'],
  ] as const)
    assert.equal(group(query), id, query);
  assert.equal(group('língua'), null);
});

test('the catalogue reserves the Hub type, shown but not addable', () => {
  const hub = RESERVED_CONNECTIONS.find((e) => e.type === 'hub');
  assert.ok(hub, 'a reserved Hub entry');
  assert.equal(hub.availability, 'soon');
  assert.equal(hub.category, 'hub');
  // Nothing that could save it as a server.
  assert.equal(hub.url, undefined);
  assert.equal(hub.command, undefined);
  // The page's copy, which the strings catalogue translates, says the same.
  assert.equal(hub.name, HUB_TEXT.label);
  assert.equal(hub.description, HUB_TEXT.description);
  // The Hub is not offered among the servers that can be added.
  assert.ok(!CATALOG.featured.some((e) => e.id === 'hub'));
  assert.ok(!CATALOG.builtin.some((e) => e.id === 'hub'));
});

test('Ligações in simple mode hides MCP, the search and the engine facts; advanced shows them', () => {
  assert.deepEqual(advancedParts(false), { addMcpServer: false, search: false, customTab: false, engineFacts: false });
  assert.deepEqual(advancedParts(true), { addMcpServer: true, search: true, customTab: true, engineFacts: true });
});
