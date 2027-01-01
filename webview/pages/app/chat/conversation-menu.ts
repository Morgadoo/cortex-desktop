/** A conversation's menu, and choosing messages to act on. */
import { openChatBeside } from './side-panels';
import { exportImage, printConversation } from './turn-actions';
import { refreshConversations } from './send';
import { moveToProject, assignProject, assignmentLabel } from './assignment';
import { api } from '../core/api';
import { h } from '../ui/h';
import { icon } from '../ui/icons';
import { confirmDialog, popover, promptText, toast, undoToast } from '../ui/overlay';
import { switchInput } from '../ui/ui';
import { navigate, state } from '../core/state';
import { call, reported, shown } from '../core/call';
import { openChatSettings } from './chat-settings';
import { composer } from './composer/current';
import { viewCache } from './views';
import { CHAT_CHANGED, onDeleted, storedFor } from './shown';
import { showAdvanced } from '../core/prefs';
import { conversationGroups, type EntryId, visible } from './simple-mode';
import { plural } from '../core/plural';
import { avatar } from '../ui/agent-avatar';
import { UNDO_MS } from '../core/undo';

/**
 * A conversation's ⋯ menu, from its title in the chat or its row in the sidebar. Simple mode
 * shows six entries, with the exports under "Share or export…" (`simple-mode.ts`).
 */
export function conversationMenu(anchor: HTMLElement, id: string, title: string, pinned: boolean) {
  // The open menu: this one, or the "Share or export" one that replaced it.
  let close = () => {};
  const item = (ic: string, label: string, action: () => void, danger = false) =>
    h(
      'button',
      {
        class: `menu-item${danger ? ' danger' : ''}`,
        on: {
          click: () => {
            close();
            action();
          },
        },
      },
      icon(ic, 16),
      label
    );
  const exportMarkdown = () => item('download', 'Export as Markdown', () => void api.exportConversation(id).then((saved) => saved && toast('Chat exported.')));
  const copyLink = () => item('link', 'Copy link', () => void navigator.clipboard.writeText(`cortex://chat/${id}`).then(() => toast('Link copied. It opens this chat in Cortex on this computer.')));
  const exportPdf = () => item('download', 'Print or save as PDF', () => void printConversation(id, title));
  const exportPng = () => item('image', 'Export as image', () => void exportImage(id));
  const row = state.conversations.find((c) => c.id === id);
  const archived = row?.archived;
  // In a project, whether its other chats may see this one (report 08 §4.3 point 6).
  const shareWithProject = () => {
    if (!row?.projectId) return [];
    const toggle = switchInput(row.shareWithProject, async (on) => {
      try {
        await reported(api.updateConversation({ id, shareWithProject: on }));
        await refreshConversations();
        toast(on ? "The project's other chats can use this chat again." : "The project's other chats no longer see this chat.");
      } catch {
        toggle.checked = !on;
      }
    });
    return [h('label', { class: 'menu-item static' }, icon('folder', 16), h('span', { class: 'grow' }, 'Share with the project'), toggle)];
  };
  const groups = conversationGroups();
  const submenu = (label: string, items: HTMLElement[]) => {
    close = popover(anchor, h('div', { class: 'menu' }, h('div', { class: 'menu-heading' }, label), items), 'below', { focus: true });
  };
  const entries: Record<EntryId<'conversation'>, () => HTMLElement[]> = {
    rename: () => [
      item('edit', 'Rename', async () => {
        const next = await promptText('Rename chat', title, '', 'Rename');
        if (next) {
          await api.updateConversation({ id, title: next });
          await refreshConversations();
        }
      }),
    ],
    pin: () => [
      item('pin', pinned ? 'Unpin' : 'Pin', async () => {
        await api.updateConversation({ id, pinned: !pinned });
        await refreshConversations();
      }),
    ],
    move: () => [
      item('folder', assignmentLabel(row?.projectId ?? null), () => {
        anchor.focus();
        moveToProject(id);
      }),
    ],
    branch: () => [
      item('branch', 'Branch into a new chat', async () => {
        const branch = await api.forkConversation(id);
        await refreshConversations();
        navigate({ kind: 'chat', id: branch });
        toast('Branched. This chat continues from the same point.');
      }),
    ],
    agent: () =>
      state.agents.length
        ? [
            item('sparkle', 'Continue with an agent…', () => {
              // Hand the conversation to an agent (LobeHub's forward): a copy it carries on.
              const close = popover(
                anchor,
                h(
                  'div',
                  { class: 'menu' },
                  h('div', { class: 'menu-heading' }, 'Continue with'),
                  state.agents.map((a) =>
                    h(
                      'button',
                      {
                        class: 'menu-item',
                        on: {
                          click: async () => {
                            close();
                            try {
                              const next = await reported(api.forkConversation(id, null, false, a.id));
                              await reported(refreshConversations());
                              navigate({ kind: 'chat', id: next });
                              toast(`${a.name} has the chat now.`);
                            } catch {
                              // Already shown.
                            }
                          },
                        },
                      },
                      avatar(a, 'small'),
                      h('span', {}, a.name)
                    )
                  )
                ),
                'below',
                { focus: true }
              );
            }),
          ]
        : [],
    select: () => [
      item('check', 'Select messages', () => {
        if (state.view.kind !== 'chat' || state.view.id !== id) navigate({ kind: 'chat', id });
        setTimeout(() => selectMessages(id), state.view.kind === 'chat' && state.view.id === id ? 0 : 400);
      }),
    ],
    markdown: () => [exportMarkdown()],
    link: () => [copyLink()],
    beside: () => (state.view.kind === 'chat' && state.view.id !== id ? [item('columns', 'Open beside this chat', () => openChatBeside(id))] : []),
    window: () => [item('expand', 'Open in new window', () => void call('chat_open_chat_window', { id }).catch(shown))],
    pdf: () => [exportPdf()],
    image: () => [exportPng()],
    json: () => [
      item(
        'code',
        'Export as JSON',
        () =>
          void call<boolean>('chat_export_conversation_json', { id })
            .then((saved) => saved && toast('Chat exported.'))
            .catch(shown)
      ),
    ],
    settings: () => [item('settings', 'Chat settings…', () => void openChatSettings(id))],
    unread: () => [
      item('dot', 'Mark as unread', async () => {
        await api.updateConversation({ id, unread: true });
        await refreshConversations();
        if (state.view.kind === 'chat' && state.view.id === id) navigate({ kind: 'home' });
      }),
    ],
    tags: () => [
      item('tag', 'Tags…', async () => {
        const current = state.conversations.find((c) => c.id === id)?.tags ?? [];
        const next = await promptText('Tags (comma separated)', current.join(', '));
        if (next === null || next === undefined) return;
        await api.updateConversation({ id, tags: next.split(',') });
        await refreshConversations();
      }),
    ],
    'share-export': () => [
      item('share', 'Share or export…', () => {
        submenu(
          'Share or export',
          groups.exports.flatMap((key) => entries[key]())
        );
      }),
    ],
    archive: () => [
      item('archive', archived ? 'Unarchive' : 'Archive', async () => {
        const archive = !state.conversations.find((c) => c.id === id)?.archived;
        await api.updateConversation({ id, archived: archive });
        if (archive && state.view.kind === 'chat' && state.view.id === id) navigate({ kind: 'home' });
        await refreshConversations();
        toast(archive ? 'Archived. Find it under Archived at the end of the list.' : 'Back in your chats.');
      }),
    ],
    delete: () => [
      h('div', { class: 'menu-sep' }),
      item(
        'trash',
        'Delete',
        async () => {
          if (await confirmDialog('Delete chat?', `“${title}” moves to Recently deleted, where it stays for 30 days (Settings → Privacy & permissions).`)) {
            await api.deleteConversation(id);
            if (state.view.kind === 'chat' && state.view.id === id) navigate({ kind: 'home' });
            await refreshConversations();
            undoToast('Chat deleted.', () => void reported(api.restoreConversation(id)).then(refreshConversations, shown), UNDO_MS);
          }
        },
        true
      ),
    ],
  };
  close = popover(
    anchor,
    h(
      'div',
      { class: 'menu' },
      visible('conversation', false).flatMap((key) => {
        const items = entries[key]();
        if (key === 'share-export' && (showAdvanced.get() || row?.projectId)) {
          items.push(
            item('more', 'More…', () => {
              const extra = showAdvanced.get() ? groups.secondary.flatMap((id) => entries[id]()) : [];
              if (row?.projectId)
                extra.unshift(
                  ...shareWithProject(),
                  item('close', 'Remove from project', () => void assignProject(id, null))
                );
              submenu('More', extra);
            })
          );
        }
        return items;
      })
    ),
    'below',
    { focus: true }
  );
}

/**
 * Select several messages (LobeHub's multi-select): tick them, then copy them, forward them to a
 * new chat or an agent as an attachment, or delete them with their replies. Esc leaves.
 */
export async function selectMessages(conversationId: string) {
  const view = viewCache.chat;
  const transcript = view?.el.querySelector<HTMLElement>('.transcript');
  if (!view || view.key !== `chat:${conversationId}` || !transcript || transcript.classList.contains('selecting')) return;
  if (!(await view.history.expandHistory())) return;
  transcript.classList.add('selecting');
  const turns = [...transcript.querySelectorAll<HTMLElement>('.turn[data-index]')].filter((t) => Number(t.dataset.index) >= 0);
  const stored = view.conversation?.turns ?? [];
  const selected = new Set<HTMLElement>();
  const count = h('span', { class: 'select-count' });
  const textOf = (turn: HTMLElement) => {
    const user = turn.classList.contains('turn-user');
    const body = user
      ? [turn.querySelector<HTMLElement>('.bubble-text')?.innerText ?? '', ...[...turn.querySelectorAll<HTMLElement>('.bubble-file summary span')].map((f) => `[Attached: ${f.innerText}]`)].filter(Boolean).join('\n')
      : [...turn.querySelectorAll<HTMLElement>('.markdown')]
          .filter((m) => !m.closest('details, .activity') && !m.parentElement?.closest('.markdown'))
          .map((m) => m.innerText)
          .join('\n\n');
    return `${user ? 'You' : 'Assistant'}:\n${body.trim()}`;
  };
  const chosen = () => turns.filter((t) => selected.has(t));
  const transcriptText = () => chosen().map(textOf).join('\n\n---\n\n');
  const buttons: HTMLButtonElement[] = [];
  const update = () => {
    count.textContent = selected.size ? `${selected.size} selected` : 'Tick the messages';
    buttons.forEach((b) => (b.disabled = !selected.size));
  };
  const toggles: [HTMLElement, (e: MouseEvent) => void][] = [];
  const checks = turns.map((turn) => {
    const box = h('input', { type: 'checkbox', class: 'turn-check', title: 'Select' });
    box.addEventListener('change', () => {
      if (box.checked) selected.add(turn);
      else selected.delete(turn);
      turn.classList.toggle('selected', box.checked);
      update();
    });
    turn.prepend(box);
    // A click anywhere on the message ticks it, except on its links and buttons.
    const toggle = (e: MouseEvent) => {
      if (e.target === box || (e.target as HTMLElement).closest('a, button, input, summary, select, textarea')) return;
      box.checked = !box.checked;
      box.dispatchEvent(new Event('change'));
    };
    turn.addEventListener('click', toggle);
    toggles.push([turn, toggle]);
    return box;
  });
  const onKey = (e: KeyboardEvent) => {
    if (e.key !== 'Escape') return;
    e.preventDefault();
    exit();
  };
  const exit = () => {
    checks.forEach((c) => c.remove());
    toggles.forEach(([t, f]) => t.removeEventListener('click', f));
    turns.forEach((t) => t.classList.remove('selected'));
    transcript.classList.remove('selecting');
    view.history.collapseHistory();
    bar.remove();
    document.removeEventListener('keydown', onKey);
  };
  const action = (ic: string, label: string, run: (b: HTMLButtonElement) => void, danger = false) => {
    const b = h('button', { class: `btn btn-sm ${danger ? 'btn-danger' : 'btn-secondary'}` }, icon(ic, 14), label);
    b.addEventListener('click', () => run(b));
    buttons.push(b);
    return b;
  };
  const forwardTo = (agentId: string | null) => {
    const text = transcriptText();
    const n = selected.size;
    exit();
    navigate({ kind: 'home', agentId: agentId ?? undefined });
    setTimeout(() => {
      composer.attachText(`Forwarded messages (${n})`, text, { chats: [conversationId] });
      composer.focus();
    }, 50);
    toast(agentId ? `Forwarded to ${state.agents.find((a) => a.id === agentId)?.name ?? 'the agent'}.` : 'Forwarded to a new chat.');
  };
  const all = h('button', { class: 'link-btn' }, 'All');
  all.addEventListener('click', () => {
    const on = selected.size < turns.length;
    checks.forEach((c) => {
      c.checked = on;
      c.dispatchEvent(new Event('change'));
    });
  });
  const bar = h(
    'div',
    { class: 'select-bar' },
    count,
    all,
    h('span', { class: 'spacer' }),
    action('copy', 'Copy', () => void navigator.clipboard.writeText(transcriptText()).then(() => toast('Copied.'))),
    action('share', 'Forward', (b) => {
      const close = popover(
        b,
        h(
          'div',
          { class: 'menu' },
          h('div', { class: 'menu-heading' }, 'Forward to'),
          h(
            'button',
            {
              class: 'menu-item',
              on: {
                click: () => {
                  close();
                  forwardTo(null);
                },
              },
            },
            icon('plus', 16),
            h('span', {}, 'A new chat')
          ),
          ...state.agents.map((a) =>
            h(
              'button',
              {
                class: 'menu-item',
                on: {
                  click: () => {
                    close();
                    forwardTo(a.id);
                  },
                },
              },
              icon('sparkle', 16),
              h('span', {}, a.name)
            )
          )
        ),
        'above'
      );
    }),
    action(
      'trash',
      'Delete',
      async () => {
        const ticked = chosen().map((t) => Number(t.dataset.index));
        if (!(await confirmDialog(plural(ticked.length, { one: 'Delete this message?', other: 'Delete {0} messages?' }), 'Each message goes with the question or answer it belongs to, and any other versions of them.', 'Delete'))) return;
        try {
          const n = await onDeleted(call<number>('chat_delete_exchanges', { id: conversationId, shown: storedFor(stored, ticked) }), conversationId);
          exit();
          await reported(viewCache.chat?.refresh(false));
          toast(plural(n, { one: 'Deleted {0} exchange.', other: 'Deleted {0} exchanges.' }));
        } catch (e) {
          // Already shown.
          if (e === CHAT_CHANGED) exit();
        }
      },
      true
    ),
    h('button', { class: 'btn btn-sm btn-ghost', on: { click: () => exit() } }, 'Done')
  );
  document.addEventListener('keydown', onKey);
  view.el.append(bar);
  update();
}
