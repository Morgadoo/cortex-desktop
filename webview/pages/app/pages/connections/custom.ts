/**
 * Ligações → Custom: MCP servers added by hand and OpenAPI tool servers. Advanced: shown with
 * "Show advanced options" on, or when asked for. Moved from Settings (R2.8).
 */
import { clear, h } from '../../ui/h';
import { toast } from '../../ui/overlay';
import { card, switchInput } from '../../ui/ui';
import { call, invoke, shown } from '../../core/call';
import { plural } from '../../core/plural';

interface OpenApiServer {
  id: string;
  name: string;
  specUrl: string;
  baseUrl: string;
  enabled: boolean;
  hasKey: boolean;
  operations: number;
}

/** OpenAPI tool servers: each operation of a service's spec becomes a tool (Open WebUI). */
export async function openApiCard(): Promise<HTMLElement> {
  const list = h('div', { class: 'openapi-list' });
  const render = (servers: OpenApiServer[]) =>
    clear(
      list,
      servers.length
        ? servers.map((s) =>
            h(
              'div',
              { class: 'setting-row' },
              h('div', {}, h('strong', {}, s.name), h('small', { class: 'muted' }, `${plural(s.operations, { one: '{0} tool', other: '{0} tools' })} · ${s.baseUrl}${s.hasKey ? ' · key saved' : ''}`)),
              h(
                'div',
                { class: 'row-actions' },
                h(
                  'button',
                  {
                    class: 'link-btn',
                    title: 'Fetch the spec again',
                    on: {
                      click: () =>
                        void call<OpenApiServer[]>('chat_refresh_openapi_server', { id: s.id })
                          .then((v) => {
                            render(v);
                            toast('Refreshed.');
                          })
                          .catch(shown),
                    },
                  },
                  'Refresh'
                ),
                h(
                  'button',
                  {
                    class: 'link-btn',
                    on: {
                      click: () => void call<OpenApiServer[]>('chat_delete_openapi_server', { id: s.id }).then(render).catch(shown),
                    },
                  },
                  'Remove'
                ),
                switchInput(s.enabled, (v) => void invoke<OpenApiServer[]>('chat_toggle_openapi_server', { id: s.id, enabled: v }).then(render))
              )
            )
          )
        : h('p', { class: 'muted' }, 'No API servers yet.')
    );
  render(await invoke<OpenApiServer[]>('chat_openapi_servers'));
  const name = h('input', { class: 'input', placeholder: 'Name (optional; the spec’s title otherwise)' });
  const url = h('input', { class: 'input', placeholder: 'https://api.example.com/openapi.json' });
  const key = h('input', { class: 'input', type: 'password', placeholder: 'Bearer token, if the API needs one' });
  const add = h('button', { class: 'btn btn-primary' }, 'Add API');
  add.addEventListener('click', async () => {
    if (!url.value.trim()) return void toast('Give the address of the OpenAPI spec (JSON).', 'error');
    add.setAttribute('disabled', '');
    try {
      render(await call<OpenApiServer[]>('chat_add_openapi_server', { name: name.value, specUrl: url.value, key: key.value.trim() || null }));
      name.value = url.value = key.value = '';
      toast('Added. Its operations are now tools; reads run freely, changes follow your mode.');
    } catch {
      // Already shown.
    } finally {
      add.removeAttribute('disabled');
    }
  });
  return card(
    h('h3', {}, 'API tool servers (OpenAPI)'),
    h('p', { class: 'muted' }, 'Point to any service’s OpenAPI spec: each operation becomes a tool. GET operations run as reads; anything that changes data follows the approval mode.'),
    list,
    h('label', { class: 'field-label' }, 'Spec address'),
    url,
    h('label', { class: 'field-label' }, 'Name'),
    name,
    h('label', { class: 'field-label' }, 'API key'),
    key,
    h('div', { class: 'card-actions' }, add)
  );
}

/** Adds an MCP server by URL or command; `added` runs once it is saved, so the page lists it. */
export function mcpCard(added: () => void): HTMLElement {
  const name = h('input', { class: 'input', placeholder: 'Name, e.g. GitHub' });
  const kind = h('select', { class: 'input' }, h('option', { value: 'http' }, 'Remote server (URL)'), h('option', { value: 'stdio' }, 'Local command'));
  const target = h('input', { class: 'input', placeholder: 'https://example.com/mcp' });
  const auth = h('select', { class: 'input' }, h('option', { value: 'none' }, 'No authentication'), h('option', { value: 'oauth' }, 'OAuth sign-in'));
  const authRow = h('div', {}, h('label', { class: 'field-label' }, 'Authentication'), auth);
  kind.addEventListener('change', () => {
    target.placeholder = kind.value === 'http' ? 'https://example.com/mcp' : 'npx -y @modelcontextprotocol/server-everything';
    authRow.hidden = kind.value !== 'http';
  });
  const add = h('button', { class: 'btn btn-primary' }, 'Add server');
  add.addEventListener('click', async () => {
    const display = name.value.trim();
    const value = target.value.trim();
    if (!display || !value) return void toast('Give the server a name and an address.', 'error');
    const id =
      display
        .toLowerCase()
        .replace(/[^a-z0-9]+/g, '-')
        .replace(/^-|-$/g, '') || 'server';
    const [command = '', ...args] = value.split(/\s+/);
    const server =
      kind.value === 'http'
        ? { id, display_name: display, transport: 'http', url: value, auth: auth.value === 'oauth' ? { type: 'oauth', scopes: [] } : { type: 'none' }, request_headers: {} }
        : { id, display_name: display, transport: 'stdio', command, args, env: {}, secret_env: [] };
    try {
      await call('save_mcp_server', { server });
      toast(`${display} added. It is listed under Apps.`);
      added();
      name.value = '';
      target.value = '';
    } catch {
      // Already shown.
    }
  });
  return card(
    h('h3', {}, 'MCP servers'),
    h('p', { class: 'muted' }, 'Connect any Model Context Protocol server. Its tools appear under Apps.'),
    h('label', { class: 'field-label' }, 'Name'),
    name,
    h('label', { class: 'field-label' }, 'Type'),
    kind,
    h('label', { class: 'field-label' }, 'Address or command'),
    target,
    authRow,
    h('div', { class: 'card-actions' }, add)
  );
}
