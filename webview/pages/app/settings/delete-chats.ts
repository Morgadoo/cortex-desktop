/**
 * "Delete all chats…" and "Recently deleted" (Settings → Privacy & permissions). Every chat goes
 * the way one goes from its own menu: to the bin, for 30 days, with Undo.
 */
import { saveDraft } from '../chat/drafts';
import { clearHistory, refreshHistory } from '../chat/history';
import { setQueue } from '../chat/queue';
import { reviewStore } from '../chat/review-diff';
import { refreshConversations } from '../chat/send';
import { api } from '../core/api';
import { invoke, reported } from '../core/call';
import { eachChat } from '../core/each-chat';
import { plural } from '../core/plural';
import { navigate, state } from '../core/state';
import { UNDO_MS } from '../core/undo';
import { clear, h } from '../ui/h';
import { confirmDialog, toast, undoToast } from '../ui/overlay';
import { button, card } from '../ui/ui';

/** Told when chats came or went from here, so the two cards agree. */
const CHANGED = 'settings:chats-changed';

async function refresh() {
  await refreshConversations().catch(() => undefined);
  window.dispatchEvent(new Event(CHANGED));
}

/** Runs `draw` when chats come or go, for as long as `el` is on the page. */
function whileShown(el: HTMLElement, draw: () => void) {
  const changed = () => {
    if (el.isConnected) draw();
    else window.removeEventListener(CHANGED, changed);
  };
  window.addEventListener(CHANGED, changed);
}

/** Puts chats back from the bin and says how many. */
async function restore(ids: readonly string[]) {
  const { done, failed } = await eachChat(ids, (id) => invoke('chat_restore_conversation', { id }));
  await refresh();
  if (failed.length) toast(plural(failed.length, { one: '{0} chat could not be restored. It is still in Recently deleted.', other: '{0} chats could not be restored. They are still in Recently deleted.' }), 'error');
  else toast(plural(done.length, { one: '{0} chat restored.', other: '{0} chats restored.' }));
}

/** What was written for chats that are gone for good and not sent goes too. */
function forget(ids: string[]) {
  void refreshHistory();
  for (const id of ids) {
    saveDraft(id, '');
    setQueue(id, []);
    reviewStore.clear(id);
  }
}

export function deleteAllButton(): HTMLButtonElement {
  const el = button({
    variant: 'danger',
    icon: 'trash',
    label: 'Delete all chats…',
    onClick: () => void run().finally(update),
  });
  const update = () => {
    el.disabled = !state.conversations.length;
  };
  const run = async () => {
    const ids = state.conversations.map((c) => c.id);
    const sure = await confirmDialog(
      plural(ids.length, { one: 'Delete {0} chat?', other: 'Delete all {0} chats?' }),
      [
        'Archived chats and those of your projects and agents are included. A reply being written stops.',
        'They stay in Recently deleted for 30 days, where you can put them back. Projects, agents, libraries and the folders of code tasks are not touched.',
        'The messages you typed are no longer offered in the message box, also if you put the chats back.',
      ],
      'Delete chats'
    );
    if (!sure) return;
    el.disabled = true;
    const { done, failed } = await eachChat(ids, (id) => invoke('chat_delete_conversation', { id }));
    if (state.view.kind === 'chat' && done.includes(state.view.id)) navigate({ kind: 'home' });
    if (done.length) await clearHistory().catch(() => undefined);
    await refresh();
    if (failed.length) toast(plural(failed.length, { one: '{0} chat could not be deleted. The others are in Recently deleted.', other: '{0} chats could not be deleted. The others are in Recently deleted.' }), 'error');
    else undoToast(plural(done.length, { one: '{0} chat deleted.', other: '{0} chats deleted.' }), () => void restore(done), UNDO_MS);
  };
  update();
  whileShown(el, update);
  return el;
}

/**
 * Recently deleted (basic, UX audit U1-05): the delete dialog sends people here, so it shows in
 * simple mode. Restore one or all, delete one for good, or empty the bin after asking.
 */
export function recentlyDeletedCard(): HTMLElement {
  const box = card();
  const render = async () => {
    const [health, trash] = await Promise.all([api.storageHealth(), api.trash()]);
    clear(
      box,
      h('h3', {}, 'Recently deleted'),
      trash.length
        ? h(
            'div',
            { class: 'data-list' },
            trash.map((t) =>
              h(
                'div',
                { class: 'data-row' },
                h('span', { class: 'grow no-translate', dir: 'auto' }, t.title),
                h('span', { class: 'muted' }, plural(t.daysLeft, { one: '{0} day left', other: '{0} days left' })),
                button({
                  variant: 'secondary',
                  size: 'sm',
                  label: 'Restore',
                  onClick: async () => {
                    try {
                      await reported(api.restoreConversation(t.id));
                      toast('Chat restored.');
                      await refresh();
                    } catch {
                      // Already shown.
                    }
                  },
                }),
                button({
                  variant: 'subtle',
                  size: 'sm',
                  label: 'Delete now',
                  onClick: async () => {
                    await api.deleteForever(t.id);
                    forget([t.id]);
                    void render();
                  },
                })
              )
            ),
            h(
              'div',
              { class: 'card-actions' },
              trash.length > 1 ? button({ size: 'sm', label: 'Restore all', onClick: () => void restore(trash.map((t) => t.id)) }) : null,
              button({
                variant: 'danger',
                size: 'sm',
                label: 'Empty the bin',
                onClick: async () => {
                  if (!(await confirmDialog('Empty the bin?', 'The chats here are deleted for good.', 'Empty the bin'))) return;
                  await api.deleteForever(null);
                  forget(trash.map((t) => t.id));
                  void render();
                },
              })
            )
          )
        : h('p', { class: 'muted' }, `Nothing. Deleted chats wait here for ${health.keepDays} days.`)
    );
  };
  void render();
  whileShown(box, () => void render());
  return box;
}
