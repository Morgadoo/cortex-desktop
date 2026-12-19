/** The composer's pickers: the model menu (profiles first), a folder to grant, and the project a chat belongs to. */
import { api } from '../../core/api';
import { clear } from '../../ui/h';
import { modal, popover, toast } from '../../ui/overlay';
import { openSettings } from '../../settings/index';
import { newChatFolders, openCompareDialog, refreshConversations } from '../send';
import { invoke, reported } from '../../core/call';
import { h } from '../../ui/h';
import { icon } from '../../ui/icons';
import { projectIcon } from '../../ui/project-icon';
import { state } from '../../core/state';
import { pickModel } from '../../core/models';
import { composer } from './current';
import { showAdvanced } from '../../core/prefs';
import { modelGroups, readableName } from '../../core/model-list';
import { choiceFor, PROFILE_LABEL, PROFILE_PROMISE, PROFILES, profileOf, profileReference } from '../../core/profiles';
import { switchInput } from '../../ui/ui';
import { offerLabel, privateOffers } from '../../core/this-computer';
import { downloadProfileModel } from '../../settings/this-computer';
import { PRIVATE_CHANGED } from './private-badge';

/** Automático's model reference (`router.rs`). */
const AUTO = 'auto/router';

/**
 * "Add a folder…": the chat open in the composer may read the folder, and no other chat. A chat
 * not sent yet takes it with its first message. Folders for every chat are set in Settings →
 * Permissions.
 */
export async function grantFolder() {
  const dir = await reported(api.pickDirectory());
  if (!dir) return;
  const id = composer.conversationId;
  if (id) await reported(api.addChatFolder(id, dir));
  else if (!newChatFolders.includes(dir)) newChatFolders.push(dir);
  toast(`This chat can now read ${dir}.`);
}

export async function moveToProject(conversationId: string | null) {
  const anchorProjects = state.projects;
  if (!conversationId) {
    toast('Send a message first, then move the chat.');
    return;
  }
  const choices = h('div', { class: 'menu' });
  let resolveDone: () => void = () => {};
  const done = new Promise<void>((r) => (resolveDone = r));
  void modal((close) => {
    const pick = (projectId: string | null) => async () => {
      await api.updateConversation({ id: conversationId, projectId });
      await refreshConversations();
      close();
      resolveDone();
    };
    anchorProjects.forEach((p) => choices.append(h('button', { class: 'menu-item', on: { click: pick(p.id) } }, projectIcon(p.icon, 17), p.name)));
    choices.append(h('button', { class: 'menu-item', on: { click: pick(null) } }, icon('close', 17), 'No project'));
    return h('div', { class: 'dialog-small' }, h('h2', {}, 'Move to project'), choices);
  });
  await done;
}

/**
 * The model menu: the three profiles (Rápido, Equilibrado, Inteligente) with the model each uses
 * now and the Privado switch; with advanced options on, "See all models" opens the full list
 * (folded and named by `core/model-list.ts`), where a model is pinned. Picking either keeps it as
 * the open chat's model, or in a new chat as the default model (`core/models.ts → pickModel`).
 */
export async function openModelPicker(anchor: HTMLElement, onPick: () => void) {
  let view = await api.modelProfiles().catch(() => null);
  const body = h('div', { class: 'model-body' });
  const pick = (reference: string) => {
    // The open chat's own model; in a new chat, the default new chats start with.
    pickModel(reference, composer.conversationId);
    // A profile carries its own thinking level; a leftover one from a pinned model would ride along.
    if (profileOf(reference) || reference === AUTO) state.speed = 'fast';
    close();
    onPick();
  };
  // The menu opens above the composer: keep its bottom edge where it was when its height changes.
  const reposition = () => {
    const pop = body.closest<HTMLElement>('.popover');
    if (pop) pop.style.top = `${Math.max(8, anchor.getBoundingClientRect().top - pop.offsetHeight - 6)}px`;
  };

  const renderProfiles = () => {
    const current = profileOf(state.model);
    const privateOn = view?.settings.private ?? false;
    const rows = PROFILES.map((p) => {
      const uses = view ? choiceFor(view, p) : undefined;
      const missing = Boolean(view) && !uses?.reference;
      return h(
        'button',
        { class: `menu-item rich mode-item profile-item${current === p ? ' selected' : ''}`, disabled: missing, on: { click: () => pick(profileReference(p)) } },
        h(
          'span',
          { class: 'mode-text' },
          h(
            'span',
            { class: 'profile-head' },
            h('strong', {}, PROFILE_LABEL[p]),
            p === 'balanced' ? h('span', { class: 'tag' }, 'Recommended') : null,
            missing ? h('small', { class: 'profile-uses' }, 'Not available') : uses?.name ? h('small', { class: 'profile-uses', title: uses.reference ?? '' }, uses.name) : null
          ),
          h('small', {}, PROFILE_PROMISE[p])
        ),
        h('span', { class: 'mode-check' }, current === p ? icon('check', 16) : null)
      );
    });
    // Automático: the Decisor picks one of the three profiles for each message (R5.8).
    const autoOn = state.model === AUTO;
    const autoRow = h(
      'button',
      { class: `menu-item rich mode-item profile-item${autoOn ? ' selected' : ''}`, on: { click: () => pick(AUTO) } },
      h('span', { class: 'mode-text' }, h('span', { class: 'profile-head' }, h('strong', {}, 'Automatic')), h('small', {}, 'Picks Fast, Balanced or Smart for each message, and says why.')),
      h('span', { class: 'mode-check' }, autoOn ? icon('check', 16) : null)
    );
    const privateSwitch = switchInput(
      privateOn,
      (on) => {
        if (!view) return;
        // The first time Privado is on, the short startup test runs once in the background
        // (R5.3), so Settings → Model can say what this computer runs. Never at app start.
        if (on) void invoke('chat_device_test', { onlyIfNeverRun: true }).catch(() => undefined);
        void reported(api.setModelProfiles({ ...view.settings, private: on }))
          .then(() => window.dispatchEvent(new Event(PRIVATE_CHANGED)))
          .then(() => api.modelProfiles())
          .then((fresh) => {
            view = fresh;
            renderProfiles();
            onPick();
          });
      },
      'Private (on this computer)'
    );
    const privateRow = h(
      'label',
      { class: 'menu-item rich profile-private' },
      icon('shield', 17),
      h(
        'span',
        { class: 'mode-text' },
        h('strong', {}, 'Private (on this computer)'),
        h('small', {}, privateOn && view && !choiceFor(view, 'balanced')?.reference ? 'No model on this computer yet: download the one offered below.' : 'Nothing leaves this computer.')
      ),
      privateSwitch
    );
    // With Privado on, the models the hardware table gives this computer and that are not here
    // yet (R5.4): one click downloads each, asking first above 5 GB.
    const offers = privateOn && view ? privateOffers(view.here) : [];
    const offerRows = offers.map((m) =>
      h(
        'button',
        {
          class: 'menu-item profile-offer',
          dataset: { offer: m.profile },
          on: {
            click: async (e: Event) => {
              const row = e.currentTarget as HTMLButtonElement;
              row.disabled = true;
              row.querySelector('span')!.textContent = 'Downloading…';
              await reported(downloadProfileModel(m.profile, m.name ?? '', m.sizeMb)).catch(() => false);
              view = await api.modelProfiles().catch(() => view);
              renderProfiles();
              onPick();
            },
          },
        },
        icon('download', 16),
        h('span', {}, offerLabel(m))
      )
    );
    clear(
      body,
      autoRow,
      ...rows,
      h('div', { class: 'menu-sep' }),
      privateRow,
      ...offerRows,
      showAdvanced.get() ? h('div', { class: 'menu-sep' }) : null,
      showAdvanced.get() ? h('button', { class: 'menu-item', on: { click: renderAll } }, icon('list', 16), h('span', {}, 'See all models'), icon('chevronRight', 14)) : null
    );
    reposition();
  };

  const renderAll = () => {
    const search = h('input', { class: 'input small', placeholder: 'Search models' });
    const list = h('div', { class: 'model-list' });
    // Expanders the user opened or closed, kept while the search changes.
    const toggled = new Map<string, boolean>();
    const item = (m: (typeof state.models)[number], label: string, cls: string, title?: string) =>
      h(
        'button',
        { class: `menu-item ${cls}${m.reference === state.model ? ' selected' : ''}`, title, on: { click: () => pick(m.reference) } },
        h('span', { class: 'model-name' }, label),
        m.reasoning ? h('span', { class: 'tag' }, 'reasoning') : null,
        m.reference === state.model ? icon('check', 15) : null
      );
    const render = () => {
      const groups = modelGroups(state.models, state.model, search.value);
      // Opening a row redraws the list; keep it where it was scrolled.
      const top = list.scrollTop;
      clear(list);
      for (const group of groups) {
        list.append(h('div', { class: 'menu-heading' }, group.label));
        for (const row of group.rows) {
          list.append(item(row.primary, row.title, 'model-item', row.primary.id));
          if (!row.versions.length) continue;
          const key = row.primary.reference;
          const open = toggled.get(key) ?? row.open;
          list.append(
            h(
              'button',
              {
                class: 'menu-item model-versions-toggle',
                'aria-expanded': String(open),
                on: {
                  click: () => {
                    toggled.set(key, !open);
                    render();
                  },
                },
              },
              icon(open ? 'chevron' : 'chevronRight', 13),
              h('span', {}, `Other versions (${row.versions.length})`)
            )
          );
          if (open) for (const v of row.versions) list.append(item(v, v.id, 'model-item model-version', readableName(v)));
        }
      }
      if (!groups.length) list.append(h('div', { class: 'empty-small' }, 'No model matches.'));
      list.scrollTop = top;
      reposition();
    };
    search.addEventListener('input', render);
    render();
    clear(body, h('button', { class: 'menu-item', on: { click: renderProfiles } }, icon('back', 16), 'Profiles'), search, list);
    reposition();
    setTimeout(() => search.focus());
  };

  const close = popover(
    anchor,
    h(
      'div',
      { class: 'menu model-menu' },
      body,
      h('div', { class: 'menu-sep' }),
      // Comparing models is for the curious: advanced mode only.
      showAdvanced.get() && state.view.kind === 'home' && state.models.length > 1
        ? h(
            'button',
            {
              class: 'menu-item',
              on: {
                click: () => {
                  close();
                  openCompareDialog(() => {
                    onPick();
                    composer.renderChips();
                  });
                },
              },
            },
            icon('apps', 16),
            'Compare models…'
          )
        : null,
      h(
        'button',
        {
          class: 'menu-item',
          on: {
            click: () => {
              close();
              void openSettings('model', 'providers-and-api-keys');
            },
          },
        },
        icon('settings', 16),
        'Manage providers'
      )
    ),
    'above'
  );
  // A pinned model opens on the full list, where it is; a profile on the profiles.
  if (showAdvanced.get() && state.model && !profileOf(state.model) && state.model !== AUTO) renderAll();
  else renderProfiles();
}
