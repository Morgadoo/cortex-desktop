/**
 * What this computer runs its models with (report 05 §6.2, roadmap R5.3 and R5.4): the download of a
 * profile's model, asked for from several places, and the advanced settings that choose by hand the
 * device, the Decisor's model and each profile's. The list itself is in `local-models.ts`; the words
 * come from `core/this-computer.ts`; the backend detects and judges.
 */
import { listen } from '../../../shared/tauri';
import { downloadEnded, downloadRing } from '../ui/download-ring';
import type { LocalModel } from './local-models';
import { clear, h } from '../ui/h';
import { confirmDialog, toast } from '../ui/overlay';
import { card } from '../ui/ui';
import { call, invoke, shown } from '../core/call';
import type { DecisorModel, Profile, ThisComputer } from '../core/generated/ipc';
import { reloadModels } from '../core/models';
import { PROFILE_LABEL, PROFILES } from '../core/profiles';
import { DECISOR_CHOICES, decisorNote, deviceOptions, downloadQuestion, modelChoices } from '../core/this-computer';

/**
 * Downloads the model the hardware table gives `profile` here (with its projector for
 * Equilibrado), asking first above 5 GB. Resolves when done; `false` when the person said no. `started` is called
 * when the download begins.
 */
export async function downloadProfileModel(profile: Profile, name: string, sizeMb: number, started?: () => void): Promise<boolean> {
  const ask = downloadQuestion(name, sizeMb);
  if (ask && !(await confirmDialog(ask.title, ask.body, 'Download', false))) return false;
  started?.();
  await call<string>('chat_download_profile_model', { profile });
  toast(`${name} is ready.`);
  void reloadModels().catch(() => undefined);
  return true;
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
  const model = (await call<LocalModel[]>('chat_local_models')).find((m) => m.id === id);
  if (!model || model.downloading) return false;
  if (model.installed) return true;
  const ask = downloadQuestion(model.name, model.sizeMb, id);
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
    { class: 'input select-sm', 'aria-label': 'Model for quick decisions' },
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
    } catch {
      shown();
    } finally {
      select.value = view.decisor;
      select.disabled = false;
      showNote(view);
    }
  });
  return card(
    h('h3', {}, 'Model for quick decisions'),
    h('p', { class: 'muted' }, 'The small model that picks the profile in Adaptive, checks for personal data and judges the risk of an action (the Decisor). It always runs on this computer.'),
    select,
    line
  );
}

/**
 * Advanced (R5.4): where the hardware table names more than one model for a profile here, the
 * recommended one unless another is chosen. Kept per computer, like the device.
 */
export async function localModelChoices(): Promise<HTMLElement> {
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
      void call<ThisComputer>('chat_set_profile_model', { profile, id: select.value || null }).then(() => toast('Saved. Download it above, in Models on this computer.'), shown);
    });
    return h('label', { class: 'tc-choice' }, h('strong', {}, PROFILE_LABEL[profile]), select);
  });
  // Its place in the card of the profiles, for the search and links.
  const box = h('div', { class: 'tc-choices' }, h('p', { class: 'muted' }, 'With Private on, each profile uses the model this computer suits best. Where there is another good choice for this computer, you can pick it here.'), rows);
  box.dataset.setting = 'local-model-per-profile';
  return box;
}
