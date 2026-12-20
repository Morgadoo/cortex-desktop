/** Project links organise the workforce without changing what an agent can read. */
import { api } from '../core/api';
import { reported } from '../core/call';
import { changed, navigate, state } from '../core/state';
import { h } from '../ui/h';
import { modal } from '../ui/overlay';
import { button, modalHeader } from '../ui/ui';
import { newAgent } from './agent-actions';

export async function projectAgents(projectId: string) {
  const agents = await reported(api.agents());
  state.agents = [...agents];
  const linked = (agent: (typeof agents)[number]) => Boolean(agent.projectIds?.includes(projectId));
  agents.sort((a, b) => Number(linked(b)) - Number(linked(a)) || a.name.localeCompare(b.name));
  return modal((close) => {
    const create = button({
      variant: 'primary',
      icon: 'plus',
      label: 'New agent',
      onClick: () => {
        close();
        void newAgent(undefined, projectId);
      },
    });
    const rows = agents.map((agent) => {
      const box = h('input', { type: 'checkbox', checked: linked(agent), 'aria-label': agent.name });
      box.onchange = async () => {
        box.disabled = true;
        try {
          const current = state.agents.find((a) => a.id === agent.id) ?? agent;
          const ids = new Set(current.projectIds);
          if (box.checked) ids.add(projectId);
          else ids.delete(projectId);
          state.agents = await reported(api.saveAgent({ ...current, projectIds: [...ids] }));
          changed();
        } catch {
          box.checked = !box.checked;
        } finally {
          box.disabled = false;
        }
      };
      return h(
        'div',
        { class: 'wizard-when' },
        box,
        h(
          'button',
          {
            class: 'link-btn no-translate',
            on: {
              click: () => {
                close();
                navigate({ kind: 'agent', id: agent.id });
              },
            },
          },
          agent.name
        )
      );
    });
    return h('div', { class: 'dialog-small agent-editor' }, modalHeader('Agents', close, { flush: true }), create, ...rows);
  });
}
