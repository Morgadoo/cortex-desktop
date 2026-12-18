/**
 * The agent's computer, live, beside the chat's steps (change `agent-computer-ux`): the chat of an
 * agent with its own computer opens that computer's screen as a side-panel tab while the machine
 * runs, view only, with "Take control" in its bar. Collapsing it (its "Hide screen", the tab's
 * close, or the header button) is kept per chat; the header button opens it again. Opening the
 * chat from Activity shows it too: it is the same chat view.
 */
import type { Agent, MachineState } from '../core/generated/ipc';
import { h } from '../ui/h';
import { icon } from '../ui/icons';
import { invoke } from '../core/call';
import { json } from '../core/prefs';
import { closeSidePanelTab, openPanelId, openSidePanel } from '../canvas/side-panel';
import { agentScreen } from '../pages/agent-screen';
import { opensInChat, withCollapsed } from './machine-screen-model';
import { state } from '../core/state';

const collapsedChats = json<string[]>('cortex.machineScreenCollapsed', () => []);

/** The side-panel tab of chat `chat`'s screen. */
const tabId = (chat: string) => ['machine', 'screen', chat].join(':');

function setCollapsed(chat: string, on: boolean) {
  collapsedChats.set(withCollapsed(collapsedChats.get(), chat, on));
}

/** The machine screen of one chat: opens it when it should, and the header button. */
export class ChatMachineScreen {
  private checking = false;

  constructor(
    private chat: string,
    /** Whether the chat is on screen now (a hidden chat's screen ends its stream). */
    private visible: () => boolean,
    /** The agent the chat is with, if any. */
    private agentId: () => string | null | undefined
  ) {}

  private agent(): Agent | undefined {
    const id = this.agentId();
    return id ? state.agents.find((a) => a.id === id) : undefined;
  }

  private isOpen(): boolean {
    return openPanelId() === tabId(this.chat) && !!document.querySelector(`.chat-machine-screen[data-chat="${CSS.escape(this.chat)}"]`)?.isConnected;
  }

  /** Opens the screen beside the steps when its machine runs and it was not collapsed here. */
  async sync(): Promise<void> {
    const agent = this.agent();
    if (!agent?.machine || this.checking || this.isOpen()) return;
    if (collapsedChats.get().includes(this.chat)) return;
    this.checking = true;
    try {
      const state = await invoke<MachineState>('chat_agent_machine', { id: agent.id }).catch(() => null);
      if (opensInChat({ hasMachine: true, running: state?.state === 'running', collapsed: collapsedChats.get().includes(this.chat) }) && this.visible()) this.open(agent);
    } finally {
      this.checking = false;
    }
  }

  private open(agent: Agent) {
    const content = h('div', { class: 'chat-machine-screen', 'data-chat': this.chat });
    const screen = agentScreen(agent.id, () => {
      if (screen.isOpen()) return;
      // Closed by the person (its "Hide screen" or the tab's close), not by leaving the chat.
      if (!content.isConnected || this.visible()) {
        setCollapsed(this.chat, true);
        if (content.isConnected) closeSidePanelTab(tabId(this.chat));
      }
    });
    content.append(screen.bar, screen.el);
    screen.bar.hidden = false;
    openSidePanel(tabId(this.chat), content, `${agent.name}: screen`);
    screen.open();
  }

  /** The header button: shows the screen again, or hides it. Null for an agent without a machine. */
  button(): HTMLElement | null {
    const agent = this.agent();
    if (!agent?.machine) return null;
    const open = this.isOpen();
    return h(
      'button',
      {
        class: `icon-btn${open ? ' active' : ''}`,
        title: open ? 'Hide the agent’s screen' : 'Show the agent’s screen',
        'aria-pressed': open ? 'true' : 'false',
        on: {
          click: () => {
            if (this.isOpen()) {
              setCollapsed(this.chat, true);
              closeSidePanelTab(tabId(this.chat));
            } else {
              setCollapsed(this.chat, false);
              void this.sync();
            }
          },
        },
      },
      icon('monitor', 17)
    );
  }
}
