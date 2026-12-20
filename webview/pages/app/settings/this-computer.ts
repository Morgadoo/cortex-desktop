/**
 * "Este computador consegue correr" (report 05 §6.2, roadmap R5.3): at the top of Built-in
 * models, what each profile can run here, where the models run and what was detected, with the
 * short startup test; and the advanced setting that chooses the device by hand. The words come
 * from `core/this-computer.ts`; the backend detects and judges.
 */
import { listen } from '../../../shared/tauri';
import { downloadEnded, downloadRing } from '../ui/download-ring';
import type { LocalModel } from './models';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { confirmDialog, toast } from '../ui/overlay';
import { button, card } from '../ui/ui';
import { call, invoke, shown } from '../core/call';
import type { DecisorModel, Profile, ProfileVerdict, ThisComputer } from '../core/generated/ipc';
import { reloadModels } from '../core/models';
import { PROFILE_LABEL, PROFILES } from '../core/profiles';
import { cardParts, DECISOR_CHOICES, decisorNote, deviceInUse, deviceName, deviceOptions, downloadQuestion, howChosen, memoryLine, modelChoices, offersDownload, processorParts, testLines, VERDICT, verdictNote } from '../core/this-computer';

const TONE_ICON = { ok: 'check', slow: 'check', maybe: 'check', no: 'close' } as const;

/** Pieces side by side, each its own text so each is translated whole. */
const parts = (items: string[]) =>
  h(
    'span',
    { class: 'tc-parts' },
    items.map((p) => h('span', {}, p))
  );

/** Downloads under way on this screen, with their progress in percent. */
const downloading = new Map<Profile, number>();

/**
 * Downloads the model the hardware table gives `profile` here (with its projector for
 * Equilibrado), asking first above 5 GB. Resolves when done; `false` when the person said no.
 */
export async function downloadProfileModel(profile: Profile, name: string, sizeMb: number): Promise<boolean> {
  const ask = downloadQuestion(name, sizeMb);
  if (ask && !(await confirmDialog(ask.title, ask.body, 'Download', false))) return false;
  downloading.set(profile, 0);
  try {
    await call<string>('chat_download_profile_model', { profile });
    toast(`${name} is ready.`);
    void reloadModels().catch(() => undefined);
    return true;
  } finally {
    downloading.delete(profile);
  }
}

/** The Download button, or the progress, of one profile's model. */
function downloadAction(p: ProfileVerdict, redraw: () => void) {
  if (p.installed) return h('span', { class: 'chip-ok' }, icon('check', 13), 'Ready');
  if (!offersDownload(p)) return null;
  const pct = downloading.get(p.profile);
  if (pct !== undefined) return h('small', { class: 'muted tc-progress', dataset: { progress: p.profile } }, `Downloading… ${pct}%`);
  return button({
    variant: 'secondary',
    label: 'Download',
    onClick: async () => {
      const started = downloadProfileModel(p.profile, p.model, p.sizeMb).catch(shown);
      redraw();
      await started;
      redraw();
    },
  });
}

/**
 * `compact` (the welcome, U1-03): only the profiles this computer can run, with their Download,
 * and none of the test or the detected hardware.
 */
function draw(body: HTMLElement, view: ThisComputer, rerun: () => void, running: boolean, redraw: () => void, compact = false) {
  const device = deviceInUse(view);
  const hw = view.hardware;
  clear(
    body,
    h(
      'div',
      { class: 'tc-profiles' },
      view.profiles
        .filter((p) => !compact || p.verdict !== 'notAvailable')
        .map((p) => {
          const v = VERDICT[p.verdict];
          return h(
            'div',
            { class: `tc-profile tc-${v.tone}`, dataset: { profile: p.profile } },
            h('strong', {}, PROFILE_LABEL[p.profile]),
            h('span', { class: 'tc-verdict' }, icon(TONE_ICON[v.tone], 14), h('span', {}, v.label)),
            h('small', { class: 'muted' }, verdictNote(p)),
            downloadAction(p, redraw)
          );
        })
    ),
    compact ? null : h('p', { class: 'tc-where' }, h('span', {}, 'Where it runs:'), ' ', h('strong', {}, device ? deviceName(device) : 'Not detected'), ' ', h('span', { class: 'muted' }, howChosen(view))),
    compact
      ? null
      : h(
          'div',
          { class: 'tc-test' },
          h(
            'div',
            {},
            testLines(view).map((l) => h('small', { class: 'muted' }, l))
          ),
          button({ variant: 'secondary', label: running ? 'Testing…' : view.test ? 'Run the test again' : 'Run the short test', disabled: running || !view.canTest, onClick: rerun })
        ),
    compact
      ? null
      : h(
          'details',
          { class: 'tc-detected' },
          h('summary', {}, 'What was detected'),
          h(
            'dl',
            {},
            h('dt', {}, 'Memory'),
            h('dd', {}, memoryLine(hw)),
            h('dt', {}, 'Graphics cards'),
            hw.gpus.length ? cardParts(hw).map((c) => h('dd', {}, parts(c))) : h('dd', {}, 'None detected'),
            h('dt', {}, 'Processor'),
            h('dd', {}, parts(processorParts(hw)))
          )
        )
  );
}

/** The screen: drawn at once with a placeholder, filled when detection answers. */
export async function thisComputerCard({ compact = false, initial }: { compact?: boolean; initial?: Promise<ThisComputer> } = {}): Promise<HTMLElement> {
  const body = h('div', { class: 'this-computer' }, h('small', { class: 'muted' }, 'Looking at this computer…'));
  let view: ThisComputer | null = null;
  // After a download the view is read again, so the row says "Ready".
  const redraw = () => {
    if (view) draw(body, view, rerun, false, redraw, compact);
    void invoke<ThisComputer>('chat_this_computer').then((v) => {
      view = v;
      draw(body, v, rerun, false, redraw, compact);
    }, shown);
  };
  const rerun = async () => {
    if (!view) return;
    draw(body, view, rerun, true, redraw);
    try {
      view = (await call<ThisComputer | null>('chat_device_test', { onlyIfNeverRun: false })) ?? view;
      toast('The test is done.');
    } catch {
      // Already shown.
    }
    draw(body, view, rerun, false, redraw);
  };
  void listen<{ profile?: Profile; done: number; total: number }>('local-model-progress', (e) => {
    if (!e.profile || !downloading.has(e.profile)) return;
    const pct = e.total ? Math.floor((e.done / e.total) * 100) : 0;
    downloading.set(e.profile, pct);
    const line = body.querySelector<HTMLElement>(`[data-progress="${e.profile}"]`);
    if (line) line.textContent = `Downloading… ${pct}%`;
  });
  void (initial ?? invoke<ThisComputer>('chat_this_computer')).then(
    (v) => {
      view = v;
      draw(body, v, rerun, false, redraw, compact);
    },
    (e) => clear(body, h('p', { class: 'error-text' }, String(e)))
  );
  return card(h('h3', {}, 'This computer can run'), body);
}

/** Advanced: the device for the built-in models, "Automatic" by default. */
export async function localDeviceCard(): Promise<HTMLElement> {
  const view = await invoke<ThisComputer>('chat_this_computer');
  const select = h(
    'select',
    { class: 'input select-sm', 'aria-label': 'Device for local models' },
    deviceOptions(view).map((o) => h('option', { value: o.value, selected: (view.manual ?? '') === o.value }, o.label))
  );
  select.addEventListener('change', () => {
    void call<ThisComputer>('chat_set_local_device', { id: select.value || null }).then(() => toast('Saved. The next built-in model starts there.'), shown);
  });
  return card(
    h('h3', {}, 'Device for local models'),
    h('p', { class: 'muted' }, 'Where the built-in models run. Automatic takes a graphics card when there is one, integrated graphics only when the short test shows they are faster, and the processor otherwise.'),
    select
  );
}

/** Only an explicit change to Flash can start this download. */
async function prepareFlash(line: HTMLElement): Promise<boolean> {
  const id = 'decider-flash-v1.3';
  const model = (await invoke<LocalModel[]>('chat_local_models')).find((m) => m.id === id);
  if (!model || model.downloading) return false;
  if (model.installed) return true;
  const ask = downloadQuestion(model.name, model.sizeMb);
  if (ask && !(await confirmDialog(ask.title, ask.body, 'Download', false))) return false;
  const ring = downloadRing(model.name);
  const stop = await listen<{ id: string; done: number; total: number }>('local-model-progress', (e) => {
    if (e.id === id) ring.update(e.done, e.total);
  });
  line.hidden = false;
  clear(line, ring.el);
  try {
    await call('chat_download_local_model', { id });
    return true;
  } finally {
    stop();
    downloadEnded(id);
  }
}

/** Advanced: the local chat model is the default. */
export async function decisorModelCard(): Promise<HTMLElement> {
  let view = await invoke<ThisComputer>('chat_this_computer');
  const select = h(
    'select',
    { class: 'input select-sm', 'aria-label': 'Decisor model' },
    DECISOR_CHOICES.map((c) => h('option', { value: c.value, selected: view.decisor === c.value }, c.label))
  );
  const line = h('p', { class: 'muted small', dataset: { decisorMissing: '' } });
  const showNote = (v: ThisComputer) => {
    const note = decisorNote(v);
    line.textContent = note ?? '';
    line.hidden = !note;
  };
  showNote(view);
  select.addEventListener('change', async () => {
    const choice = select.value as DecisorModel;
    select.disabled = true;
    try {
      if (choice === 'flash' && !(await prepareFlash(line))) return;
      view = await call<ThisComputer>('chat_set_decisor_model', { choice });
      toast('Saved. The next decision uses it.');
    } catch (error) {
      shown(error);
    } finally {
      select.value = view.decisor;
      select.disabled = false;
      showNote(view);
    }
  });
  return card(h('h3', {}, 'Decisor model'), h('p', { class: 'muted' }, 'The small model that picks the profile in Automatic, checks for personal data and judges the risk of an action. It always runs on this computer.'), select, line);
}

/**
 * Advanced (R5.4): where the hardware table names more than one model for a profile here, the
 * recommended one unless another is chosen. Kept per computer, like the device.
 */
export async function localModelChoiceCard(): Promise<HTMLElement> {
  const view = await invoke<ThisComputer>('chat_this_computer');
  const rows = PROFILES.map((profile) => {
    const v = view.profiles.find((p) => p.profile === profile);
    const choices = v ? modelChoices(v) : [];
    if (!v || choices.length < 2) {
      const only = v?.modelId ? v.model : 'Not available on this computer';
      return h('div', { class: 'tc-choice' }, h('strong', {}, PROFILE_LABEL[profile]), h('span', { class: 'muted' }, only));
    }
    const current = v.options.findIndex((o) => o.id === v.modelId) > 0 ? (v.modelId ?? '') : '';
    const select = h(
      'select',
      { class: 'input select-sm', 'aria-label': PROFILE_LABEL[profile] },
      choices.map((c) => h('option', { value: c.value, selected: c.value === current }, c.label))
    );
    select.addEventListener('change', () => {
      void call<ThisComputer>('chat_set_profile_model', { profile, id: select.value || null }).then(() => toast('Saved. Download the model on This computer can run, above Built-in models.'), shown);
    });
    return h('label', { class: 'tc-choice' }, h('strong', {}, PROFILE_LABEL[profile]), select);
  });
  return card(
    h('h3', {}, 'Local model for each profile'),
    h('p', { class: 'muted' }, 'With Private on, each profile uses the model this computer suits best. Where there is another good choice for this computer, you can pick it here.'),
    h('div', { class: 'tc-choices' }, rows)
  );
}
