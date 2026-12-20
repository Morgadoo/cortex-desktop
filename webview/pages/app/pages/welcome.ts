/**
 * The first-run welcome (report 04 §3.8, roadmap R2.9): four steps over the app, with one way to
 * skip it all ("Skip setup"; UX audit M6) —
 * where you work, connect a service, your profile, and "almost ready". The rules (order, when it
 * shows, what it stores, check-then-save) are in core/welcome.ts; this file only draws them.
 *
 * It is its own overlay rather than ui/overlay's `modal`, whose Escape and backdrop click close:
 * here Escape goes one step back, and a stray click must not end the welcome.
 */
import { api } from '../core/api';
import type { ProviderView } from '../core/generated/ipc';
import { call, invoke, reported } from '../core/call';
import { setStoredLanguage, storedLanguage } from '../core/i18n';
import { reloadModels } from '../core/models';
import { programmer } from '../core/prefs';
import { changed, navigate, state } from '../core/state';
import { CONNECT_MESSAGE, INITIAL_WHERE, PLACES, STEPS, cloudNotice, connectService, finishWelcome, nextStep, previousStep, serviceSave, welcomeResume, workPlace, type Place, type Step, type Where } from '../core/welcome';
import { composer } from '../chat/composer/current';
import { localModelsCard } from '../settings/models';
import { hasChatModel } from '../core/welcome';
import { clear, h } from '../ui/h';
import { button, switchInput } from '../ui/ui';
import { icon } from '../ui/icons';
import { activity } from '../ui/activity';

const PLACE_TEXT: Record<Place, [string, string]> = {
  personal: ['Personal', 'Everyday questions, plans, writing, learning something new.'],
  work: ['Work', 'Emails, documents, meetings and analysis.'],
  study: ['Study', 'Classes, summaries, exercises and exam preparation.'],
};

/** The providers the welcome offers first, as report 04 §3.8 lists them; the rest follow. */
const FIRST = ['openai', 'anthropic', 'gcp.gemini', 'mistral'];

let open = false;

/** A radio group of cards: native radios, so arrow keys move between the options. */
function choices<T extends string>(name: string, options: { value: T; title: string; line: string }[], current: T | '', onPick: (value: T) => void): HTMLElement {
  return h(
    'div',
    { class: 'welcome-choices', role: 'radiogroup' },
    options.map((o) => {
      const radio = h('input', { type: 'radio', name, value: o.value, checked: o.value === current });
      radio.addEventListener('change', () => onPick(o.value));
      return h('label', { class: 'welcome-choice' }, radio, h('span', {}, h('strong', {}, o.title), h('small', { class: 'muted' }, o.line)));
    })
  );
}

/** Opens the welcome at `from`; a second call while it is open does nothing. */
export function openWelcome(from: Step = 'place') {
  if (open) return;
  open = true;
  let step: Step = from;
  let place: Place | '' = workPlace.get();
  let requested: Where | '' = INITIAL_WHERE;
  let coder = programmer.get();
  let updates = false;
  const setup = (where: Where) => {
    requested = where;
    go('service');
  };

  const backdrop = h('div', { class: 'welcome-backdrop' });
  const box = h('div', { class: 'welcome', role: 'dialog', 'aria-modal': 'true', 'aria-labelledby': 'welcome-title' });
  backdrop.append(box);

  const close = () => {
    finishWelcome();
    open = false;
    backdrop.remove();
    document.removeEventListener('keydown', onKey, true);
  };
  const go = (to: Step | null) => {
    if (!to) return close();
    step = to;
    void render();
  };
  const back = () => {
    const before = previousStep(step);
    if (before) go(before);
    else close();
  };
  const onKey = (e: KeyboardEvent) => {
    // A dialog opened from inside the welcome (a download's confirmation) handles its own keys.
    if (document.querySelector('.modal-backdrop:not(.leaving)')) return;
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      back();
    } else if (e.key === 'Tab') {
      // Focus stays inside the welcome.
      const items = [...box.querySelectorAll<HTMLElement>('button, a[href], input, select, textarea')].filter((el) => !el.hasAttribute('disabled') && el.offsetParent !== null);
      const first = items[0];
      const last = items[items.length - 1];
      if (!first || !last) return;
      if (e.shiftKey && document.activeElement === first) {
        e.preventDefault();
        last.focus();
      } else if (!e.shiftKey && document.activeElement === last) {
        e.preventDefault();
        first.focus();
      }
    }
  };
  document.addEventListener('keydown', onKey, true);

  /** The frame every step shares: counter, heading, body, and Back / main button. */
  const frame = (title: string, lead: string, body: HTMLElement, main: HTMLButtonElement | null) => {
    const n = STEPS.indexOf(step) + 1;
    clear(
      box,
      h(
        'div',
        { class: 'welcome-top' },
        h('span', { class: 'welcome-count' }, `Step ${n} of ${STEPS.length}`),
        h(
          'span',
          { class: 'welcome-dots', 'aria-hidden': 'true' },
          STEPS.map((s, i) => h('span', { class: `welcome-dot${i < n ? ' on' : ''}${s === step ? ' current' : ''}` }))
        ),
        h('span', { class: 'spacer' }),
        button({ variant: 'link', label: 'Skip setup', onClick: close })
      ),
      h('h1', { id: 'welcome-title' }, title),
      h('p', { class: 'muted welcome-lead' }, lead),
      h('div', { class: 'welcome-body' }, body),
      h('div', { class: 'welcome-foot' }, previousStep(step) ? button({ variant: 'secondary', icon: 'chevronLeft', label: 'Back', onClick: back }) : null, h('span', { class: 'spacer' }), main)
    );
    // The chosen option first, else the step's first field, else its main button.
    (box.querySelector<HTMLElement>('.welcome-body input:checked') ?? box.querySelector<HTMLElement>('.welcome-body input, .welcome-body select, .welcome-foot .btn-primary'))?.focus();
  };

  const placeStep = () => {
    const next = button({
      variant: 'primary',
      label: 'Continue',
      onClick: () => {
        if (place) workPlace.set(place);
        go(nextStep(step));
      },
    });
    frame(
      'Welcome to Cortex',
      'Where will you use the assistant most? This only changes the suggestions you see.',
      choices(
        'welcome-place',
        PLACES.map((p) => ({ value: p, title: PLACE_TEXT[p][0], line: PLACE_TEXT[p][1] })),
        place,
        (p) => {
          place = p;
        }
      ),
      next
    );
  };

  const serviceStep = async () => {
    const providers = (await api.providers().catch(() => [] as ProviderView[])).filter((p) => !p.local && p.checksKey);
    providers.sort((a, b) => rank(a.vendor) - rank(b.vendor));
    // Nothing is chosen for the person (UX audit M2, U1-02): no place, no provider.
    let where: Where | '' = requested;
    requested = INITIAL_WHERE;
    const panel = h('div', { class: 'welcome-panel' });
    const select = h(
      'select',
      { class: 'input', 'aria-label': 'Service' },
      h('option', { value: '', selected: true, disabled: true }, 'Choose a service…'),
      providers.map((p) => h('option', { value: p.vendor, class: 'no-translate' }, p.label))
    );
    const key = h('input', { class: 'input', type: 'password', autocomplete: 'off', placeholder: 'Paste your API key', 'aria-label': 'API key' });
    const status = h('p', { class: 'welcome-status', 'aria-live': 'polite' });
    const keyLink = h('a', { class: 'link', target: '_blank' }, 'Where do I get a key?');
    // Where the data goes, in one sentence, naming the chosen service.
    const notice = h('p', { class: 'welcome-notice' });
    const sync = () => {
      const chosen = providers.find((p) => p.vendor === select.value);
      if (chosen?.keyUrl) keyLink.setAttribute('href', chosen.keyUrl);
      keyLink.hidden = !chosen?.keyUrl;
      clear(notice, icon('globe', 15), h('span', {}, cloudNotice(chosen?.label ?? null)));
    };
    select.addEventListener('change', () => {
      sync();
      clear(status);
    });
    sync();
    const check = button({ variant: 'primary', label: 'Check and continue' });
    const onward = button({ variant: 'primary', label: 'Continue', onClick: () => go(nextStep(step)) });
    const run = async () => {
      status.className = 'welcome-status';
      if (!select.value) {
        status.className = 'welcome-status error-text';
        clear(status, 'Choose a service first.');
        select.focus();
        return;
      }
      check.disabled = true;
      clear(status, activity('loading'), ' Checking the key…');
      const vendor = select.value;
      const result = await connectService(
        {
          check: (v, k) => api.checkProviderKey(v, k),
          save: async (v, k) => void (await api.saveProvider(serviceSave(v, k, providers.find((p) => p.vendor === v)?.settings))),
        },
        vendor,
        key.value
      ).catch(() => ({ ok: false as const, reason: 'failed' as const }));
      check.disabled = false;
      if (result.ok) {
        key.value = '';
        await reported(reloadModels()).catch(() => undefined);
        changed();
        return go(nextStep(step));
      }
      status.className = 'welcome-status error-text';
      clear(status, CONNECT_MESSAGE[result.reason]);
      key.focus();
    };
    check.addEventListener('click', () => void run());
    key.addEventListener('keydown', (e) => {
      if (e.key === 'Enter') void run();
    });
    const cloudPanel = h(
      'div',
      { class: 'welcome-fields' },
      h('label', { class: 'field-label' }, 'Service'),
      select,
      notice,
      h('label', { class: 'field-label' }, 'API key', keyLink),
      key,
      status,
      h('p', { class: 'hint' }, 'The key is checked with the service, then kept in your system’s keychain. It is only ever sent to that service.')
    );
    const localPanel = h('div', { class: 'welcome-fields' }, h('p', { class: 'muted' }, 'Download a model to run on this computer: what you write never leaves it, and it works offline. These are the ones this computer can run.'));
    let loading = false;
    const foot = h('span', { class: 'welcome-main' });
    const show = () => {
      if (where === 'local' && !loading) {
        loading = true;
        const looking = h('p', { class: 'muted' }, 'Looking at this computer…');
        localPanel.append(looking, h('p', { class: 'hint' }, 'Already use Ollama or LM Studio? Add it later in Settings → Model.'));
        void localModelsCard(undefined, true).then((card) => looking.replaceWith(card));
      }
      clear(panel, where === 'cloud' ? cloudPanel : where === 'local' ? localPanel : null);
      // Nothing chosen: Continue goes on without a model, the same as before a choice.
      clear(foot, where === 'cloud' ? check : onward);
    };
    const body = h(
      'div',
      {},
      choices(
        'welcome-where',
        [
          { value: 'local', title: 'On this computer', line: 'Private: what you write never leaves this computer. Works offline, with a model you download.' },
          { value: 'cloud', title: 'A service on the internet', line: 'OpenAI, Anthropic, Google, Mistral and others, with your key. What you write is sent to that service.' },
        ],
        where,
        (w) => {
          where = w;
          show();
        }
      ),
      panel
    );
    show();
    frame('Choose where the assistant runs', 'The assistant needs a model to answer. Run one on this computer, or connect a service you have a key for.', body, null);
    box.querySelector('.welcome-foot')?.append(foot);
    box.querySelector<HTMLElement>('.welcome-body input')?.focus();
  };

  const profileStep = async () => {
    const name = h('input', { class: 'input', value: state.instructions.name, placeholder: 'Your name', autocomplete: 'name' });
    const languages = await invoke<[string, string][]>('chat_ui_languages').catch(() => [] as [string, string][]);
    const stored = storedLanguage();
    const language = h(
      'select',
      { class: 'input', 'aria-label': 'Interface language' },
      h('option', { value: 'auto', selected: stored === 'auto' }, 'Automatic (the system’s language)'),
      h('option', { value: '', selected: stored === '' }, 'English'),
      ...languages.map(([code, label]) => h('option', { value: code, selected: stored === code, class: 'no-translate' }, label))
    );
    const save = async () => {
      const typed = name.value.trim();
      if (typed !== state.instructions.name) {
        state.instructions = { ...state.instructions, name: typed };
        await api.saveInstructions(state.instructions).catch(() => undefined);
      }
      if (language.value !== stored) {
        // The window reloads in the new language and the welcome reopens at the next step.
        setStoredLanguage(language.value);
        welcomeResume.set('ready');
        location.reload();
        return;
      }
      go(nextStep(step));
    };
    const form = h(
      'div',
      { class: 'welcome-fields' },
      h('label', { class: 'field-label' }, 'Name'),
      name,
      h('p', { class: 'hint' }, 'Used in the greeting and shared with the model so it can address you.'),
      h('label', { class: 'field-label' }, 'Language'),
      language
    );
    name.addEventListener('keydown', (e) => {
      if (e.key === 'Enter') void save();
    });
    frame('About you', 'How should the assistant call you, and in which language should Cortex speak?', form, button({ variant: 'primary', label: 'Continue', onClick: () => void save() }));
  };

  const readyStep = () => {
    const sw = switchInput(
      coder,
      (v) => {
        coder = v;
      },
      'I’m a programmer'
    );
    // Asked once, off unless turned on: nothing leaves the computer without the person choosing.
    const updatesSwitch = switchInput(
      updates,
      (v) => {
        updates = v;
      },
      'Check for updates automatically?'
    );
    const finish = () => {
      programmer.set(coder);
      if (updates) void saveUpdateChecks();
      close();
      navigate({ kind: 'home' });
      setTimeout(() => composer.focus());
    };
    const start = button({
      variant: 'primary',
      icon: 'send',
      label: 'Start your first chat',
      onClick: () => {
        if (hasChatModel(state.models)) return finish();
        const download = button({ variant: 'primary', label: 'Download a recommended model', onClick: () => setup('local') });
        frame(
          'Choose a model',
          'The assistant needs a model to answer.',
          h('div', { class: 'welcome-fields' }, download, button({ variant: 'secondary', label: 'Use a provider', onClick: () => setup('cloud') })),
          button({ variant: 'link', label: 'Later', onClick: finish })
        );
        download.focus();
      },
    });
    frame(
      'Almost ready',
      'Two last things, and you can start.',
      h(
        'div',
        {},
        h('label', { class: 'welcome-switch' }, h('span', {}, h('strong', {}, 'I’m a programmer'), h('small', { class: 'muted' }, 'Shows Code in the sidebar, for repositories and coding tasks.')), sw),
        h(
          'label',
          { class: 'welcome-switch' },
          h('span', {}, h('strong', {}, 'Check for updates automatically?'), h('small', { class: 'muted' }, 'Cortex would ask GitHub at each start whether a newer version exists. You can change this, or check now, in Settings → Updates.')),
          updatesSwitch
        )
      ),
      start
    );
    start.focus();
  };

  const render = async () => {
    if (step === 'place') placeStep();
    else if (step === 'service') await serviceStep();
    else if (step === 'profile') await profileStep();
    else readyStep();
  };

  document.body.append(backdrop);
  void render();
}

/** Turns automatic update checks on, keeping the channel the person has. */
async function saveUpdateChecks() {
  type Prefs = { updateChecks: boolean; updateChannel: 'stable' | 'preview' };
  const prefs = await invoke<Prefs>('chat_diagnostics_prefs');
  await call('chat_set_diagnostics_prefs', { prefs: { ...prefs, updateChecks: true } }).catch(() => undefined);
}

function rank(vendor: string): number {
  const i = FIRST.indexOf(vendor);
  return i < 0 ? FIRST.length : i;
}
