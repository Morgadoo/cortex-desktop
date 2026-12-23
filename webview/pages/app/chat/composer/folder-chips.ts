/** The folders the open chat may read (+ → Folders), shown in the message box as attached files are. */
import { Composer } from './composer';
import { api } from '../../core/api';
import { reported } from '../../core/call';
import { h } from '../../ui/h';
import { chip } from '../../ui/ui';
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
    return this.granted.map((dir) => {
      const name = dir.split(/[\\/]/).filter(Boolean).pop() ?? dir;
      const card = chip({ icon: 'folder', label: name, onRemove: () => void this.removeGrant(dir) });
      card.title = dir;
      const label = card.querySelector('.chip-label')!;
      label.replaceChildren(h('span', { class: 'no-translate' }, name), h('small', { class: 'attachment-details' }, 'Read only'));
      return card;
    });
  },

  async removeGrant(this: Composer, dir: string) {
    const id = this.conversationId;
    if (id) await reported(api.removeChatFolder(id, dir));
    else {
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
