/** Settings cards from the old General section: notifications, chat behaviour, shortcuts, updates, messengers and the advanced switch. */
import { api } from '../core/api';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { toast } from '../ui/overlay';
import { autocompleteOn, finishNotificationsOn, setAutocomplete, finishSoundOn, followUpsOn, setFinishNotifications, setFinishSound, setFollowUps, changed, setTemporaryByDefault, temporaryByDefault, chatApproval } from '../core/state';
import { showAdvanced, showDisclaimer, suggestActions } from '../core/prefs';
import { button, card, switchInput } from '../ui/ui';
import { SHORTCUTS, bindingFor, comboOf, display, setBinding } from '../core/shortcuts';
import { setVimEnabled, vimEnabled } from '../ui/vim';
import { escStopsReply } from '../chat/esc-order';
import { call, invoke, reported, shown } from '../core/call';
import { apiServerCard } from './integrations';
import { row } from './row';
import type { CardContext, Cards, Drawn } from './card';

/** The app settings several rows edit, loaded once per drawing, and how a row saves them. */
async function appSettings(ctx: CardContext) {
  const settings = await ctx.once('app-settings', () => api.appSettings());
  const persist = () =>
    void reported(api.saveAppSettings(settings))
      .then(() => toast('Saved.'))
      .catch(shown);
  return { settings, persist };
}

/** The quick-ask bar's shortcut; an empty field turns quick ask off. */
async function quickAskRows(ctx: CardContext): Promise<Drawn> {
  const { settings, persist } = await appSettings(ctx);
  const shortcut = h('input', { class: 'input', value: settings.search_shortcut, 'aria-label': 'Quick ask shortcut' });
  shortcut.addEventListener('change', () => {
    settings.search_shortcut = shortcut.value.trim();
    persist();
  });
  return [row('Quick ask shortcut', 'Opens a search bar from anywhere. Leave it empty to turn quick ask off.', shortcut)];
}

async function launchAtStartupRow(ctx: CardContext): Promise<Drawn> {
  const { settings, persist } = await appSettings(ctx);
  return row(
    'Launch at startup',
    'Open the app when you sign in to your computer.',
    switchInput(settings.launch_at_startup, (v) => {
      settings.launch_at_startup = v;
      persist();
    })
  );
}

/**
 * Widgets in answers (change `answer-widgets-core`): on, a chart, a timer or key figures appear
 * when they help more than text. Off, the assistant answers in text and each message costs a
 * little less.
 */
async function answerWidgetsRow(ctx: CardContext): Promise<Drawn> {
  const { settings, persist } = await appSettings(ctx);
  return row(
    'Widgets in answers',
    'Charts, timers, clocks and key figures appear in an answer when they help more than text. Off: answers are text only, and each message costs a little less.',
    switchInput(!settings.answer_widgets_off, (v) => {
      settings.answer_widgets_off = !v;
      persist();
    })
  );
}

function notifyRows(): Drawn {
  return [
    row(
      'Notify when a reply is ready',
      'A desktop notification when an answer finishes (or fails) while Cortex is in the background. Routines always notify.',
      switchInput(finishNotificationsOn(), (v) => setFinishNotifications(v))
    ),
    row(
      'Play a sound with the notification',
      'A short chime with the notification.',
      switchInput(finishSoundOn(), (v) => setFinishSound(v))
    ),
  ];
}

/** Follow-up questions after each answer. */
function followRows(): Drawn {
  return [
    row(
      'Suggest follow-ups',
      'After each answer, offer three next questions. Each takes one short extra request to the model.',
      switchInput(followUpsOn(), (v) => setFollowUps(v))
    ),
  ];
}

function openLinksRow(): HTMLElement {
  // Cortex's own browser for links (Vibe's integrated browser); the choice lives in the app.
  const sw = switchInput(false, (v) => void call('set_browser_prefs', { prefs: { inApp: v } }).catch(shown));
  void invoke<{ inApp: boolean }>('browser_prefs')
    .then((p) => {
      const box = sw.querySelector('input') ?? (sw as HTMLInputElement);
      (box as HTMLInputElement).checked = p.inApp;
    })
    .catch(() => undefined);
  return row(
    'Open links in Cortex’s browser',
    'Links from answers open in a Cortex window beside the chat; its Page menu goes back, reloads, copies the link or opens it in your usual browser. Off: links ask, then open in your usual browser.',
    sw
  );
}

function vimRow(): HTMLElement {
  return row(
    'Vim keys in the message box',
    'Esc switches to Normal mode (h j k l, w b e, dd, cw, yy p, u…); i, a or o go back to typing. Enter sends in both modes.',
    switchInput(vimEnabled(), (v) => {
      setVimEnabled(v);
      toast(v ? 'Vim keys on: Esc for Normal mode.' : 'Vim keys off.');
    })
  );
}

/** Esc stops the reply streaming in the open chat (`chat/stop-on-esc.ts`); the button stays. */
function escStopsRow(): HTMLElement {
  return row(
    'Esc stops a reply',
    'Esc stops the reply being written, the same as the stop button, once no menu, dialog or field takes it. Off: only the button stops it.',
    switchInput(escStopsReply.get(), (v) => void escStopsReply.set(v))
  );
}

/** Keeps a switch in step when the other one that suggests while typing turns it off. */
function inStep(input: HTMLInputElement, on: () => boolean): HTMLInputElement {
  const sync = () => {
    if (input.isConnected) input.checked = on();
    else window.removeEventListener('action-suggestions-changed', sync);
  };
  window.addEventListener('action-suggestions-changed', sync);
  return input;
}

function suggestActionsRow(): HTMLElement {
  return row(
    'Suggest actions while typing',
    'Action suggestions stay on this device. Turning them on turns off model autocomplete.',
    inStep(
      switchInput(suggestActions.get(), (on) => {
        setAutocomplete(false);
        suggestActions.set(on);
        window.dispatchEvent(new Event('action-suggestions-changed'));
      }),
      () => suggestActions.get()
    )
  );
}

function autocompleteRow(): HTMLElement {
  const on = () => autocompleteOn() && !suggestActions.get();
  return row(
    'Autocomplete as you type',
    'When you pause while typing, suggest how the sentence goes on; Tab takes it, Esc dismisses it. This sends drafts to the model and turns off local action suggestions.',
    inStep(
      switchInput(on(), (v) => {
        setAutocomplete(v);
        if (!v) return;
        suggestActions.set(false);
        window.dispatchEvent(new Event('action-suggestions-changed'));
      }),
      on
    )
  );
}

/** A reminder under the message box. */
function mistakesNoteRow(): HTMLElement {
  return row(
    'Show the “AI can make mistakes” note',
    'A reminder under the message box to check answers. Applies to chats you open next.',
    switchInput(showDisclaimer.get(), (v) => showDisclaimer.set(v))
  );
}

/**
 * Chats act on their own by default. Code keeps its own mode pill.
 */
function chatApprovalRow(): HTMLElement {
  const select = h(
    'select',
    { class: 'input select-sm', 'aria-label': 'Changes in chats' },
    h('option', { value: 'ask', selected: chatApproval.get() === 'ask' }, 'Ask before acting'),
    h('option', { value: 'auto', selected: chatApproval.get() === 'auto' }, 'Act on its own')
  );
  select.addEventListener('change', () => chatApproval.set(select.value === 'auto' ? 'auto' : 'ask'));
  return row(
    'Changes in chats',
    'Before the assistant changes something through a connection (sends, writes, deletes), it asks you. Act on its own: it asks only for what is hard to undo, such as sending or paying. Reading never asks. Code has its own modes.',
    select
  );
}

function temporaryRow(): HTMLElement {
  return row(
    'New chats are temporary',
    'Chats are not saved to your history unless you turn this off for one (the ghost button on the new-chat page). Takes effect from the next new chat.',
    switchInput(temporaryByDefault(), (v) => setTemporaryByDefault(v))
  );
}

/**
 * "Show advanced options", drawn by the dialog at the foot of its navigation (it belongs to no
 * section). Open chats draw their header again, which shows the token counter only with it on.
 */
function showAdvancedRow(ctx: CardContext): HTMLElement {
  return row(
    'Show advanced options',
    '',
    switchInput(showAdvanced.get(), (v) => {
      showAdvanced.set(v);
      changed();
      ctx.redraw();
    })
  );
}

/** The cards of this module and of `integrations.ts`, by the schema's setting id (see `cards.ts`). */
export const generalCards = {
  'notify-when-a-reply-is-ready': notifyRows,
  'launch-at-startup': launchAtStartupRow,
  'suggest-follow-ups': followRows,
  'answer-widgets': answerWidgetsRow,
  'suggest-actions': suggestActionsRow,
  'mistakes-note': mistakesNoteRow,
  'autocomplete-as-you-type': autocompleteRow,
  'defaults-for-every-chat': chatDefaultsCard,
  'new-chats-are-temporary': temporaryRow,
  'chat-approval': chatApprovalRow,
  'open-links-in-app': openLinksRow,
  'quick-ask-shortcut': quickAskRows,
  'keyboard-shortcuts': shortcutsCard,
  'vim-keys': vimRow,
  'esc-stops-reply': escStopsRow,
  'updates-and-diagnostics': diagnosticsCard,
  'update-channel': { within: 'updates-and-diagnostics' },
  'check-for-updates-at-start': { within: 'updates-and-diagnostics' },
  reset: resetCard,
  'local-api': apiServerCard,
  'show-advanced-options': showAdvancedRow,
} satisfies Cards;

/**
 * Starting over with tools and connectors (reset.rs): Cortex asks in a dialog of its own, then
 * restarts and clears them before anything reads them. Chats and other settings stay.
 */
function resetCard(): HTMLElement {
  return card(
    h('h3', {}, 'Reset'),
    row(
      'Reset tool and connection configuration',
      'Removes your MCP servers and your email connection, with their saved passwords and keys, resets the settings and permissions of tools, and forgets the folders and shell access you allowed. Your chats, artifacts, models, AI services, messengers and other settings stay.',
      button({ variant: 'danger', label: 'Reset and restart…', onClick: () => void call('reset_local_configuration').catch(shown) })
    )
  );
}

/** Model settings every chat starts from; a chat's own settings win. */
async function chatDefaultsCard(): Promise<HTMLElement> {
  type Params = { temperature: number | null; maxTokens: number | null; topP?: number | null; instructions: string };
  const current = await invoke<Params>('chat_get_defaults');
  const field = (value: number | null | undefined, attrs: Record<string, string>) => h('input', { class: 'input select-sm', type: 'number', placeholder: 'Model default', value: value ?? '', ...attrs });
  const temperature = field(current.temperature, { min: '0', max: '2', step: '0.1' });
  const maxTokens = field(current.maxTokens, { min: '16', step: '1' });
  const topP = field(current.topP, { min: '0.05', max: '1', step: '0.05' });
  const number = (el: HTMLInputElement) => (el.value.trim() === '' || Number.isNaN(Number(el.value)) ? null : Number(el.value));
  const persist = () =>
    void call<Params>('chat_set_defaults', { params: { temperature: number(temperature), maxTokens: number(maxTokens), topP: number(topP), instructions: '' } })
      .then((saved) => {
        temperature.value = saved.temperature?.toString() ?? '';
        maxTokens.value = saved.maxTokens?.toString() ?? '';
        topP.value = saved.topP?.toString() ?? '';
        toast('Saved. New replies use these unless a chat sets its own.');
      })
      .catch(shown);
  [temperature, maxTokens, topP].forEach((el) => el.addEventListener('change', persist));
  return card(
    h('h3', {}, 'Defaults for every chat'),
    h('p', { class: 'muted' }, "Empty follows each model. A chat's own settings (its menu → Chat settings) win over these."),
    row('Temperature', '0 is focused and repeatable, 1 balanced, up to 2 inventive.', temperature),
    row('Longest reply (tokens)', '', maxTokens),
    row('Top-p', 'Lower keeps to the likeliest words.', topP)
  );
}

/**
 * Update checks (off until the person turns them on; Privado skips them), a check on request, and
 * a diagnostics file for bug reports that holds no content.
 */
async function diagnosticsCard(): Promise<HTMLElement> {
  type Prefs = { updateChecks: boolean; updateChannel: 'stable' | 'preview' };
  const prefs = await invoke<Prefs>('chat_diagnostics_prefs');
  const persist = () =>
    void call('chat_set_diagnostics_prefs', { prefs })
      .then(() => toast('Saved. Takes effect at the next start.'))
      .catch(shown);
  const channel = h(
    'select',
    { class: 'input', 'aria-label': 'Update channel' },
    h('option', { value: 'stable', selected: prefs.updateChannel === 'stable' }, 'Stable'),
    h('option', { value: 'preview', selected: prefs.updateChannel === 'preview' }, 'Preview')
  ) as HTMLSelectElement;
  channel.addEventListener('change', () => {
    prefs.updateChannel = channel.value === 'preview' ? 'preview' : 'stable';
    void call('chat_set_diagnostics_prefs', { prefs })
      .then(() => toast(prefs.updateChannel === 'preview' ? 'You will get previews as they are published.' : 'You will get stable releases only.'))
      .catch(shown);
  });
  const checkNow = button({ variant: 'secondary', label: 'Check now', onClick: () => void call('chat_check_for_updates').catch(shown) });
  const exportBtn = h('button', { class: 'btn btn-secondary' }, icon('download', 14), 'Export diagnostics');
  exportBtn.addEventListener(
    'click',
    () =>
      void call<boolean>('chat_export_diagnostics')
        .then((saved) => saved && toast('Diagnostics saved.'))
        .catch(shown)
  );
  return card(
    h('h3', {}, 'Updates and diagnostics'),
    h('p', { class: 'muted' }, 'Cortex sends nothing about you or your use. Chats, files and keys stay on this computer; requests go only to the providers and services you set up.'),
    row(
      'Check for updates automatically',
      'When on, Cortex asks GitHub at each start whether a newer version exists. Off by default, and skipped in Privado.',
      switchInput(prefs.updateChecks, (v) => {
        prefs.updateChecks = v;
        persist();
      })
    ),
    row('Check for updates now', 'Asks GitHub once, now. Works whether automatic checks are on or off.', checkNow),
    row(
      'Update channel',
      'Stable gets published releases. Preview also gets pre-releases to try new features early; they may have rough edges. Going back to Stable takes effect at the next stable release newer than the version you have.',
      channel
    ),
    row('Diagnostics for a bug report', 'A file with the app version, platform, settings and counts, without anything said, typed or stored.', exportBtn)
  );
}

/** Every shortcut, rebindable: click, press the new keys; Escape cancels, Backspace clears. */
function shortcutsCard(): HTMLElement {
  const rows = h('div', {});
  const render = () =>
    clear(
      rows,
      SHORTCUTS.map((s) => {
        const btn = h('button', { class: 'shortcut-key' }, display(bindingFor(s.action)));
        btn.addEventListener('click', () => {
          btn.classList.add('shortcut-recording');
          btn.textContent = 'Press keys…';
          const onKey = (e: KeyboardEvent) => {
            e.preventDefault();
            e.stopPropagation();
            if (e.key === 'Escape') return done();
            if (e.key === 'Backspace') {
              setBinding(s.action, '');
              return done();
            }
            const combo = comboOf(e);
            // A shortcut needs Ctrl (or Cmd) or Alt, so typing is never taken over.
            if (!combo || !/^(Mod|Alt)\+/.test(combo)) return;
            setBinding(s.action, combo);
            done();
          };
          const done = () => {
            document.removeEventListener('keydown', onKey, true);
            render();
          };
          document.addEventListener('keydown', onKey, true);
        });
        const reset = h(
          'button',
          {
            class: 'link-btn',
            title: 'Back to the default',
            on: {
              click: () => {
                setBinding(s.action, null);
                render();
              },
            },
          },
          'Reset'
        );
        return h('div', { class: 'setting-row' }, h('div', {}, h('strong', {}, s.label), h('small', { class: 'muted' }, `Default ${display(s.fallback)}`)), h('div', { class: 'row-actions' }, reset, btn));
      })
    );
  // Keys that are not rebound, listed so they can be found (UX audit U2-12).
  const fixed = (keys: string, label: string) => h('div', { class: 'setting-row' }, h('div', {}, h('strong', {}, label)), h('div', { class: 'row-actions' }, h('span', { class: 'shortcut-key' }, keys)));
  const fixedRows = h('div', {}, fixed('Esc', 'Stop the reply being written'), fixed('Esc Esc', 'Pause every agent acting on its machine'));
  render();
  return card(h('h3', {}, 'Keyboard shortcuts'), h('p', { class: 'muted' }, 'Click a shortcut and press the new keys. Escape cancels; Backspace leaves it unbound.'), rows, fixedRows);
}
