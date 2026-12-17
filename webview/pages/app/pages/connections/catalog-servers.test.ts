/** Tests for the Home Assistant, Gitea and Forgejo catalog entries and the servers Add saves for them. */
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { cwd } from 'node:process';
import test from 'node:test';
import CATALOG from '../../../../shared/connector-catalog.json';
import { CONNECTOR_CATEGORIES, FEATURED_MCP_SERVERS, type ConnectorCatalogEntry } from '../../../../shared/connector-catalog';
import { connectorId, credentialsFor, serverFor, TOKEN_HINTS, webAddress } from './catalog-servers';

const entry = (id: string): ConnectorCatalogEntry => {
  const found = FEATURED_MCP_SERVERS.find((e) => e.id === id);
  assert.ok(found, id);
  return found;
};

test('Home Assistant is its MCP Server integration over HTTP, signed in with a token', () => {
  const ha = entry('mcp-home-assistant');
  assert.equal(ha.category, 'home');
  assert.equal(ha.auth, 'token');
  assert.equal(ha.setup?.address, 'http://homeassistant.local:8123/api/mcp');
  assert.equal(ha.command, undefined);
});

test('Gitea runs the official gitea-mcp and Forgejo the community forgejo-mcp, on this device', () => {
  const gitea = entry('mcp-gitea');
  assert.equal(gitea.command, 'gitea-mcp');
  assert.deepEqual(gitea.args, ['-t', 'stdio']);
  assert.deepEqual(gitea.setup, { address: 'https://gitea.com', addressEnv: 'GITEA_HOST', tokenEnv: 'GITEA_ACCESS_TOKEN' });
  const forgejo = entry('mcp-forgejo');
  assert.equal(forgejo.command, 'forgejo-mcp');
  assert.deepEqual(forgejo.args, ['--transport', 'stdio']);
  assert.deepEqual(forgejo.setup, { address: 'https://codeberg.org', addressEnv: 'FORGEJO_URL', tokenEnv: 'FORGEJO_ACCESS_TOKEN' });
  assert.match(forgejo.description, /community/);
  for (const e of [gitea, forgejo]) assert.equal(e.category, 'developer');
});

test('an entry the user points at their own server has no catalog URL and says where its token comes from', () => {
  for (const e of FEATURED_MCP_SERVERS.filter((x) => x.setup)) {
    assert.equal(e.url, undefined, e.id);
    assert.ok(TOKEN_HINTS[e.id], e.id);
  }
});

test('adding Home Assistant saves an HTTP server at the typed address with Bearer sign-in, the token apart', () => {
  const ha = entry('mcp-home-assistant');
  const server = serverFor(ha, 'http://192.168.1.20:8123/api/mcp');
  assert.deepEqual(server, {
    id: 'home-assistant',
    display_name: 'Home Assistant',
    description: ha.description,
    transport: 'http',
    url: 'http://192.168.1.20:8123/api/mcp',
    auth: { type: 'token', scheme: 'Bearer' },
    request_headers: {},
  });
  assert.deepEqual(credentialsFor(ha, 'llat-123'), { token: 'llat-123' });
  assert.equal(connectorId(ha), 'mcp-home-assistant');
  assert.ok(!JSON.stringify(server).includes('llat-123'));
});

test('adding Gitea saves gitea-mcp with the address in GITEA_HOST and the token only in the keychain', () => {
  const gitea = entry('mcp-gitea');
  const server = serverFor(gitea, 'http://localhost:3000');
  assert.deepEqual(server, {
    id: 'gitea',
    display_name: 'Gitea',
    description: gitea.description,
    transport: 'stdio',
    command: 'gitea-mcp',
    args: ['-t', 'stdio'],
    env: { GITEA_HOST: 'http://localhost:3000' },
    secret_env: ['GITEA_ACCESS_TOKEN'],
  });
  assert.deepEqual(credentialsFor(gitea, 'secret'), { env: { GITEA_ACCESS_TOKEN: 'secret' } });
  assert.deepEqual(serverFor(entry('mcp-forgejo'), 'https://codeberg.org').env, { FORGEJO_URL: 'https://codeberg.org' });
});

test('entries without setup are saved as before', () => {
  const grafana = entry('mcp-grafana');
  assert.deepEqual(serverFor(grafana, grafana.url ?? ''), {
    id: 'grafana',
    display_name: 'Grafana',
    description: grafana.description,
    transport: 'http',
    url: 'http://localhost:8000/mcp',
    auth: { type: 'none' },
    request_headers: {},
  });
  const chrome = entry('mcp-chrome-devtools');
  assert.deepEqual(serverFor(chrome, '').env, {});
  assert.deepEqual(serverFor(chrome, '').secret_env, []);
});

test('only web addresses are accepted', () => {
  assert.equal(webAddress(' https://git.example.org '), 'https://git.example.org');
  assert.equal(webAddress('http://homeassistant.local:8123/api/mcp'), 'http://homeassistant.local:8123/api/mcp');
  assert.equal(webAddress('homeassistant.local:8123'), null);
  assert.equal(webAddress('file:///etc/passwd'), null);
  assert.equal(webAddress(''), null);
});

test('every name, description and category the catalog shows is translated in each language', () => {
  const shown = [...Object.values(CATALOG).flatMap((entries: { name: string; description: string }[]) => entries.flatMap((e) => [e.name, e.description])), ...CONNECTOR_CATEGORIES.map((c) => c.label)];
  for (const lang of ['pt', 'es', 'fr', 'de', 'ar']) {
    const strings = JSON.parse(readFileSync(join(cwd(), `src-tauri/i18n/${lang}.json`), 'utf8')) as Record<string, string>;
    const missing = shown.filter((text) => !strings[text]);
    assert.deepEqual(missing, [], `${lang}.json lacks catalog strings`);
  }
});
