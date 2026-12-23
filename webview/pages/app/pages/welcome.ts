/**
 * The first-run welcome (report 04 §3.8, roadmap R2.9): four steps over the app, with one way to
 * skip it all ("Skip setup"; UX audit M6) —
 * where you work, connect a service, your profile, and "almost ready". The rules (order, when it
 * shows, what it stores, check-then-save) are in core/welcome.ts; this file only draws them.
 *
 * It is its own overlay rather than ui/overlay's `modal`, whose Escape and backdrop click close:
 * here Escape goes one step back, and a stray click must not end the welcome.
 */
import { api, type Model } from '../core/api';
import { ServerCheck, offeredName, onThisComputer, replacesServer, serverAddress } from '../core/compatible-server';
import type { CompatibleModels, SuggestedWhy } from '../core/generated/ipc';
import { blockedSentence } from '../core/privado';
import type { ProviderView } from '../core/generated/ipc';
import { call, invoke, reported } from '../core/call';
import { setStoredLanguage, storedLanguage } from '../core/i18n';
import { reloadModels } from '../core/models';
import { programmer } from '../core/prefs';
import { MODEL_REFRESH_FAILED } from '../core/provider-save';
import { changed, navigate, state } from '../core/state';
import { CONNECT_MESSAGE, INITIAL_WHERE, PLACES, STEPS, cloudNotice, localNotice, connectService, finishWelcome, nextStep, previousStep, serviceSave, welcomeResume, workPlace, type Place, type Step, type Where } from '../core/welcome';
import { composer } from '../chat/composer/current';
import { welcomeModels } from '../settings/local-models';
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
const WHY: Record<SuggestedWhy, string> = {
  only: 'It is the only model this server offers.',
  known: 'Cortex knows this model works well with its tools.',
  newest: 'It is the newest of the models Cortex knows.',
  middlePrice: 'It costs a middle price among the models Cortex knows here.',
};

export function openWelcome(from: Step = 'place') {
  if (open) return;
  open = true;
  let step: Step = from;
  let place: Place | '' = workPlace.get();
  let requested: Where | '' = INITIAL_WHERE;
  let coder = programmer.get();
  let updates = false;
  let visit = 0;
  const setup = (where: Where) => {
    requested = where;
    go('service');
  };

  const backdrop = h('div', { class: 'welcome-backdrop' });
  const box = h('div', { class: 'welcome', role: 'dialog', 'aria-modal': 'true', 'aria-labelledby': 'welcome-title' });
  backdrop.append(box);

  const close = () => {
    visit++;
    finishWelcome();
    open = false;
    backdrop.remove();
    document.removeEventListener('keydown', onKey, true);
  };
  const go = (to: Step | null) => {
    visit++;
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
    const entered = visit;
    const providers = (await api.providers().catch(() => [] as ProviderView[])).filter((p) => !p.local && p.checksKey);
    if (visit !== entered) return;
    providers.sort((a, b) => rank(a.vendor) - rank(b.vendor));
    const openai = providers.find((p) => p.vendor === 'openai');
    const server = new ServerCheck();
    let revision = 0;
    // Nothing is chosen for the person (UX audit M2, U1-02): no place, no provider.
    let where: Where | '' = requested;
    requested = INITIAL_WHERE;
    const panel = h('div', { class: 'welcome-panel' });
    const select = h(
      'select',
      { class: 'input', 'aria-label': 'Service' },
      h('option', { value: '', selected: true, disabled: true }, 'Choose a service…'),
      providers.flatMap((p) => {
        const named = h('option', { value: p.vendor, class: 'no-translate' }, p.label);
        return p === openai ? [named, h('option', { value: 'compatible' }, 'OpenAI-compatible server')] : [named];
      })
    );
    const compatible = () => select.value === 'compatible';
    const address = h('input', { class: 'input', type: 'url', dir: 'ltr', autocomplete: 'off', placeholder: 'https://example.org/v1', value: openai?.settings.baseUrl ?? '', name: 'baseUrl' });
    const addressField = h('label', {}, h('span', { class: 'field-label' }, 'Server address'), address);
    const model = h('select', { class: 'input', dir: 'ltr', name: 'model' });
    // One model is put forward with why; the whole list stays behind a button.
    const suggestion = h('div', { class: 'welcome-suggestion', hidden: true });
    const modelField = h('div', { hidden: true }, h('label', {}, h('span', { class: 'field-label' }, 'Model'), suggestion, model));
    const replace = h('input', { type: 'checkbox' });
    // Cortex keeps one server of this kind: say which one goes, instead of asking to "replace the current one".
    const replaced = serverAddress(openai?.settings.baseUrl ?? '')?.host || openai?.label;
    const confirm = h(
      'label',
      { class: 'welcome-choice', hidden: true },
      replace,
      h('span', {}, h('strong', {}, 'Use this server from now on'), h('small', { class: 'muted' }, `It takes the place of ${replaced}, and its key takes the place of the one saved.`))
    );
    const key = h('input', { class: 'input', type: 'password', autocomplete: 'off', placeholder: 'Paste your API key', 'aria-label': 'API key' });
    const status = h('p', { class: 'welcome-status', 'aria-live': 'polite' });
    const keyLink = h('a', { class: 'link', target: '_blank' }, 'Where do I get a key?');
    // Where the data goes, in one sentence, naming the chosen service.
    const notice = h('p', { class: 'welcome-notice' });
    const check = button({ variant: 'primary', label: 'Check and continue' });
    const hint = h('p', { class: 'hint' }, 'The key is checked with the service, then kept in your system’s keychain. It is only ever sent to that service.');
    const sync = () => {
      const chosen = providers.find((p) => p.vendor === select.value);
      const custom = compatible();
      addressField.hidden = !custom;
      hint.hidden = custom;
      const host = serverAddress(custom ? address.value : (chosen?.settings.baseUrl ?? ''))?.host;
      key.disabled = custom && !host;
      if (chosen?.keyUrl) keyLink.setAttribute('href', chosen.keyUrl);
      else keyLink.removeAttribute('href');
      keyLink.hidden = !chosen?.keyUrl || !!host;
      const recipient = chosen && host ? `${chosen.label} · ${host}` : host || chosen?.label || null;
      const here = custom && !!host && onThisComputer(address.value);
      const where = custom && !host ? 'Enter an HTTPS address, or use HTTP on this computer.' : here ? localNotice(host!) : cloudNotice(recipient);
      clear(notice, icon(here ? 'monitor' : 'globe', 15), h('span', {}, where));
      clear(check, custom ? 'Fetch models' : 'Check and continue');
    };
    const reset = (destination: boolean) => {
      revision++;
      server.reset();
      check.disabled = select.disabled = address.disabled = model.disabled = replace.disabled = false;
      if (destination) key.value = '';
      modelField.hidden = confirm.hidden = true;
      suggestion.hidden = true;
      model.hidden = false;
      replace.checked = false;
      clear(model);
      sync();
      clear(status);
    };
    select.addEventListener('change', () => reset(true));
    address.addEventListener('input', () => reset(true));
    key.addEventListener('input', () => reset(false));
    sync();
    const onward = button({ variant: 'primary', label: 'Continue', onClick: () => go(nextStep(step)) });
    const fail = (message: string, field: HTMLElement) => {
      status.className = 'welcome-status error-text';
      clear(status, message);
      field.focus();
    };
    const run = async () => {
      if (check.disabled || where !== 'cloud' || visit !== entered) return;
      const request = ++revision;
      const current = () => entered === visit && revision === request;
      status.className = 'welcome-status';
      if (!select.value) {
        status.className = 'welcome-status error-text';
        clear(status, 'Choose a service first.');
        select.focus();
        return;
      }
      if (compatible() && openai) {
        if (!serverAddress(address.value)) return fail('Enter an HTTPS address, or use HTTP on this computer.', address);
        if (!server.saved && !key.value.trim()) return fail(CONNECT_MESSAGE.empty, key);
        if (modelField.hidden) {
          check.disabled = true;
          clear(status, activity('loading'), ' Checking the key…');
          try {
            let suggested: string | null = null;
            let why: SuggestedWhy | null = null;
            const ids = await server.list(address.value, key.value, async (baseUrl, apiKey) => {
              const offered = await invoke<CompatibleModels>('chat_check_compatible_server', { baseUrl, apiKey });
              suggested = offered.suggested;
              why = offered.why;
              return offered.models;
            });
            if (!current() || !ids) return;
            clear(
              model,
              h('option', { value: '', disabled: true, selected: true }, 'Choose a model'),
              ids.map((id) => h('option', { value: id, class: 'no-translate' }, offeredName(id)))
            );
            // With nothing to suggest the person chooses; never silently the first by name.
            model.value = suggested ?? '';
            model.hidden = !!suggested;
            suggestion.hidden = !suggested;
            if (suggested && why) {
              const more = button({
                variant: 'subtle',
                size: 'sm',
                label: 'Other models',
                onClick: () => {
                  suggestion.hidden = true;
                  model.hidden = false;
                  model.focus();
                },
              });
              clear(suggestion, h('div', {}, h('strong', { class: 'no-translate' }, offeredName(suggested)), h('small', { class: 'muted' }, WHY[why])), ids.length > 1 ? more : null);
            }
            modelField.hidden = false;
            confirm.hidden = !replacesServer(openai, address.value);
            clear(status);
            clear(check, 'Save and continue');
            check.disabled = false;
            (suggested ? check : model).focus({ preventScroll: true });
            modelField.scrollIntoView({ block: 'center' });
          } catch (e) {
            if (!current()) return;
            const code = e instanceof Error ? e.message : String(e);
            const message =
              code === 'refused'
                ? CONNECT_MESSAGE.refused
                : code === 'unreachable'
                  ? CONNECT_MESSAGE.unreachable
                  : code === 'invalid-address'
                    ? 'Enter an HTTPS address, or use HTTP on this computer.'
                    : 'Could not list models. Check the address and key, or add models manually in Settings.';
            fail(blockedSentence(e) ?? message, code === 'refused' ? key : address);
          } finally {
            if (current()) check.disabled = false;
          }
          return;
        }
        if (!model.value) return fail('Choose a model first.', model);
        check.disabled = select.disabled = address.disabled = key.disabled = model.disabled = replace.disabled = true;
        const result = await server.save<Model>(openai, address.value, key.value, model.value, replace.checked, {
          current,
          readProvider: async () => (await api.providers()).find((p) => p.vendor === 'openai'),
          saveProvider: api.saveProvider,
          saved: (saved) => {
            Object.assign(openai, saved);
            key.value = '';
            confirm.hidden = true;
          },
          setDefaultModel: api.setDefaultModel,
          models: api.models,
        });
        if (!current() || result === 'stale') return;
        check.disabled = select.disabled = address.disabled = false;
        model.disabled = key.disabled = replace.disabled = server.saved;
        if (result === 'confirm') return fail('Choose “Use this server from now on” first, or go back and keep the server you have.', replace);
        if (result === 'changed') {
          reset(true);
          return fail('Server settings changed. Go back and reopen this step.', address);
        }
        if (result === 'storage') return fail('Could not save these settings. Try again.', key);
        if (result === 'model') {
          clear(check, 'Retry');
          return fail('Server saved. Could not load the chosen model. Try again or choose another model in Settings.', check);
        }
        state.models = result.models;
        state.model = state.defaultModel = result.reference;
        server.reset();
        changed();
        return go(nextStep(step));
      }
      check.disabled = true;
      clear(status, activity('loading'), ' Checking the key…');
      const vendor = select.value;
      const result = await connectService(
        {
          check: (v, k) => api.checkProviderKey(v, k),
          save: async (v, k) => {
            if (current()) await api.saveProvider(serviceSave(v, k, providers.find((p) => p.vendor === v)?.settings));
          },
        },
        vendor,
        key.value
      );
      if (!current()) return;
      check.disabled = false;
      if (result.ok) {
        key.value = '';
        await reported(reloadModels(), () => MODEL_REFRESH_FAILED).catch(() => undefined);
        changed();
        if (current()) go(nextStep(step));
        return;
      }
      status.className = 'welcome-status error-text';
      clear(status, CONNECT_MESSAGE[result.reason]);
      key.focus();
    };
    check.addEventListener('click', () => void run());
    key.addEventListener('keydown', (e) => {
      if (e.key === 'Enter') void run();
    });
    const cloudPanel = h('div', { class: 'welcome-fields' }, h('label', { class: 'field-label' }, 'Service'), select, addressField, notice, h('label', { class: 'field-label' }, 'API key', keyLink), key, modelField, confirm, status, hint);
    const localPanel = h('div', { class: 'welcome-fields' }, h('p', { class: 'muted' }, 'Download a model to run on this computer: what you write never leaves it, and it works offline. These are the ones this computer can run.'));
    let loading = false;
    const foot = h('span', { class: 'welcome-main' });
    const show = () => {
      if (where === 'local' && !loading) {
        loading = true;
        const looking = h('p', { class: 'muted' }, 'Looking at this computer…');
        localPanel.append(looking, h('p', { class: 'hint' }, 'Already use Ollama or LM Studio? Add it later in Settings → Model.'));
        void welcomeModels().then((card) => looking.replaceWith(card));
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
          reset(true);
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
