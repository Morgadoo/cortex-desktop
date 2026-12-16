/** The settings card for the local API server and its widget (Settings → Developer). */
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { modal, toast } from '../ui/overlay';
import { clockHour12 } from '../core/clock';
import { state } from '../core/state';
import { card, modalHeader, switchInput } from '../ui/ui';
import { row } from './row';
import { call, invoke } from '../core/call';

interface WidgetSettings {
  enabled: boolean;
  model: string;
  origins: string[];
}

interface ApiServerView {
  settings: { enabled: boolean; port: number; widget: WidgetSettings };
  status: { running: boolean; address: string | null; error: string | null };
  token: string | null;
  widgetToken: string | null;
}

/** The local OpenAI-compatible API: other apps on this computer use the models set up here. */
export async function apiServerCard(): Promise<HTMLElement> {
  const body = h('div', {});
  const render = (view: ApiServerView) => {
    const port = h('input', { class: 'input small', type: 'number', min: '1024', max: '65535', value: String(view.settings.port), style: { width: '110px' } });
    const save = async (enabled: boolean, regenerateToken = false, widget: WidgetSettings = view.settings.widget, regenerateWidgetToken = false) => {
      try {
        render(await call<ApiServerView>('chat_save_api_server', { settings: { enabled, port: Number(port.value) || 8484, widget }, regenerateToken, regenerateWidgetToken }));
      } catch {
        // Already shown.
      }
    };
    port.addEventListener('change', () => void save(view.settings.enabled));
    const copyable = (label: string, value: string) =>
      h('div', { class: 'copy-row' }, h('span', { class: 'muted' }, label), h('code', {}, value), h('button', { class: 'link-btn', on: { click: () => void navigator.clipboard.writeText(value).then(() => toast('Copied.')) } }, 'Copy'));
    const s = view.status;
    const details = view.settings.enabled
      ? [
          s.running && s.address ? copyable('Base URL', s.address) : h('p', { class: 'error-text' }, s.error ?? 'Not running.'),
          view.token ? copyable('API key', view.token) : null,
          s.running && s.address && view.token
            ? h(
                'pre',
                { class: 'api-example' },
                `curl ${s.address}/chat/completions \\\n  -H "Authorization: Bearer ${view.token.slice(0, 9)}…" \\\n  -H "Content-Type: application/json" \\\n  -d '{"model": "${state.model ?? 'vendor/model'}", "messages": [{"role": "user", "content": "Hello"}]}'\n\n# As an MCP server, e.g. for Claude Code:\nclaude mcp add --transport http cortex ${s.address.replace(/\/v1$/, '')}/mcp \\\n  --header "Authorization: Bearer ${view.token.slice(0, 9)}…"`
              )
            : null,
          h('div', { class: 'card-actions' }, logButton(), h('button', { class: 'btn btn-secondary', on: { click: () => void save(true, true) } }, 'New API key')),
          widgetSection(view, (widget, regenerate) => void save(true, false, widget, regenerate)),
        ]
      : [];
    clear(
      body,
      row(
        'Local API',
        'Lets scripts, editors and other apps on this computer use your models and agents (as agent/<id>) through an OpenAI-compatible API (/v1/chat/completions, /v1/models) or an Anthropic-style one (/v1/messages, key in x-api-key), serves an MCP server at /mcp (search your libraries, ask a model or agent, run tasks from an editor or coding agent), and starts scheduled tasks like webhooks (GET /v1/tasks, POST /v1/tasks/{id}/run with an optional input). Only this computer can reach it, and every request needs the API key.',
        switchInput(view.settings.enabled, (v) => void save(v))
      ),
      row('Port', '', port),
      details
    );
  };
  render(await invoke<ApiServerView>('chat_api_server'));
  return card(body);
}

/**
 * The website widget (Onyx's): a chat bubble for web pages, answered by one model or agent
 * through the local API, with its own key and a list of pages allowed to use it.
 */
function widgetSection(view: ApiServerView, save: (widget: WidgetSettings, regenerate: boolean) => void): HTMLElement {
  const w = view.settings.widget ?? { enabled: false, model: '', origins: [] };
  const who = h(
    'select',
    { class: 'input', 'aria-label': 'Who answers' },
    h('option', { value: '' }, 'The default model'),
    state.agents.map((a) => h('option', { value: `agent/${a.id}`, selected: w.model === `agent/${a.id}` }, a.name))
  );
  if (w.model && !w.model.startsWith('agent/')) who.append(h('option', { value: w.model, selected: true }, w.model));
  const origins = h('textarea', { class: 'input mono', rows: 3, placeholder: 'https://intranet.example.com\nhttp://localhost:3000' }, w.origins.join('\n'));
  const current = (): WidgetSettings => ({ enabled: w.enabled, model: who.value, origins: origins.value.split(/\s+/).filter(Boolean) });
  who.addEventListener('change', () => save(current(), false));
  const base = view.status.address?.replace(/\/v1$/, '') ?? 'http://127.0.0.1:8484';
  const snippet = view.widgetToken ? `<script src="${base}/widget.js" data-key="${view.widgetToken}" data-title="Ask us" defer></script>` : '';
  return h(
    'div',
    { class: 'widget-settings' },
    h('h4', { class: 'subhead' }, 'Website widget'),
    row(
      'Chat bubble for web pages',
      'Pages you list get a chat bubble answered by the model or agent you choose. It has its own key, which can do nothing else, and pages cannot change its instructions. Pages opened on this computer reach it: an intranet page, your own site, documentation.',
      switchInput(w.enabled, (v) => save({ ...current(), enabled: v }, false))
    ),
    w.enabled
      ? [
          h('label', { class: 'field-label' }, 'Who answers'),
          who,
          h('label', { class: 'field-label' }, 'Pages allowed (origins, one per line; null for files opened from disk)'),
          origins,
          h(
            'div',
            { class: 'card-actions' },
            h('button', { class: 'btn btn-secondary', on: { click: () => save(current(), true) } }, 'New widget key'),
            h(
              'button',
              {
                class: 'btn btn-primary',
                on: {
                  click: () => {
                    save(current(), false);
                    toast('Saved.');
                  },
                },
              },
              'Save'
            )
          ),
          snippet ? h('label', { class: 'field-label' }, 'Add to the page') : null,
          snippet ? h('pre', { class: 'api-example' }, snippet) : null,
          snippet ? h('div', { class: 'card-actions' }, h('button', { class: 'btn btn-secondary', on: { click: () => void navigator.clipboard.writeText(snippet).then(() => toast('Copied.')) } }, 'Copy snippet')) : null,
        ]
      : null
  );
}

/** The local API's latest requests: when, which endpoint and model, the status and how long. */
function logButton(): HTMLElement {
  type Entry = { at: string; endpoint: string; model: string; status: number; ms: number };
  const button = h('button', { class: 'btn btn-ghost' }, icon('list', 14), 'Recent requests');
  button.addEventListener('click', () => {
    void modal((close) => {
      const table = h('div', { class: 'api-log' }, h('p', { class: 'muted' }, 'Loading…'));
      const load = () =>
        void invoke<Entry[]>('chat_api_server_log').then((entries) =>
          clear(
            table,
            entries.length
              ? h(
                  'table',
                  { class: 'data-table' },
                  h(
                    'thead',
                    {},
                    h(
                      'tr',
                      {},
                      ['Time', 'Endpoint', 'Model', 'Status', 'Took'].map((t) => h('th', {}, t))
                    )
                  ),
                  h(
                    'tbody',
                    {},
                    entries.map((e) =>
                      h(
                        'tr',
                        {},
                        h('td', {}, new Date(e.at).toLocaleTimeString(undefined, { hour12: clockHour12() })),
                        h('td', {}, e.endpoint),
                        h('td', { class: 'mono' }, e.model || '—'),
                        h('td', { class: e.status >= 400 ? 'error-text' : '' }, String(e.status)),
                        h('td', {}, e.ms >= 1000 ? `${(e.ms / 1000).toFixed(1)} s` : `${e.ms} ms`)
                      )
                    )
                  )
                )
              : h('p', { class: 'muted' }, 'No requests since Cortex started.')
          )
        );
      load();
      return h('div', { class: 'dialog-small wide' }, modalHeader('Recent requests', close, { flush: true, actions: [h('button', { class: 'btn btn-ghost btn-sm', on: { click: load } }, 'Refresh')] }), table);
    });
  });
  return button;
}
