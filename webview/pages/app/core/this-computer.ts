/**
 * The screen "Este computador consegue correr" as words (report 05 §6.2, roadmap R5.3): what
 * each profile can run here, where models run, and what was detected. The backend detects and
 * judges (`local_models/device.rs`); this only phrases its view, so it is tested without a window.
 * Whatever no source could tell reads "Not detected".
 */
import type { DecisorModel, Device, Hardware, HereModel, ProfileVerdict, ThisComputer, Verdict } from './generated/ipc';
import { fileSize, memorySize } from './format';
import { plural } from './plural';

export const NOT_DETECTED = 'Not detected';

/** What the backend judged of a model here (`fit::judge`), for a profile's and for any other. */
export interface Judged {
  verdict: Verdict;
  measured: boolean;
  needsGb: number | null;
  tokensPerSecond: number | null;
}

/**
 * How a model does here, in words, with the tone of its badge: nothing failed when a model is too
 * large, so it is not red. Never a plain "Fast": beside the
 * profile of that name it would read as the profile again.
 */
export function verdictWords(v: Pick<Judged, 'verdict' | 'needsGb'>, kind = 'chat'): { label: string; tone: 'ok' | 'warn' | 'tone-neutral' } {
  switch (v.verdict) {
    case 'runs':
      return { label: kind === 'speech' ? 'Runs well' : 'Answers fast', tone: 'ok' };
    case 'slower':
      return { label: 'Slow on this computer', tone: 'warn' };
    case 'notAvailable':
      return { label: v.needsGb ? 'Does not fit on this computer' : 'Too slow on this computer', tone: 'tone-neutral' };
  }
}

/** The speed in numbers (advanced options), "≈" unless it was measured; null when there is none. */
export function tokensPerSecond(v: Judged | null | undefined): string | null {
  if (!v?.tokensPerSecond) return null;
  const n = Math.max(1, Math.round(v.tokensPerSecond));
  return v.measured ? `${n} tokens/s` : `≈ ${n} tokens/s`;
}

/** A download size, given in MB (10⁶ bytes) as the catalogue lists it. */
export function downloadSize(mb: number): string {
  return fileSize(mb * 1_000_000);
}

/** The line under a profile: which model and its download, and why it is not available. */
export function verdictNote(v: ProfileVerdict): string {
  if (v.verdict !== 'notAvailable') return `${v.model} · ${downloadSize(v.sizeMb)}`;
  return v.needsGb ? `${v.model} needs about ${v.needsGb} GB of free memory. With Private off, this profile uses the cloud.` : `${v.model} is too slow here. With Private off, this profile uses the cloud.`;
}

/** A device as the screen names it. */
export function deviceName(d: Device): string {
  switch (d.kind) {
    case 'dedicatedGpu':
      return `Graphics card: ${d.name}`;
    case 'integratedGpu':
      return `Integrated graphics: ${d.name}`;
    case 'appleGpu':
      return `Apple Silicon: ${d.name}`;
    case 'processor':
      return `Processor: ${d.name}`;
  }
}

export function deviceInUse(view: ThisComputer): Device | undefined {
  return view.devices.find((d) => d.id === view.inUse);
}

/** How the device in use was chosen. */
export function howChosen(view: ThisComputer): string {
  return view.manual ? '(chosen by you)' : '(chosen automatically)';
}

export function memoryLine(hw: Hardware): string {
  if (hw.ramTotalMb == null) return NOT_DETECTED;
  return hw.ramFreeMb == null ? memorySize(hw.ramTotalMb) : `${memorySize(hw.ramTotalMb)}, ${memorySize(hw.ramFreeMb)} free`;
}

/**
 * Each graphics card as separate pieces (name, memory, driver), drawn side by side: each piece
 * is a whole phrase the translation layer knows.
 */
export function cardParts(hw: Hardware): string[][] {
  return hw.gpus.map((g) => [g.name, g.kind === 'integrated' ? 'Shares the system memory' : g.vramMb == null ? 'Memory not detected' : `${memorySize(g.vramMb)} of its own memory`, g.driver ? `Driver ${g.driver}` : 'Driver not detected']);
}

/** The processor as pieces: name, threads, instruction sets. */
export function processorParts(hw: Hardware): string[] {
  const parts = [hw.cpu.name ?? NOT_DETECTED];
  if (hw.cpu.threads != null) parts.push(plural(hw.cpu.threads, { one: '{0} thread', other: '{0} threads' }));
  if (hw.cpu.features.length) parts.push(hw.cpu.features.map((f) => f.toUpperCase().replace('_', '-')).join(', '));
  return parts;
}

/**
 * Where the verdicts come from, once for the whole list: an estimate can be wrong by a factor of
 * two, so it says it is one. What the last test found, in numbers, is for advanced options.
 */
export function speedNote(view: ThisComputer, advanced: boolean): string[] {
  const t = view.test;
  const lines = [
    view.profiles.some((p) => p.measured)
      ? 'Measured with a short test on this computer.'
      : view.canTest
        ? 'These speeds are an estimate from your hardware. A short test measures them.'
        : 'These speeds are an estimate from your hardware. Download a model to be able to measure them.',
  ];
  if (view.testOutdated) lines.push('The device or its driver changed since; run the test again.');
  if (advanced) lines.push('Tokens a second (tokens/s) is how fast a model writes. A token is a short piece of text, often part of a word.');
  if (advanced && t) {
    const m = t.measured.find((x) => x.deviceId === view.inUse) ?? t.measured[0];
    const model = t.model.split('/').slice(1).join('/') || t.model;
    lines.push(m ? `Tested with ${model} on ${m.deviceName}: ${Math.round(m.tokensPerSecond)} tokens a second.` : `Tested with ${model}.`);
  }
  return lines;
}

/** The choices of the advanced setting: "Automatic", then each device of the chain. */
export function deviceOptions(view: ThisComputer): { value: string; label: string }[] {
  return [{ value: '', label: 'Automatic' }, ...view.devices.map((d) => ({ value: d.id, label: deviceName(d) }))];
}

/**
 * Whether the screen offers to download a profile's model (R5.4): the hardware table gives the
 * profile a model here, it is not downloaded yet, and it fits.
 */
export function offersDownload(v: ProfileVerdict): boolean {
  return Boolean(v.modelId) && !v.installed && v.verdict !== 'notAvailable';
}

/** Above this, the window asks before downloading (report 05 §7.2). */
export const ASK_ABOVE_MB = 5_000;

/** The question before a large download, or null when the download starts at once. */
export function downloadQuestion(name: string, sizeMb: number, id?: string): { title: string; body: string } | null {
  if (id !== 'decider-flash-v1.3' && sizeMb <= ASK_ABOVE_MB) return null;
  return { title: `Download ${name}?`, body: `It takes ${downloadSize(sizeMb)}. It is downloaded once from Hugging Face and then works offline.` };
}

/** The choices of the advanced setting for one profile: the recommended model, then the others. */
export function modelChoices(v: ProfileVerdict): { value: string; label: string }[] {
  return v.options.map((o, i) => ({ value: i === 0 ? '' : o.id, label: i === 0 ? `Recommended: ${o.name} (${downloadSize(o.sizeMb)})` : `${o.name} (${downloadSize(o.sizeMb)})` }));
}

/** The model menu's offers with Privado on: each profile whose model here fits and is not downloaded. */
export function privateOffers(here: HereModel[]): HereModel[] {
  return here.filter((m) => m.id && !m.installed && m.fits);
}

/** The model menu's line for one offer, whole for each profile so each is translated whole. */
export function offerLabel(m: HereModel): string {
  const name = m.name ?? '';
  const size = downloadSize(m.sizeMb);
  switch (m.profile) {
    case 'fast':
      return `Download ${name} for Fast (${size})`;
    case 'balanced':
      return `Download ${name} for Balanced, with image reading (${size})`;
    case 'smart':
      return `Download ${name} for Smart (${size})`;
  }
}

/**
 * The choices of "Modelo do Decisor" (R5.11), the lightweight default first.
 * "Fast (vectors)" (R5.13) answers the routing questions from harrier's vectors first.
 */
export const DECISOR_CHOICES: { value: DecisorModel; label: string }[] = [
  { value: 'generative', label: 'The local chat model (recommended)' },
  { value: 'vectors', label: 'Fast (vectors): routing from the search model, the chat model for the rest' },
  { value: 'laya', label: 'Laya (faster, less accurate)' },
  { value: 'flash', label: 'Decider Flash v1.3 (3.8 GB): got 57 out of 68 cases right in tests' },
  { value: 'off', label: 'Off' },
];

/** What the Decisor card adds under its choice: where to get the model it needs while it is missing. */
export function decisorNote(view: Pick<ThisComputer, 'decisor' | 'decisorInstalled'>): string | null {
  if (view.decisorInstalled) return null;
  if (view.decisor === 'flash') {
    return 'Until Decider Flash is ready, the local chat model decides. You can download it in Models on this computer, under See all models → Quick decisions.';
  }
  if (view.decisor === 'laya') {
    return 'Laya is not downloaded yet. Download it in Models on this computer, under See all models → Quick decisions; until then the local chat model decides.';
  }
  if (view.decisor === 'vectors') {
    return 'Harrier is not downloaded yet. Download it in Models on this computer, under See all models → Search by meaning; until then the local chat model decides.';
  }
  return null;
}
