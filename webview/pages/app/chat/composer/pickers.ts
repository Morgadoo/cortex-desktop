/** The composer's pickers: the model menu (profiles first) and a folder to grant. */
import { api } from '../../core/api';
import { clear } from '../../ui/h';
import { placePopover, popover, toast } from '../../ui/overlay';
import { openSettings } from '../../settings/index';
import { newChatFolders, openCompareDialog } from '../send';
import { reported } from '../../core/call';
import { h } from '../../ui/h';
import { icon } from '../../ui/icons';
import { state } from '../../core/state';
import { pickModel } from '../../core/models';
import type { ModelView, ProviderView } from '../../core/generated/ipc';
import { reloadModels } from '../../core/models';
import { activityLine } from '../../ui/activity';
import type { Recovery } from '../recovery-models';
import { composer } from './current';
import { folderLabel } from './folder-chip';
import { privateView, readProfiles } from './private-badge';
import { showAdvanced } from '../../core/prefs';
import { modelGroups, readableName } from '../../core/model-list';
import { AUTO_LABEL, choiceFor, oneModel, PROFILE_LABEL, PROFILE_PROMISE, PROFILES, profileOf, profileReference } from '../../core/profiles';
import { offerLabel, privateOffers } from '../../core/this-computer';
import { downloadProfileModel } from '../../settings/this-computer';

/** Automático's model reference (`router.rs`). */
const AUTO = 'auto/router';

/**
 * "Add a folder…": the chat open in the composer may read the folder, and no other chat. A chat
 * not sent yet takes it with its first message. Folders for every chat are set in Settings →
 * Permissions.
 */
export async function grantFolder() {
  const id = composer.conversationId;
  const folders = newChatFolders();
  const dir = (await reported(api.pickDirectory()))?.path;
  if (!dir) return;
  if (id) await reported(api.addChatFolder(id, dir));
  else if (!folders.includes(dir)) folders.push(dir);
  await composer.loadGrants();
  const label = folderLabel(dir, composer.granted);
  toast(composer.running() ? `This chat can read ${label} from your next message.` : `This chat can now read ${label}.`);
  // The menu entry that had the focus is gone when the picker closes: the message comes next.
  composer.focus();
}

/** After a failed reply: which models to offer, as known when it is drawn, and what a choice does. */
export interface RecoveryMenu {
  models: () => Recovery;
  choose: (reference: string) => void;
}

/**
 * The model menu: the three profiles (Rápido, Equilibrado, Inteligente) with the model each uses
 * now and the Privado switch; with advanced options on, "See all models" opens the full list
 * (folded and named by `core/model-list.ts`), where a model is pinned. Picking either keeps it as
 * the open chat's model, or in a new chat as the default model (`core/models.ts → pickModel`).
 *
 * With `recovery`, after a failed reply, it lists models by name instead (profiles are what
 * failed) and only hands the choice to `recovery.choose`: the default model stays.
 *
 * It opens at once with what the window already knows. Who answers on this computer is asked
 * once meanwhile, and drawn when that changes something: a server here may take seconds.
 */
export function openModelPicker(anchor: HTMLElement, onPick: () => void, recovery?: RecoveryMenu) {
  let view = privateView();
  let asking = true;
  let providers: ProviderView[] = [];
  // What the person set up goes first in the full list: the models added to each service, those
  // on this computer and those the profiles use.
  const yours = () =>
    new Set([
      ...providers.flatMap((p) => p.settings.customModels.map((id) => `${p.vendor}/${id}`)),
      ...(view?.localModels ?? []).map((m) => m.reference),
      ...(view ? [...view.cloud, ...view.local] : []).flatMap((c) => (c.reference ? [c.reference] : [])),
    ]);
  const body = h('div', { class: 'model-body' });
  /** Draws what the menu shows now again, with the focus on the same entry. */
  let draw = () => {};
  const redraw = () => {
    if (!body.isConnected) return;
    const entries = () => [...body.querySelectorAll<HTMLElement>('button, input')];
    const at = entries().indexOf(document.activeElement as HTMLElement);
    draw();
    if (at >= 0) entries()[at]?.focus();
  };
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
    if (pop) placePopover(pop, anchor, 'above');
  };

  const renderProfiles = () => {
    draw = renderProfiles;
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
            missing
              ? h('small', { class: 'profile-uses' }, 'Not available')
              : !view && asking
                ? h('small', { class: 'profile-uses shimmer' }, 'Checking…')
                : uses?.name
                  ? h('small', { class: 'profile-uses', title: uses.reference ?? '' }, uses.name)
                  : null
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
      h('span', { class: 'mode-text' }, h('span', { class: 'profile-head' }, h('strong', {}, AUTO_LABEL)), h('small', {}, 'Picks Fast, Balanced or Smart for each message, and says why.')),
      h('span', { class: 'mode-check' }, autoOn ? icon('check', 16) : null)
    );
    // One model behind all three: shown once, with nothing to adapt between.
    const single = view ? oneModel(view) : null;
    const chosen = autoOn || current !== null;
    const singleRow = single
      ? h(
          'button',
          { class: `menu-item rich mode-item profile-item one-model${chosen ? ' selected' : ''}`, on: { click: () => pick(profileReference('balanced')) } },
          h(
            'span',
            { class: 'mode-text' },
            h('span', { class: 'profile-head' }, h('strong', { class: 'no-translate' }, single.name)),
            h('small', {}, 'Answers every message. Settings → Model can set different ones for quick and hard work.')
          ),
          h('span', { class: 'mode-check' }, chosen ? icon('check', 16) : null)
        )
      : null;
    const privateRow = h(
      'button',
      {
        class: 'menu-item rich profile-private',
        on: {
          click: () => {
            close();
            void openSettings('privacy');
          },
        },
      },
      icon('shield', 17),
      h(
        'span',
        { class: 'mode-text' },
        h('strong', {}, 'Private (on this computer)'),
        h('small', {}, privateOn && view && !choiceFor(view, 'balanced')?.reference ? 'No model on this computer yet: download the one offered below.' : privateOn ? 'Private is on' : 'Off: models on the internet can answer too')
      ),
      icon('chevronRight', 16)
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
              view = (await readProfiles()) ?? view;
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
      ...(singleRow ? [singleRow] : [autoRow, ...rows]),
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
    const item = (m: (typeof state.models)[number], label: string, cls: string, title?: string, id?: string) =>
      h(
        'button',
        { class: `menu-item ${cls}${m.reference === state.model ? ' selected' : ''}`, title, on: { click: () => pick(m.reference) } },
        h('span', { class: 'model-name' }, label, id ? h('small', { class: 'muted' }, id) : null),
        m.reasoning ? h('span', { class: 'tag' }, 'reasoning') : null,
        m.reference === state.model ? icon('check', 15) : null
      );
    const render = () => {
      const groups = modelGroups(state.models, state.model, search.value, yours());
      // Opening a row redraws the list; keep it where it was scrolled.
      const top = list.scrollTop;
      clear(list);
      for (const group of groups) {
        list.append(h('div', { class: 'menu-heading' }, group.label));
        for (const row of group.rows) {
          list.append(item(row.primary, row.title, 'model-item', row.primary.id, row.id));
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
              h('span', {}, `Other versions (${row.versions.length})`)
            )
          );
          if (open) for (const v of row.versions) list.append(item(v, v.id, 'model-item model-version', readableName(v)));
        }
      }
      if (!groups.length) list.append(h('div', { class: 'empty-small' }, 'No matching models.'));
      list.scrollTop = top;
      reposition();
    };
    search.addEventListener('input', render);
    draw = render;
    render();
    clear(body, h('button', { class: 'menu-item', on: { click: renderProfiles } }, icon('back', 16), 'Profiles'), search, list);
    reposition();
    setTimeout(() => search.focus());
  };

  const renderRecovery = ({ models, choose }: RecoveryMenu) => {
    let opened: boolean | null = null;
    // Name and where it answers from: all a person needs to tell them apart.
    const row = (m: ModelView, down: boolean) =>
      h(
        'button',
        {
          class: 'menu-item rich mode-item',
          title: m.id,
          disabled: down,
          on: {
            click: () => {
              close();
              choose(m.reference);
            },
          },
        },
        h(
          'span',
          { class: 'mode-text' },
          h('span', { class: 'profile-head' }, h('strong', {}, readableName(m)), down ? h('span', { class: 'tag' }, 'Just failed') : null),
          h('small', {}, m.reference.startsWith('local/') || view?.localModels.some((l) => l.reference === m.reference) ? 'On this computer' : m.providerLabel)
        )
      );
    const render = () => {
      const { failed, yours, more } = models();
      const none = !yours.length && !more.length;
      const showMore = opened ?? !yours.length;
      clear(
        body,
        h('div', { class: 'menu-heading' }, 'Answer with another model'),
        h(
          'div',
          { class: 'model-list' },
          ...failed.map((m) => row(m, true)),
          ...yours.map((m) => row(m, false)),
          more.length && yours.length
            ? h(
                'button',
                {
                  class: 'menu-item model-versions-toggle',
                  'aria-expanded': String(showMore),
                  on: {
                    click: () => {
                      opened = !showMore;
                      render();
                    },
                  },
                },
                h('span', {}, 'More models')
              )
            : null,
          ...(showMore ? more.map((m) => row(m, false)) : []),
          none ? h('div', { class: 'empty-small' }, asking ? activityLine('loading', [h('span', {}, 'Looking for your models…')]) : 'There is no other model set up yet.') : null
        )
      );
      reposition();
    };
    draw = render;
    render();
  };

  const close = popover(
    anchor,
    h(
      'div',
      { class: 'menu model-menu' },
      body,
      h('div', { class: 'menu-sep' }),
      // Comparing models is for the curious: advanced mode only.
      !recovery && showAdvanced.get() && state.view.kind === 'home' && !composer.attachments.some((a) => a.pending || a.document) && state.models.length > 1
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
        'Set up another model'
      )
    ),
    'above'
  );
  // A pinned model opens on the full list, where it is; a profile on the profiles.
  if (recovery) renderRecovery(recovery);
  else if (showAdvanced.get() && state.model && !profileOf(state.model) && state.model !== AUTO) renderAll();
  else renderProfiles();

  if (showAdvanced.get() && !recovery)
    void api.providers().then(
      (set) => {
        providers = set;
        // Only the full list puts them first.
        if (body.querySelector('.model-list')) redraw();
      },
      () => undefined
    );
  const before = JSON.stringify(view);
  // The list itself comes as Cortex starts; a menu opened before that waits for it here.
  void Promise.all([readProfiles(), state.models.length ? null : reloadModels().catch(() => undefined)]).then(([read, late]) => {
    asking = false;
    if (read) view = read;
    // Nothing moves under the pointer when the answer is what was already shown.
    if (late !== null || !read || JSON.stringify(read) !== before) redraw();
  });
}
