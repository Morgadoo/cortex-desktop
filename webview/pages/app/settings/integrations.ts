/** The settings card for the local API server (Settings → Developer). */
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { modal, toast } from '../ui/overlay';
import { state } from '../core/state';
import { card, modalHeader, switchInput } from '../ui/ui';
import { row } from './row';
import { call, invoke } from '../core/call';
import { formatNumber, formatWhen } from '../core/locale';

interface ApiServerView {
  settings: { enabled: boolean; port: number; confidentialLibraries: boolean };
  status: { running: boolean; address: string | null; error: string | null };
  token: string | null;
}

/** The local OpenAI-compatible API: other apps on this computer use the models set up here. */
export async function apiServerCard(): Promise<HTMLElement> {
  const body = h('div', {});
  const render = (view: ApiServerView) => {
    const port = h('input', { class: 'input small', type: 'number', min: '1024', max: '65535', value: String(view.settings.port), style: { width: '110px' } });
    const save = async (enabled: boolean, regenerateToken = false, confidentialLibraries = view.settings.confidentialLibraries) => {
      try {
        render(await call<ApiServerView>('chat_save_api_server', { settings: { enabled, port: Number(port.value) || 8484, confidentialLibraries }, regenerateToken }));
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
          // Off by default: a client here may hand what it gets to a model in the cloud (R5.10).
          row(
            'Confidential libraries',
            'Let the MCP library search return confidential libraries. The app that asks may send them on to a model in the cloud.',
            switchInput(view.settings.confidentialLibraries, (v) => void save(true, false, v))
          ),
          h('div', { class: 'card-actions' }, logButton(), h('button', { class: 'btn btn-secondary', on: { click: () => void save(true, true) } }, 'New API key')),
        ]
      : [];
    clear(
      body,
      row(
        'Local API',
        'Lets scripts, editors and other apps on this computer use your models and agents (as agent/<id>) through an OpenAI-compatible API (/v1/chat/completions, /v1/models) or an Anthropic-style one (/v1/messages, key in x-api-key), serves an MCP server at /mcp (search your libraries, ask a model or agent, run tasks from an editor or coding agent), and starts routines like webhooks (GET /v1/tasks, POST /v1/tasks/{id}/run with an optional input). Only this computer can reach it, and every request needs the API key.',
        switchInput(view.settings.enabled, (v) => void save(v))
      ),
      row('Port', '', port),
      details
    );
  };
  render(await invoke<ApiServerView>('chat_api_server'));
  return card(body);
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
                      ['Time', 'Request path', 'Model', 'Status', 'Duration'].map((t) => h('th', {}, t))
                    )
                  ),
                  h(
                    'tbody',
                    {},
                    entries.map((e) =>
                      h(
                        'tr',
                        {},
                        h('td', {}, formatWhen(e.at, { timeStyle: 'medium' })),
                        h('td', {}, e.endpoint),
                        h('td', { class: 'mono' }, e.model || '—'),
                        h('td', { class: e.status >= 400 ? 'error-text' : '' }, String(e.status)),
                        h('td', {}, e.ms >= 1000 ? `${formatNumber(e.ms / 1000, 1, true)} s` : `${e.ms} ms`)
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
