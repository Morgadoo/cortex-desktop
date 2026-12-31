/** After importing an agent: its tool servers, turned off, and the tools it asks for, not given. */
import { api } from '../core/api';
import { connectionName } from '../core/connection-names';
import { state } from '../core/state';
import { h } from '../ui/h';
import { modal } from '../ui/overlay';
import { button, dialogActions, modalHeader, switchInput } from '../ui/ui';
import { type ImportedAgent, type ImportedServer, toolsWith } from './agent-import-model';
import { TOOL_CHOICES } from './agent-tool-choices';

function row(name: string, runs: string | null, toggle: HTMLInputElement | null): HTMLElement {
  toggle?.setAttribute('aria-label', name);
  return h('div', { class: 'setting-row' }, h('div', {}, h('strong', {}, name), runs ? h('pre', { class: 'imported-server' }, runs) : null), toggle);
}

/** Shows what each tool server runs, whole, and what the agent asks for, each with a switch. */
export async function importedAgent(agent: ImportedAgent): Promise<void> {
  if (!agent.servers.length && !agent.here.length && !agent.asks.length && !agent.asksAll) return;
  const has = state.agents.find((a) => a.id === agent.id)?.tools ?? [];
  const given = new Set<string>();
  let all = false;
  // One save at a time, each with every choice made so far.
  let saving: Promise<unknown> = Promise.resolve();
  const give = (change: (on: boolean) => void): HTMLInputElement => {
    const toggle = switchInput(false, (on) => {
      change(on);
      saving = saving.then(async () => {
        const saved = state.agents.find((a) => a.id === agent.id);
        if (saved) state.agents = await api.saveAgent({ ...saved, tools: toolsWith(has, given, all) });
      });
      // The failure is already shown.
      saving = saving.catch(() => {
        change(!on);
        toggle.checked = !on;
      });
    });
    return toggle;
  };
  const tools = (names: string[]) => give((on) => names.forEach((name) => (on ? given.add(name) : given.delete(name))));
  const of = (s: ImportedServer) => agent.asks.filter((t) => t === s.connectorId || t.startsWith(`${s.connectorId}__`));
  const named = new Set(agent.here.flatMap(of));
  const label = (id: string) => TOOL_CHOICES.find((t) => t.id === id)?.label ?? connectionName({ id, display_name: id });
  await modal((close) =>
    h(
      'div',
      { class: 'dialog-small wide' },
      modalHeader(`${agent.name}: what it may use`, close, { flush: true }),
      agent.servers.length
        ? [
            h('strong', {}, 'Tool servers'),
            h('p', { class: 'muted' }, 'They came in the file and are turned off. Once on, a command runs on this computer with your permissions, and an address receives what the agent sends it. Turn on only what you recognise and trust.'),
            ...agent.servers.map((s) => {
              const toggle = switchInput(false, (on) => void api.setConnectorEnabled(s.connectorId, on).catch(() => (toggle.checked = !on)));
              return row(s.name, s.runs, toggle);
            }),
          ]
        : null,
      agent.here.length || agent.asks.length || agent.asksAll
        ? [
            h('strong', {}, 'Already here'),
            h('p', { class: 'muted' }, 'The agent asks for these, and has none of them yet. Turn on only what you want it to use.'),
            ...agent.here.map((s) => row(s.name, s.runs, of(s).length ? tools(of(s)) : null)),
            ...agent.asks.filter((t) => !named.has(t)).map((t) => row(label(t), null, tools([t]))),
            agent.asksAll
              ? row(
                  'All tools',
                  null,
                  give((on) => (all = on))
                )
              : null,
          ]
        : null,
      h('p', { class: 'muted' }, 'You can change this later in Connections and in the agent’s settings.'),
      dialogActions(button({ label: 'Done', variant: 'primary', onClick: close }))
    )
  );
}
