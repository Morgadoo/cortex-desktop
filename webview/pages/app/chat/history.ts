/** What the composer learns from use: earlier messages, which the program keeps, and skill counts on this device. */
import { callQuiet, invoke, reported } from '../core/call';
import { json, textPref } from '../core/prefs';
import type { Attachment } from './composer/composer';

/** Where an earlier Cortex kept the messages, readable by who opens this window's storage. */
const old = textPref('cortex.promptHistory');
const SKILL_USE_KEY = 'cortex.skillUses';

function readStored<T>(key: string, fallback: T): T {
  return json<T>(key, () => fallback).get();
}

function writeStored(key: string, value: unknown) {
  // Storage can be unavailable; history is a convenience.
  json<unknown>(key, () => null).set(value);
}

/** As last read from the program. */
let saved: string[] = [];
/** Sent and not saved yet, each with its chat, oldest first: it waits here, never in storage, while the program cannot write. */
let waiting: [text: string, chat: string][] = [];
/** One at a time, so that an earlier answer never replaces a later one. */
let work: Promise<void> = Promise.resolve();

const oldPrompts = (): string[] => [readStored<unknown>('cortex.promptHistory', [])].flat().filter((p): p is string => typeof p === 'string');

/** Earlier messages, newest first. */
export function promptHistory(): string[] {
  return [...new Set([...waiting.map(([text]) => text).reverse(), ...saved, ...oldPrompts()])];
}

/** Saves what waits and reads the history again: another window, or a deleted chat, can have changed it. */
export const refreshHistory = () => (work = work.then(save));

async function save() {
  const [sent, before] = [waiting, old.get()];
  const list = await invoke<string[]>('chat_typed', { sent, old: before === null ? [] : oldPrompts() }).catch(() => null);
  if (!list) return; // Tried again the next time.
  waiting = waiting.filter((w) => !sent.includes(w));
  // The program has it on the disk now.
  if (before !== null && old.get() === before) old.set(null);
  saved = list;
}

export function rememberPrompt(text: string, chat: string) {
  waiting = [...waiting, [text, chat]];
  return refreshHistory();
}

export async function clearHistory() {
  await work;
  await reported(invoke('chat_clear_typed'));
  [saved, waiting] = [[], []];
  old.set(null);
}

/** Keeps the files attached to a sent message for the "+" menu. */
export function rememberFiles(files: Attachment[]) {
  const recent = files.filter((a) => a.file).map((a) => ({ name: a.name, text: a.text, image: a.image, usedAt: new Date().toISOString() }));
  if (recent.length) void callQuiet('chat_remember_files', { files: recent });
}

export function skillUses(): Record<string, number> {
  return readStored<Record<string, number>>(SKILL_USE_KEY, {});
}

export function countSkillUse(name: string) {
  const uses = skillUses();
  uses[name] = (uses[name] ?? 0) + 1;
  writeStored(SKILL_USE_KEY, uses);
}
