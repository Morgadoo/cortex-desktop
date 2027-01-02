/**
 * The models that run on this computer (R5.3, R5.4; one list since `settings-in-order` D2): the
 * model of each profile first, with what it does here in words, then every other model behind "See
 * all models". They were two cards, each with its own Download and its own opinion. The backend
 * judges both the same way (`local_models/fit.rs`); the words are in `core/this-computer.ts`.
 */
import { listen } from '../../../shared/tauri';
import type { Profile, ProfileVerdict, ThisComputer } from '../core/generated/ipc';
import { call, invoke, shown } from '../core/call';
import { pickModel, reloadModels } from '../core/models';
import { showAdvanced } from '../core/prefs';
import { PROFILE_LABEL } from '../core/profiles';
import { deviceInUse, deviceName, cardParts, downloadQuestion, downloadSize, howChosen, memoryLine, offersDownload, processorParts, speedNote, tokensPerSecond, verdictNote, verdictWords } from '../core/this-computer';
import { recommendations, type CatalogueChoice } from '../core/welcome';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { confirmDialog, toast } from '../ui/overlay';
import { button, card } from '../ui/ui';
import { downloadEnded, downloadRing } from '../ui/download-ring';
import { speechModel } from '../voice/feedback';
import { catalogueGroups } from './model-choices';
import { downloadProfileModel } from './this-computer';

export interface LocalModel extends CatalogueChoice {
  speechDevice?: string | null;
  id: string;
  name: string;
  kind: 'chat' | 'speech' | 'embedding' | 'reranker' | 'decision';
  sizeMb: number;
  note: string;
  installed: boolean;
  downloading: boolean;
}

/** A download reports the model's id, or the profile it was asked for by. */
type DownloadProgress = { id?: string; profile?: Profile; done: number; total: number };
let listening = false;

/** What to do with a model just downloaded, which depends on what it is for. */
function readyNote(m: LocalModel): string {
  switch (m.kind) {
    case 'chat':
      return `${m.name} is ready. Pick it in the model menu, under Built-in.`;
    case 'embedding':
      return `${m.name} is ready. Choose Built-in under Search by meaning.`;
    case 'reranker':
      return `${m.name} is ready. Library and project searches now put the best passages first.`;
    case 'decision':
      return `${m.name} is ready. Choose it under Model for quick decisions to decide faster.`;
    case 'speech':
      return `${m.name} is ready. Choose Built-in under Settings → Voice → Dictation.`;
  }
}

/** What one row shows: a catalogue model, or a profile's, whose size counts the image reader. */
interface Row {
  /** The model's id; `null` when this computer has none for the profile. */
  id: string | null;
  profile?: Profile;
  title: string;
  /** Under the title, each piece its own text so each is translated whole. */
  detail: string[];
  words: { label: string; tone: string } | null;
  /** The speed in numbers, for who has the advanced options on. */
  speed: string | null;
  recommended?: boolean;
  /** The one a person without any would start with: its button is the card's next step. */
  first?: boolean;
  installed: boolean;
  /** Starts the download; null when the row offers none. It calls `started` once nothing is left to ask. */
  download: ((started: () => void) => Promise<unknown>) | null;
}

/** The rows and what they share: the list of models and the downloads under way. */
class ModelRows {
  readonly el = h('div', { class: 'local-models' });
  list: LocalModel[] = [];
  private rings = new Map<string, ReturnType<typeof downloadRing>>();
  private progress = new Map<string, { done: number; total: number }>();

  /** `draw` puts the rows on the screen; `reload` reads the list again first. */
  constructor(
    private draw: () => void,
    private reload: () => Promise<void>,
    private idOf: (e: DownloadProgress) => string | null | undefined = (e) => e.id
  ) {
    if (!listening) {
      listening = true;
      void listen<DownloadProgress>('local-model-progress', (detail) => {
        for (const list of document.querySelectorAll('.local-models')) list.dispatchEvent(new CustomEvent('download-progress', { detail }));
      });
    }
    this.el.addEventListener('download-ended', (event) => {
      this.progress.delete((event as CustomEvent<string>).detail);
      void this.reload();
    });
    this.el.addEventListener('download-progress', (event) => {
      const p = (event as CustomEvent<DownloadProgress>).detail;
      const id = this.idOf(p);
      if (!id) return;
      this.progress.set(id, { done: p.done, total: p.total });
      const ring = this.rings.get(id);
      if (ring) ring.update(p.done, p.total);
      else if (this.el.querySelector(`[data-model="${CSS.escape(id)}"]`)) this.draw();
    });
  }

  /** Call before the rows are drawn again. */
  forget() {
    this.rings.clear();
  }

  row(r: Row): HTMLElement {
    const model = this.list.find((m) => m.id === r.id);
    const p = r.id ? this.progress.get(r.id) : undefined;
    const busy = !r.installed && Boolean(p || model?.downloading);
    const ring = busy ? downloadRing(r.title) : null;
    if (ring && r.id) {
      this.rings.set(r.id, ring);
      if (p) ring.update(p.done, p.total);
    }
    return h(
      'div',
      { class: 'local-model', dataset: { model: r.id ?? '', ...(r.profile ? { profile: r.profile } : {}) } },
      h(
        'div',
        { class: 'local-model-text' },
        h('strong', {}, h('span', {}, r.title), r.recommended ? h('span', { class: 'tag' }, 'Recommended') : null),
        h(
          'small',
          { class: 'muted' },
          r.detail.flatMap((d, i) => [i ? ' · ' : null, h('span', {}, d)])
        ),
        r.words ? h('small', { class: `status-badge ${r.words.tone}` }, h('span', {}, r.words.label), r.speed ? h('span', {}, r.speed) : null) : null
      ),
      ring?.el,
      r.installed ? h('span', { class: 'chip-ok' }, icon('check', 13), 'Ready') : null,
      this.action(r, busy)
    );
  }

  private action(r: Row, busy: boolean): HTMLElement | null {
    const { id } = r;
    if (r.installed && id) {
      const model = this.list.find((m) => m.id === id);
      return button({
        variant: 'secondary',
        label: 'Delete',
        onClick: async () => {
          if (!model || !(await confirmDialog(`Delete ${model.name}?`, `${downloadSize(model.sizeMb)} are freed. You can download it again.`, 'Delete'))) return;
          await call('chat_delete_local_model', { id }).catch(shown);
          void this.reload();
          void reloadModels().catch(() => undefined);
        },
      });
    }
    if (busy && id) return button({ variant: 'secondary', label: 'Cancel', onClick: () => void invoke('chat_cancel_local_model', { id }) });
    const start = r.download;
    if (!start || !id) return null;
    return button({
      variant: r.first ? 'primary' : 'secondary',
      label: 'Download',
      onClick: async () => {
        let started = false;
        await start(() => {
          started = true;
          this.progress.set(id, { done: 0, total: 0 });
          this.draw();
        }).catch(shown);
        if (started) downloadEnded(id);
      },
    });
  }

  /** A model of the catalogue. `brief` leaves out the note on what it is (the welcome's short list). */
  model(m: LocalModel, options: { brief?: boolean; recommended?: boolean; ready?: (m: LocalModel) => boolean } = {}): HTMLElement {
    const { fit } = m;
    const missing = fit?.verdict === 'notAvailable' && fit.needsGb ? `Needs about ${fit.needsGb} GB of free memory.` : null;
    return this.row({
      id: m.id,
      title: m.name,
      detail: [downloadSize(m.sizeMb), ...(options.brief ? [] : [m.note]), ...(missing ? [missing] : [])],
      words: fit ? verdictWords(fit, m.kind) : null,
      speed: showAdvanced.get() ? tokensPerSecond(fit) : null,
      recommended: options.recommended,
      first: options.brief && m.kind === 'chat',
      installed: m.installed,
      download: async (started) => {
        const ask = downloadQuestion(m.name, m.sizeMb, m.id);
        if (ask && !(await confirmDialog(ask.title, ask.body, 'Download', false))) return;
        started();
        await call('chat_download_local_model', { id: m.id });
        await reloadModels().catch(shown);
        if (!options.ready?.(m)) toast(readyNote(m));
      },
    });
  }

  /** The model of a profile on this computer. */
  profile(p: ProfileVerdict, first: boolean): HTMLElement {
    return this.row({
      id: p.modelId,
      profile: p.profile,
      title: PROFILE_LABEL[p.profile],
      detail: [verdictNote(p)],
      words: verdictWords(p),
      speed: showAdvanced.get() ? tokensPerSecond(p) : null,
      first,
      installed: p.installed,
      download: offersDownload(p) ? (started) => downloadProfileModel(p.profile, p.model, p.sizeMb, started) : null,
    });
  }
}

/** The groups of the whole list; the models people never choose by hand stay together in simple mode. */
function kinds(): { kinds: LocalModel['kind'][]; title: string }[] {
  const first: { kinds: LocalModel['kind'][]; title: string }[] = [
    { kinds: ['chat'], title: 'Chat' },
    { kinds: ['speech'], title: 'Dictation' },
  ];
  if (!showAdvanced.get()) return [...first, { kinds: ['embedding', 'reranker', 'decision'], title: 'For document search and automatic choices' }];
  return [...first, { kinds: ['embedding'], title: 'Search by meaning' }, { kinds: ['reranker'], title: 'Order of search results' }, { kinds: ['decision'], title: 'Quick decisions' }];
}

/** Every model of `list`, by what it is for, with a search. `lead` is a group shown first and open. */
function wholeList(rows: ModelRows, recommended: Set<string>, row: (m: LocalModel) => HTMLElement, lead?: string) {
  const search = h('input', { class: 'input', type: 'search', placeholder: 'Search models', 'aria-label': 'Search models' });
  const groups = h('div', {});
  const open = new Set<string>(lead ? [lead] : []);
  const draw = (list: LocalModel[]) => {
    const found = catalogueGroups(list, lead ? recommended : new Set(), search.value);
    const searching = Boolean(search.value.trim());
    const section = (title: string, models: LocalModel[]) => {
      if (!models.length) return null;
      const group = h('details', { open: searching || open.has(title) }, h('summary', {}, h('span', {}, title), ' ', h('small', { class: 'muted' }, String(models.length))), models.map(row));
      group.addEventListener('toggle', () => {
        if (searching || !group.isConnected) return;
        if (group.open) open.add(title);
        else open.delete(title);
      });
      return group;
    };
    const first = (m: LocalModel) => (recommended.has(m.id) ? 0 : 1);
    clear(
      groups,
      lead ? section(lead, found.get('recommended') ?? []) : null,
      ...kinds().map((k) =>
        section(
          k.title,
          k.kinds.flatMap((kind) => found.get(kind) ?? []).sort((a, b) => first(a) - first(b))
        )
      ),
      found.size ? null : h('p', { class: 'muted' }, 'No models found.')
    );
  };
  search.addEventListener('input', () => {
    rows.forget();
    draw(listed());
  });
  let listed: () => LocalModel[] = () => rows.list;
  return {
    search,
    groups,
    draw,
    /** Which models the search looks through, when not all of them. */
    from(list: () => LocalModel[]) {
      listed = list;
    },
  };
}

/** Pieces side by side, each its own text so each is translated whole. */
const parts = (items: string[]) =>
  h(
    'span',
    { class: 'tc-parts' },
    items.map((p) => h('span', {}, p))
  );

/** What was detected and where the models run, one click away. */
function detected(view: ThisComputer, open: boolean): HTMLDetailsElement {
  const device = deviceInUse(view);
  const hw = view.hardware;
  return h(
    'details',
    { class: 'tc-detected', open },
    h('summary', {}, 'What was detected'),
    h(
      'dl',
      {},
      h('dt', {}, 'Where it runs:'),
      h('dd', {}, h('span', {}, device ? deviceName(device) : 'Not detected'), ' ', h('span', { class: 'muted' }, howChosen(view))),
      h('dt', {}, 'Memory'),
      h('dd', {}, memoryLine(hw)),
      h('dt', {}, 'Graphics cards'),
      hw.gpus.length ? cardParts(hw).map((c) => h('dd', {}, parts(c))) : h('dd', {}, 'None detected'),
      h('dt', {}, 'Processor'),
      h('dd', {}, parts(processorParts(hw)))
    )
  );
}

// Use the same device preference and accelerator probe as the composer.
async function recommendedSpeech(models: LocalModel[]) {
  if (!models.some((m) => m.id === 'parakeet-v3-int8')) return undefined;
  const id = await invoke<string>('chat_speech_recommendation').catch(() => '');
  return models.find((m) => m.id === id);
}

/** Settings → Model: the card, drawn at once and filled when detection answers. */
export function localModelsCard(): HTMLElement {
  let view: ThisComputer | null = null;
  let dictation: string;
  let testing = false;
  const profiles = h('div', { class: 'local-profiles' }, h('small', { class: 'muted' }, 'Looking at this computer…'));
  const speed = h('div', { class: 'tc-test' });
  const facts = h('div', {});

  const draw = () => {
    if (!view) return;
    const now = view;
    rows.forget();
    const none = !now.profiles.some((p) => p.installed);
    const first = none ? (now.profiles.find((p) => offersDownload(p) && p.verdict === 'runs') ?? now.profiles.find(offersDownload)) : undefined;
    clear(profiles, ...now.profiles.map((p) => rows.profile(p, p === first)));
    clear(
      speed,
      h(
        'div',
        {},
        speedNote(now, showAdvanced.get()).map((l) => h('small', { class: 'muted' }, l))
      ),
      now.canTest || testing ? button({ variant: 'secondary', size: 'sm', label: testing ? 'Testing…' : now.test ? 'Run the test again' : 'Run the short test', disabled: testing, onClick: test }) : null
    );
    clear(facts, detected(now, facts.querySelector('details')?.open ?? false));
    whole.draw(others());
  };
  const reload = async () => {
    try {
      // In this order: the list is judged with the hardware this detection saves.
      view = await invoke<ThisComputer>('chat_this_computer');
      rows.list = await invoke<LocalModel[]>('chat_local_models');
      const hw = view.hardware;
      dictation =
        (await recommendedSpeech(rows.list))?.id ??
        speechModel(
          hw?.ramTotalMb ?? 0,
          Boolean(hw?.appleSilicon || hw?.gpus.length),
          rows.list.some((m) => m.id === 'whisper-turbo-q5')
        );
    } catch (e) {
      if (!view) clear(profiles, h('p', { class: 'error-text' }, String(e)));
      return;
    }
    draw();
  };
  const test = async () => {
    testing = true;
    draw();
    try {
      await call<ThisComputer | null>('chat_device_test', { onlyIfNeverRun: false });
      toast('The test is done.');
    } catch {
      // Already shown.
    }
    testing = false;
    await reload();
  };

  const rows = new ModelRows(draw, reload, (e) => e.id ?? view?.profiles.find((p) => p.profile === e.profile)?.modelId);
  /** The models not above: a profile's own is there, unless this computer cannot run it well. */
  const others = () => rows.list.filter((m) => !view?.profiles.some((p) => p.modelId === m.id && (p.installed || offersDownload(p))));
  const whole = wholeList(rows, new Set(), (m) => rows.model(m, { recommended: m.id === dictation }));
  whole.from(others);
  rows.el.append(profiles, speed, facts, h('details', { class: 'local-models-all' }, h('summary', {}, 'See all models'), whole.search, whole.groups));
  void reload();
  return card(h('h3', {}, 'Models on this computer'), h('p', { class: 'muted' }, 'They work without internet, and what you write to them never leaves this computer. Each is downloaded once, from Hugging Face.'), rows.el);
}

/** The welcome's list: the best chat and dictation models for this computer, then all of them. */
export async function welcomeModels(): Promise<HTMLElement> {
  let all = false;
  let best: LocalModel[] = [];
  const picks = new Set<string>();
  const draw = () => {
    rows.forget();
    whole.search.hidden = !all;
    if (all) {
      clear(rows.el, whole.search, whole.groups);
      whole.draw(rows.list);
      return;
    }
    clear(
      rows.el,
      whole.search,
      ...best.flatMap((m) => [h('h4', {}, m.kind === 'chat' ? 'Chat' : 'Dictation'), model(m, true)]),
      best.some((m) => m.kind === 'chat') ? null : h('p', { class: 'muted' }, 'No chat recommendation for this computer.'),
      button({
        variant: 'link',
        label: 'See all',
        onClick: () => {
          all = true;
          draw();
        },
      })
    );
  };
  const reload = async () => {
    rows.list = await invoke<LocalModel[]>('chat_local_models').catch(() => []);
    best = recommendations(rows.list, await recommendedSpeech(rows.list));
    draw();
  };
  const rows = new ModelRows(draw, reload);
  /** A chat model downloaded here is the one the first chat uses. */
  const ready = (m: LocalModel) => {
    if (!rows.el.isConnected || m.kind !== 'chat') return false;
    pickModel(['local', m.id].join('/'), null);
    toast(`${m.name} is ready.`);
    return true;
  };
  const model = (m: LocalModel, brief = false) => rows.model(m, { brief, ready });
  const whole = wholeList(rows, picks, (m) => model(m), 'Recommended');
  await reload();
  for (const m of best) picks.add(m.id);
  return rows.el;
}
