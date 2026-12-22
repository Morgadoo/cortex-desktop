/** Project links organise the workforce without changing what an agent can read. */
import { api } from '../core/api';
import { reported } from '../core/call';
import { assign } from './assign-project';
import { ownerOf } from '../core/project-owners';
import { navigate, state } from '../core/state';
import { h } from '../ui/h';
import { modal } from '../ui/overlay';
import { button, modalHeader } from '../ui/ui';
import { newAgent } from './agent-actions';
import { agentName, avatar } from './agent-list';

export async function projectAgents(projectId: string) {
  const agents = await reported(api.agents());
  state.agents = [...agents];
  const linked = (agent: (typeof agents)[number]) => ownerOf('agentIds', agent.id)?.id === projectId;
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
          await reported(assign('agentIds', agent.id, box.checked ? projectId : null));
        } catch {
          // reported already displayed the error.
        } finally {
          box.checked = linked(agent);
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
          avatar(agent),
          ...agentName(agent)
        )
      );
    });
    return h('div', { class: 'dialog-small agent-editor' }, modalHeader('Agents', close, { flush: true }), create, ...rows);
  });
}
