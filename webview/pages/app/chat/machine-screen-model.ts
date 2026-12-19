/**
 * When the chat of an agent with its own computer shows that computer's screen beside the steps
 * (change `agent-computer-ux`): while the machine runs, unless the person collapsed it in this
 * chat. The collapse is kept per chat, the most recent ones only.
 */

/** How many chats' collapse is remembered; older ones open again. */
export const COLLAPSED_KEPT = 200;

export interface ScreenFacts {
  /** The chat's agent has a machine. */
  hasMachine: boolean;
  /** Its machine runs now. */
  running: boolean;
  /** The person collapsed the screen in this chat. */
  collapsed: boolean;
}

/** Whether the screen opens by itself beside this chat's steps. */
export function opensInChat(facts: ScreenFacts): boolean {
  return facts.hasMachine && facts.running && !facts.collapsed;
}

/** The collapsed chats with `chat` collapsed (or not), newest last, at most `COLLAPSED_KEPT`. */
export function withCollapsed(list: readonly string[], chat: string, collapsed: boolean): string[] {
  const rest = list.filter((c) => c !== chat);
  return (collapsed ? [...rest, chat] : rest).slice(-COLLAPSED_KEPT);
}
