/** Settings cards for models: each provider's key and models, the model profiles, and the backup, review and Auto models. */
import { modelOptions } from '../core/model-list';
import { hasFeature } from '../core/features';
import type { Model, Provider } from '../core/api';
import type { ProfileChoice, ProfileModels, ProfileSettings, TaskSettings } from '../core/generated/ipc';
import { PROFILE_LABEL, PROFILE_PROMISE, PROFILES } from '../core/profiles';
import { clear } from '../ui/h';
import { button, switchInput } from '../ui/ui';
import { openWelcome } from '../pages/welcome';
import { reloadModels } from '../core/models';
import { row } from './row';
import { saveTurnLimits } from './task-limits';
import { api } from '../core/api';
import { h } from '../ui/h';
import { icon } from '../ui/icons';
import { toast } from '../ui/overlay';
import { state } from '../core/state';
import { card } from '../ui/ui';
import { localModelsCard } from './local-models';
import { embeddingCard, extractionCard, mediaCard } from './models';
import { modelPricesCard } from './model-prices';
import { decisorModelCard, localDeviceCard, localModelChoices } from './this-computer';
import { codeLinkCard } from './code-link';
import { call, invoke, reported, shown } from '../core/call';
import type { CardContext, Cards, Drawn } from './card';
import { sentLabel, timeLabel } from '../core/clock';
import { CONNECT_MESSAGE, MISTRAL_UNAVAILABLE, NO_MISTRAL_CHAT } from '../core/welcome';
import { plural } from '../core/plural';
import { PRIVATE_CHANGED } from '../chat/composer/private-badge';
import { PRIVATE_CHAT } from '../chat/route-reason';
import { privateOffSends } from '../core/prefs';
import { blockedSentence } from '../core/privado';
import { keyLeft, MODEL_REFRESH_FAILED, providerSaveMessage } from '../core/provider-save';
import { modelIds, toggleModel } from './model-choices';
import { spentMonthRow } from './spent-month';
import { onThisComputer as isHere } from '../core/remote-services';

/** The model a reply switches to, once, when its own fails before answering. */
export async function backupModelCard(): Promise<HTMLElement> {
  const current = await invoke<string | null>('chat_backup_model').catch(() => null);
  const select = h(
    'select',
    { class: 'input' },
    h('option', { value: '' }, 'None: show the error'),
    modelOptions(state.models, current).map((o) => h('option', { value: o.value, selected: o.selected }, o.label))
  );
  select.addEventListener(
    'change',
    () =>
      void call('chat_set_backup_model', { reference: select.value || null })
        .then(() => toast('Saved.'))
        .catch(shown)
  );
  return card(
    h('h3', {}, 'Backup model'),
    h('p', { class: 'muted' }, "When a reply's model fails before answering (a provider down, an account out of credit, a key refused), the reply continues once with this model and says so. An agent's own backup model comes first."),
    select
  );
}

const OUTAGE_CHOICES: [number, string][] = [
  [0, 'Do not keep trying'],
  [15, 'Keep trying for 15 minutes'],
  [60, 'Keep trying for 1 hour'],
  [180, 'Keep trying for 3 hours'],
  [480, 'Keep trying for 8 hours'],
];

/** For how long a turn with work done waits for a service that went away (change `long-outage`). */
export async function outageCard(): Promise<HTMLElement> {
  const { outageMinutes } = (await invoke<TaskSettings>('chat_task_settings')).turnLimits;
  const choices = [...OUTAGE_CHOICES];
  // A time set by hand in the settings file stays a choice.
  if (!choices.some(([minutes]) => minutes === outageMinutes)) choices.push([outageMinutes, `Keep trying for ${outageMinutes} min`]);
  const title = 'When the model’s service goes away';
  const select = h(
    'select',
    { class: 'input', 'aria-label': title },
    choices.sort(([a], [b]) => a - b).map(([minutes, words]) => h('option', { value: String(minutes) }, words))
  );
  select.value = String(outageMinutes);
  select.addEventListener('change', () => void saveTurnLimits({ outageMinutes: Number(select.value) }));
  return card(
    h('h3', {}, title),
    h('p', { class: 'muted' }, 'How long a reply that already has work done asks again, at growing intervals. This time does not count as working time. A first question always fails quickly, and a backup model takes over first.'),
    select
  );
}

/** The model that reviews what the assistant writes for itself, before the user decides. */
export async function reviewModelCard(): Promise<HTMLElement> {
  const current = await invoke<string | null>('chat_review_model').catch(() => null);
  const select = h(
    'select',
    { class: 'input' },
    h('option', { value: '' }, "The chat's own model"),
    modelOptions(state.models, current).map((o) => h('option', { value: o.value, selected: o.selected }, o.label))
  );
  select.addEventListener(
    'change',
    () =>
      void call('chat_set_review_model', { reference: select.value || null })
        .then(() => toast('Saved.'))
        .catch(shown)
  );
  return card(
    h('h3', {}, 'Reviewer model'),
    h(
      'p',
      { class: 'muted' },
      hasFeature('self-improvement')
        ? "Before you approve a tool the assistant wrote or a change it proposes, another model reviews it and its verdict is on the card. A different model from the chat's is a more independent reviewer."
        : "Before you approve a tool or skill the assistant wrote, you can read the review on the card. Choose a different model from the chat's for a more independent review."
    ),
    h(
      'p',
      { class: 'muted' },
      'In Automatic, the model you choose here also reads the steps about to run and what you wrote in the chat, with the files of your latest message. A cloud model gets this also when the chat uses a model on this computer, except your earlier messages.'
    ),
    select
  );
}

/** Automático's pins: models that stand in for its Rápido and Inteligente choices. */
async function adaptiveRows(): Promise<Node[]> {
  const [fast, strong] = await invoke<[string | null, string | null]>('chat_router_models').catch(() => [null, null] as [null, null]);
  const choices = state.models.filter((m) => m.reference !== 'auto/router');
  const pick = (current: string | null) =>
    h(
      'select',
      { class: 'input' },
      h('option', { value: '' }, 'Not set'),
      modelOptions(choices, current).map((o) => h('option', { value: o.value, selected: o.selected }, o.label))
    );
  const fastSel = pick(fast);
  const strongSel = pick(strong);
  const save = () =>
    void call('chat_set_router_models', { fast: fastSel.value || null, strong: strongSel.value || null })
      .then(async () => {
        await reported(reloadModels());
        toast('Saved.');
      })
      .catch(shown);
  fastSel.addEventListener('change', save);
  strongSel.addEventListener('change', save);
  return [
    h('h4', {}, 'Adaptive'),
    h('p', { class: 'muted' }, 'It picks Fast, Balanced or Smart for each message and says why by the reply. Set these to use other models for its fast and strong choices; with Private on, only models on this computer are used.'),
    row('Fast model', 'Quick questions, small talk, short rewrites.', fastSel),
    row('Strong model', 'Code, analysis, planning, long documents.', strongSel),
  ];
}

/**
 * Advanced, and the one place that says it: which model each profile uses with the cloud provider,
 * on this computer with Privado on, and in Adaptive. Typed freely, so a gateway's own model ids work; empty leaves the app's choice
 * (shown as the placeholder).
 */
export async function profilesCard(providers: Provider[]): Promise<HTMLElement> {
  const body = h('div', {});
  // Drawn once: saving a field above draws only its own part again.
  const [onThisComputer, adaptive] = await Promise.all([localModelChoices(), adaptiveRows()]);
  const others = h('details', { class: 'tc-detected' }, h('summary', {}, 'Use another model on this computer'));
  const labelOf = (vendor: string) => providers.find((p) => p.vendor === vendor)?.label ?? vendor;
  const render = async () => {
    const view = await api.modelProfiles();
    const settings = view.settings;
    const save = (next: ProfileSettings) =>
      void call('chat_set_model_profiles', { settings: next })
        .then(async () => {
          await reported(reloadModels());
          toast('Saved.');
          await render();
        })
        .catch(shown);
    const provider = h(
      'select',
      { class: 'input' },
      h('option', { value: '' }, 'Automatic'),
      view.providers.map((v) => h('option', { value: v, selected: v === settings.provider }, labelOf(v)))
    );
    provider.addEventListener('change', () => save({ ...settings, provider: provider.value || null }));
    // One input per profile, with the models listed as suggestions.
    const inputs = (listId: string, models: Model[], chosen: ProfileModels, automatic: ProfileChoice[], prefix: string, onSave: (next: ProfileModels) => void) => {
      const list = h(
        'datalist',
        { id: listId },
        models.map((m) => h('option', { value: prefix ? m.id : m.reference }))
      );
      return [
        list,
        ...PROFILES.map((p) => {
          const auto = automatic.find((c) => c.profile === p)?.reference ?? '';
          const input = h('input', { class: 'input', list: listId, value: chosen[p] ?? '', placeholder: prefix && auto.startsWith(prefix) ? auto.slice(prefix.length) : auto });
          input.addEventListener('change', () => onSave({ ...chosen, [p]: input.value.trim() || null }));
          const missing = prefix === 'mistral/' && chosen[p] && !models.some((m) => m.id === chosen[p]);
          return row(PROFILE_LABEL[p], missing ? MISTRAL_UNAVAILABLE : PROFILE_PROMISE[p], input);
        }),
      ];
    };
    const vendor = view.provider;
    const cloudChosen = (vendor && settings.cloud[vendor]) || { fast: null, balanced: null, smart: null };
    clear(
      body,
      row('Provider', 'The cloud provider the profiles use.', provider),
      vendor ? h('h4', {}, labelOf(vendor)) : h('p', { class: 'muted' }, 'Set up a provider above first.'),
      ...(vendor ? inputs('profile-cloud-models', view.cloudModels, cloudChosen, view.cloud, `${vendor}/`, (next) => save({ ...settings, cloud: { ...settings.cloud, [vendor]: next } })) : []),
      h('h4', {}, 'Private (on this computer)'),
      onThisComputer,
      others
    );
    // Open while one is set: it is the one in use, whatever the choice above says.
    if (PROFILES.some((p) => settings.local[p])) others.open = true;
    others.replaceChildren(
      others.firstElementChild as HTMLElement,
      h('p', { class: 'muted' }, 'One from Ollama, LM Studio or another server here. It replaces the choice above; empty keeps that choice.'),
      ...inputs('profile-local-models', view.localModels, settings.local, view.local, '', (next) => save({ ...settings, local: next }))
    );
  };
  await render().catch(shown);
  return card(
    h('h3', {}, 'Which model each profile uses'),
    h('p', { class: 'muted' }, 'Fast, Balanced and Smart. Leave a field empty for the automatic choice shown in it; type any model id your provider serves.'),
    h('div', { class: 'profiles-map' }, body, adaptive)
  );
}

/** The first-run welcome again (pages/welcome.ts), from its first step; an advanced card of Profile. */
function welcomeCard(closeSettings: () => void): HTMLElement {
  return card(
    h('h3', {}, 'Welcome'),
    h('p', { class: 'muted' }, 'Walk through the first-run setup again: where you work, a service, your profile.'),
    h(
      'div',
      { class: 'card-actions start' },
      button({
        variant: 'secondary',
        label: 'Set up again',
        onClick: () => {
          closeSettings();
          openWelcome('place');
        },
      })
    )
  );
}

function modelDiscovery(baseUrl: HTMLInputElement, key: HTMLInputElement, models: HTMLInputElement) {
  const fetch = h('button', { class: 'btn btn-secondary' }, 'Fetch models');
  const choices = h('div', { class: 'model-choices', 'aria-live': 'polite' });
  let version = 0;
  const reset = () => {
    version++;
    fetch.disabled = false;
    clear(choices);
  };
  baseUrl.oninput = key.oninput = reset;
  models.oninput = () => {
    const ids = new Set(modelIds(models.value));
    for (const box of choices.querySelectorAll('input')) box.checked = ids.has(box.value);
  };
  fetch.onclick = async () => {
    const request = ++version;
    fetch.disabled = true;
    choices.textContent = 'Loading…';
    try {
      const ids = await invoke<string[]>('chat_discover_models', { baseUrl: baseUrl.value, apiKey: key.value || null });
      if (request !== version) return;
      const selected = new Set(modelIds(models.value));
      clear(
        choices,
        ids.length
          ? ids.map((id) => {
              const box = h('input', { type: 'checkbox', value: id, checked: selected.has(id) });
              box.onchange = () => {
                models.value = toggleModel(models.value, id, box.checked);
              };
              return h('label', {}, box, h('bdi', {}, id));
            })
          : 'No models found.'
      );
    } catch (error) {
      if (request === version) choices.textContent = blockedSentence(error) ?? 'Could not fetch models. Check the URL and key or add models manually.';
    } finally {
      if (request === version) fetch.disabled = false;
    }
  };
  return h('div', {}, fetch, choices, h('details', {}, h('summary', {}, 'Extra models'), models));
}

/**
 * What is known of a provider: whether it is set up and on, and how the last real call to it since
 * Cortex started ended (change `long-outage`). A saved key alone never makes it look tested.
 */
export function providerStatus({ ready, local, settings, lastCall }: Pick<Provider, 'ready' | 'local' | 'settings' | 'lastCall'>): { words: string; tone: '' | 'ok' | 'warn'; why: string } {
  if (!ready) return { words: settings.hasKey ? 'Disabled' : local ? 'Local' : 'Not set up', tone: '', why: '' };
  if (!lastCall) return { words: 'On', tone: '', why: '' };
  const at = timeLabel(lastCall.since);
  const why = lastCall.why ?? '';
  if (lastCall.ended === 'answered') return { words: `On, answered at ${at}`, tone: 'ok', why };
  return { words: lastCall.ended === 'silent' ? `On, no answer since ${at}` : `On, refusing since ${at}`, tone: 'warn', why };
}

export function providerCard(provider: Provider): HTMLElement {
  const details = h('details', { class: 'card provider', open: false });
  const status = h('span', { role: 'status' });
  const test = button({ label: 'Test', size: 'sm', title: 'Ask one model of this provider for a single word' });
  const showStatus = () => {
    const { words, tone, why } = providerStatus(provider);
    status.textContent = words;
    status.className = `status-badge ${tone}`;
    status.title = why;
    test.hidden = !provider.ready;
  };
  showStatus();
  const compatible = provider.vendor === 'openai';
  // Ollama and the others count as here only while their address is this computer.
  const address = provider.settings.baseUrl;
  const here = provider.local && (!address || isHere(address));
  details.append(
    h(
      'summary',
      {},
      icon(here ? 'monitor' : 'globe', 18),
      // Written here too, so its "or" is translated; the others are names.
      h('strong', {}, compatible ? 'OpenAI-compatible server' : provider.vendor === 'llamacpp' ? 'llama.cpp, LM Studio or vLLM' : provider.label),
      here ? h('span', { class: 'tag' }, 'on this device') : null,
      h('span', { class: 'spacer' }),
      status,
      test
    )
  );

  const key = h('input', {
    class: 'input',
    type: 'password',
    placeholder: provider.settings.hasKey ? '•••••••• saved in keychain' : provider.envKey ? `Using ${provider.envKey} from the environment variables` : provider.requiresKey ? 'API key' : 'API key (optional)',
    autocomplete: 'off',
  });
  const baseUrl = h('input', { class: 'input', dir: 'ltr', name: 'baseUrl', 'aria-label': 'Base URL', value: provider.settings.baseUrl ?? '', placeholder: provider.defaultBaseUrl });
  const models = h('input', { class: 'input', value: provider.settings.customModels.join(', '), placeholder: provider.local ? 'Local models, e.g. llama3.2, qwen3:8b' : 'Model names from your provider, separated by commas' });
  const enabled = switchInput(provider.settings.enabled || !provider.settings.hasKey, () => {});
  const result = h('p', { class: 'hint', 'aria-live': 'polite' }, provider.lastCall?.why ?? '');

  const mistral = provider.vendor === 'mistral';
  const last = h('p', { class: 'hint' });
  const showDiscovery = () => {
    last.hidden = !provider.discoveredAt;
    last.textContent = provider.discoveredAt ? `Models last checked: ${sentLabel(provider.discoveredAt)}` : '';
  };
  showDiscovery();
  const save = async (clearKey = false, refreshModels = false) => {
    let saved: Provider;
    try {
      saved = await api.saveProvider({
        vendor: provider.vendor,
        enabled: enabled.checked,
        baseUrl: baseUrl.value,
        customModels: modelIds(models.value),
        apiKey: clearKey ? undefined : key.value || undefined,
        refreshModels,
        clearKey,
      });
    } catch (error) {
      const code = String(error).replace(/^Error:\s*/, '');
      result.textContent = refreshModels && (code === 'private' || code === 'refused' || code === 'unreachable' || code === 'failed') ? CONNECT_MESSAGE[code] : providerSaveMessage(error);
      result.classList.add('error-text');
      return;
    }
    result.classList.remove('error-text');
    const keyless = keyLeft(provider.settings.hasKey && !clearKey, saved.settings.hasKey);
    delete provider.discoveredAt;
    Object.assign(provider, saved);
    showDiscovery();
    remove.hidden = !saved.settings.hasKey;
    key.value = '';
    key.placeholder = saved.settings.hasKey ? '•••••••• saved in keychain' : 'API key';
    showStatus();
    if (keyless) toast(keyless);
    try {
      await reloadModels();
      if (saved.ready && saved.discoveredAt && !state.models.some((m) => m.vendor === 'mistral')) {
        result.textContent = NO_MISTRAL_CHAT;
        return;
      }
      result.textContent = saved.ready ? plural(state.models.filter((m) => m.vendor === provider.vendor).length, { one: 'Saved. {0} model available.', other: 'Saved. {0} models available.' }) : 'Saved.';
    } catch {
      result.textContent = MODEL_REFRESH_FAILED;
      result.classList.add('error-text');
    }
  };

  const remove = button({ label: 'Remove key', variant: 'danger', onClick: () => void submit(true) });
  remove.hidden = !provider.settings.hasKey;
  const primary = button({ label: 'Save', variant: 'primary', onClick: () => void submit(false, mistral && !!key.value.trim() && enabled.checked) });
  const refresh = button({ label: 'Refresh models', onClick: () => void submit(false, true) });
  const syncActions = () => {
    if (!mistral) return;
    const verify = !!key.value.trim() && enabled.checked;
    primary.textContent = verify ? 'Check key and save' : 'Save';
    refresh.hidden = verify || !provider.settings.hasKey || !enabled.checked || !provider.settings.enabled || baseUrl.value.trim() !== (provider.settings.baseUrl ?? '') || models.value !== provider.settings.customModels.join(', ');
  };
  const submit = async (clearKey: boolean, discover = false) => {
    const controls = [key, baseUrl, models, enabled, primary, remove, refresh];
    for (const control of controls) control.disabled = true;
    if (discover) result.textContent = 'Checking the key…';
    try {
      await save(clearKey, discover);
    } finally {
      for (const control of controls) control.disabled = false;
      syncActions();
    }
  };
  for (const control of [key, baseUrl, models, enabled]) control.addEventListener('input', syncActions);
  refresh.hidden = !provider.settings.hasKey || !provider.settings.enabled;

  // Test is a separate, explicit generation.
  test.addEventListener('click', async (e) => {
    // Inside the summary: the click is not for opening the card.
    e.preventDefault();
    result.classList.remove('error-text');
    // The model in use, else one the user added, else the first the catalog lists.
    const ofProvider = state.models.filter((m) => m.vendor === provider.vendor);
    const model = ofProvider.find((m) => m.reference === state.model) ?? ofProvider.find((m) => provider.settings.customModels.includes(m.id)) ?? ofProvider[0];
    if (!model) {
      result.textContent = 'Save the provider first; no model of it is available yet.';
      details.open = true;
      return;
    }
    test.disabled = true;
    status.textContent = 'Testing…';
    try {
      const reply = await api.testModel(model.reference);
      result.textContent = `✓ ${model.name} answered: “${reply.trim().slice(0, 80)}”`;
    } catch (e) {
      result.textContent = e === PRIVATE_CHAT ? PRIVATE_CHAT : (blockedSentence(e) ?? 'Could not test the model. Check the server address, model name and API key.');
      result.classList.add('error-text');
      details.open = true;
    }
    const now = await api.providers().catch(() => []);
    provider.lastCall = now.find((p) => p.vendor === provider.vendor)?.lastCall ?? null;
    test.disabled = false;
    showStatus();
  });

  details.append(
    h(
      'div',
      { class: 'provider-form' },
      row('Enabled', 'Offer this provider’s models in the composer.', enabled),
      h('label', { class: 'field-label' }, 'API key', provider.keyUrl ? h('a', { href: provider.keyUrl, target: '_blank', class: 'link' }, 'Get a key') : null),
      key,
      h('label', { class: 'field-label' }, 'Base URL'),
      baseUrl,
      h('p', { class: 'hint' }, provider.local ? 'Where the server listens.' : 'Leave empty for the official endpoint; set it for a proxy or a compatible gateway.'),
      compatible ? modelDiscovery(baseUrl, key, models) : [h('label', { class: 'field-label' }, 'Extra models'), models],
      mistral ? last : null,
      result,
      h('div', { class: 'card-actions' }, remove, mistral ? refresh : null, primary)
    )
  );
  return details;
}

/** Local servers and compatible gateways stay visible even before setup. */
async function providersCard(ctx: CardContext): Promise<Drawn> {
  const providers = await ctx.once('providers', () => api.providers());
  const list = h('div', { class: 'provider-list' });
  const sorted = [...providers].sort((a, b) => Number(b.ready) - Number(a.ready));
  const others = h('div', { class: 'provider-list' });
  for (const provider of sorted) (provider.local || provider.vendor === 'openai' ? list : others).append(providerCard(provider));
  if (others.childElementCount) list.append(h('details', { class: 'other-providers' }, h('summary', {}, 'Third-party providers'), others));
  return list;
}

/**
 * "In Private, allow internet search": Privado blocks every destination outside this computer; this
 * lets web search reach the chosen engine and nothing else. Off by default; while it is on, the
 * composer's Private mark says so.
 */
async function privateWebSearchCard(): Promise<HTMLElement> {
  const view = await api.modelProfiles();
  const toggle = switchInput(
    view.settings.privateWebSearch,
    (on) =>
      void api
        .modelProfiles()
        .then((fresh) => api.setModelProfiles({ ...fresh.settings, privateWebSearch: on }))
        .then(() => {
          view.settings.privateWebSearch = on;
          window.dispatchEvent(new Event(PRIVATE_CHANGED));
          toast('Saved.');
        })
        .catch(shown)
  );
  return row(
    'In Private, allow internet search',
    'Private keeps everything on this computer. When on, web search still reaches the search engine you chose, which receives your search words; pages, previews, voice and connections stay blocked.',
    toggle
  );
}

/** Audit C10: the one click that turns Privado off and sends, for who wants it back. */
function privateOffSendsRow(): HTMLElement {
  return row(
    'Turning off Private in a refused message also sends it',
    'Off: “Turn off Private” only turns it off, and you send the message yourself, to the service it names. On: one click turns it off and sends the message.',
    switchInput(privateOffSends.get(), (v) => void privateOffSends.set(v))
  );
}

/** The cards of this module and of `models.ts`, by the schema's setting id (see `cards.ts`). */
export const providerCards = {
  'providers-and-api-keys': providersCard,
  'spent-this-month': (ctx) => spentMonthRow(ctx.close),
  'built-in-models': localModelsCard,
  'device-for-local-models': localDeviceCard,
  'local-model-per-profile': { within: 'model-profiles' },
  'decisor-model': decisorModelCard,
  'private-internet-search': privateWebSearchCard,
  'private-off-sends': privateOffSendsRow,
  'model-profiles': async (ctx) => profilesCard(await ctx.once('providers', () => api.providers())),
  // The models that step in for another: the backup and the reviewer.
  'backup-model': async () => [await backupModelCard(), await outageCard(), await reviewModelCard()],
  'model-prices': modelPricesCard,
  'images-and-voice': mediaCard,
  'document-extraction': extractionCard,
  // The list itself is on the Code home now (`chat/code-home.ts`).
  'acp-agents': (ctx) => codeLinkCard(ctx, 'External coding agents', 'code-external-agents'),
  'semantic-search': embeddingCard,
  'set-up-again': (ctx) => welcomeCard(ctx.close),
} satisfies Cards;
