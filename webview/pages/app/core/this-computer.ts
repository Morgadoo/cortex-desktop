/**
 * The screen "Este computador consegue correr" as words (report 05 §6.2, roadmap R5.3): what
 * each profile can run here, where models run, and what was detected. The backend detects and
 * judges (`local_models/device.rs`); this only phrases its view, so it is tested without a window.
 * Whatever no source could tell reads "Not detected".
 */
import type { Device, Hardware, ProfileVerdict, ThisComputer, Verdict } from './generated/ipc';
import { memorySize } from './format';
import { plural } from './plural';

export const NOT_DETECTED = 'Not detected';

/** The word next to each profile, and the tone the screen gives it. */
export const VERDICT: Record<Verdict, { label: string; tone: 'ok' | 'slow' | 'maybe' | 'no' }> = {
  runs: { label: 'Runs well', tone: 'ok' },
  slower: { label: 'Runs, more slowly', tone: 'slow' },
  fits: { label: 'Should run', tone: 'maybe' },
  notAvailable: { label: 'Not available on this computer', tone: 'no' },
};

/** The line under a profile: which model, and why it is not available. */
export function verdictNote(v: ProfileVerdict): string {
  if (v.verdict !== 'notAvailable') return v.model;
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
