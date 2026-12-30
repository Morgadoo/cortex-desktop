/** The folders of the open chat (+ → Folders), shown in the message box as attached files are. */
import { Composer } from './composer';
import { api } from '../../core/api';
import { invoke, reported } from '../../core/call';
import type { ChatEvent } from '../../core/generated/ipc';
import { state } from '../../core/state';
import { openFolderPoints } from '../folder-points';
import { toast } from '../../ui/overlay';
import { folderChip, folderLabel } from './folder-chip';
import { newChatFolders } from '../send';

/** A folder the person lets a chat change, as `chat_grants` lists it. */
interface FolderGrant {
  id: string;
  conversation: string;
  folder?: string | null;
}

const methods = {
  /** Reads the chat's folders again: on opening it, and after one is added or taken off. */
  async loadGrants(this: Composer) {
    const id = this.conversationId;
    // A chat not sent yet keeps its folders until the first message.
    const folders = id ? ((await api.conversation(id).catch(() => null))?.folders ?? []) : newChatFolders();
    const grants = id && folders.length ? await invoke<FolderGrant[]>('chat_grants').catch(() => []) : [];
    if (this.conversationId !== id) return;
    this.changeable = new Map(grants.flatMap((g) => (g.conversation === id && g.folder ? [[g.folder, g.id] as const] : [])));
    this.granted = [...folders];
    this.renderChips();
  },

  grantChips(this: Composer): HTMLElement[] {
    const id = this.conversationId;
    return this.granted.map((dir) => {
      const can = id && this.changeable.has(dir) ? { points: () => void openFolderPoints(id, dir, dir), readOnly: () => void this.makeReadOnly(dir) } : undefined;
      return folderChip(dir, () => void this.removeGrant(dir), can);
    });
  },

  /** From the next call on, the chat only reads the folder. */
  async makeReadOnly(this: Composer, dir: string) {
    const done = await reported(invoke('chat_grants', { revoke: this.changeable.get(dir) }));
    if (done) toast(`This chat can only read ${folderLabel(dir, this.granted)} now.`);
    await this.loadGrants();
  },

  /** Reads the folders again once the chat asked to change one. */
  afterAsking(this: Composer, event: ChatEvent) {
    if (event.type !== 'toolEnd' || event.conversationId !== this.conversationId) return;
    const asked = state.live.get(event.conversationId)?.parts.some((p) => p.kind === 'tool' && p.callId === event.callId && p.name === 'request_capability');
    if (asked) void this.loadGrants();
  },

  async removeGrant(this: Composer, dir: string) {
    const label = folderLabel(dir, this.granted);
    const id = this.conversationId;
    if (id) {
      const removed = await reported(api.removeChatFolder(id, dir));
      if (removed && this.running()) {
        toast(`${label} is taken off. A step already running finishes, and what was read stays in this chat.`);
      }
    } else {
      const pending = newChatFolders();
      if (pending.includes(dir)) pending.splice(pending.indexOf(dir), 1);
    }
    await this.loadGrants();
  },
};

type Methods = typeof methods;
declare module './composer' {
  interface Composer extends Methods {}
}

Object.assign(Composer.prototype, methods);
