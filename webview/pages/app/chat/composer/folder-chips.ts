/** The folders the open chat may read (+ → Folders), shown in the message box as attached files are. */
import { Composer } from './composer';
import { api } from '../../core/api';
import { reported } from '../../core/call';
import { toast } from '../../ui/overlay';
import { folderChip, folderLabel } from './folder-chip';
import { newChatFolders } from '../send';

const methods = {
  /** Reads the chat's folders again: on opening it, and after one is added or taken off. */
  async loadGrants(this: Composer) {
    const id = this.conversationId;
    // A chat not sent yet keeps its folders until the first message.
    const folders = id ? ((await api.conversation(id).catch(() => null))?.folders ?? []) : newChatFolders();
    if (this.conversationId !== id) return;
    this.granted = [...folders];
    this.renderChips();
  },

  grantChips(this: Composer): HTMLElement[] {
    return this.granted.map((dir) => folderChip(dir, () => void this.removeGrant(dir)));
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
