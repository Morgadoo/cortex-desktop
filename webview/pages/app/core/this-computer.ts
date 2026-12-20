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

/** The word next to each profile, and the tone the screen gives it. */
export const VERDICT: Record<Verdict, { label: string; tone: 'ok' | 'slow' | 'maybe' | 'no' }> = {
  runs: { label: 'Runs well', tone: 'ok' },
  slower: { label: 'Runs, more slowly', tone: 'slow' },
  fits: { label: 'Should run', tone: 'maybe' },
  notAvailable: { label: 'Not available on this computer', tone: 'no' },
};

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

/** What the last test found, or why there is none, in whole sentences. */
export function testLines(view: ThisComputer): string[] {
  const t = view.test;
  if (!t) return [view.canTest ? 'Run the short test to see how fast models run here.' : 'Download a model below to run the short test.'];
  const m = t.measured.find((x) => x.deviceId === view.inUse) ?? t.measured[0];
  const model = t.model.split('/').slice(1).join('/') || t.model;
  const lines = [m ? `Tested with ${model} on ${m.deviceName}: ${Math.round(m.tokensPerSecond)} tokens a second.` : `Tested with ${model}.`];
  if (view.testOutdated) lines.push('The device or its driver changed since; run the test again.');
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
    return 'Until Decider Flash is ready, the local chat model decides. You can download it under Built-in models → Decisor.';
  }
  if (view.decisor === 'laya') {
    return 'Laya is not downloaded yet. Download it in Built-in models, under Decisor; until then the local chat model decides.';
  }
  if (view.decisor === 'vectors') {
    return 'Harrier is not downloaded yet. Download it in Built-in models, under Embeddings; until then the local chat model decides.';
  }
  return null;
}
