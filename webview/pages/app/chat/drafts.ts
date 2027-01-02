/** Unsent text and attachments by conversation, kept on this device. */
import { json } from '../core/prefs';
import { temporaryByDefault } from '../core/state';
import type { Attachment } from './composer/composer';

/** Unsent attachments by conversation, for this session. */
export const draftAttachments = new Map<string, Attachment[]>();

export function draftKey(conversationId: string | null, agentId?: string | null, projectId?: string | null, code = false): string {
  if (conversationId) return conversationId;
  if (agentId) return `agent:${agentId}`;
  if (code) return 'home:code';
  return projectId ? `project:${projectId}` : 'home';
}

/** A drop can target the last attached composer, even while another page covers it. */
export function stageFiles(agentId: string, files: Attachment[], active: { draftKey: string; attachments: Attachment[] }) {
  const key = draftKey(null, agentId);
  if (key === active.draftKey) active.attachments.push(...files);
  else draftAttachments.set(key, [...(draftAttachments.get(key) ?? []), ...files]);
}

export async function prepareFiles(files: Attachment[], read: (file: File) => Promise<Attachment[]>, current: () => boolean) {
  const snapshot = files.slice();
  const ready: Attachment[] = [];
  for (const item of snapshot) {
    if (!current() || !files.includes(item)) return null;
    const parts = item.pending ? await read(item.pending) : [item];
    if (!parts.length) return null;
    ready.push(...parts);
  }
  return current() && snapshot.length === files.length && snapshot.every((item, i) => files[i] === item) ? ready : null;
}

/** Chats kept out of the history: what is written in one stays in memory, never on disk. */
export const temporaryChats = new Set<string>();

/** The next new conversation is temporary: kept out of the history and deleted on restart. */
export let temporaryNext = temporaryByDefault();
export function setTemporaryNext(on: boolean) {
  temporaryNext = on;
}

/** Whether what is typed under `key` belongs to a temporary chat, one not sent yet included. */
function inMemory(key: string): boolean {
  return temporaryChats.has(key) || (temporaryNext && /^(home$|home:|agent:|project:)/.test(key));
}

/** Unsent text by conversation (`home` for a new chat), kept on this device. */
const draftsPref = json<Record<string, string>>('cortex.drafts', () => ({}));
/** The same for temporary chats, for this session. */
const temporaryDrafts = new Map<string, string>();

export function drafts(): Record<string, string> {
  return { ...draftsPref.get(), ...Object.fromEntries(temporaryDrafts) };
}

/**
 * The boxes, by draft, whose text did not all come from the person: a link's, an example, a model's.
 * However it is changed, it does not count as their words (`turn/engine/earlier.rs`) until the box
 * was empty. Kept with the drafts, so that it holds after a restart.
 */
const givenPref = json<string[]>('cortex.givenDrafts', () => []);
const given = new Set<string>();
export const isGiven = (key: string): boolean => given.has(key) || givenPref.get().includes(key);

/** Puts a text in the box that the person did not write. */
export function give(box: { draftKey: string; setText(text: string): void }, text: string) {
  box.setText(text);
  saveDraft(box.draftKey, text, true);
}

/** What the person wrote while a turn ran, and waits. After a restart nobody knows who wrote it. */
const typedWhileWaiting = new Set<string>();
export const rememberTyped = (text: string) => typedWhileWaiting.add(text);
export const wasTyped = (text: string): boolean => typedWhileWaiting.has(text);

export function saveDraft(conversationId: string | null, text: string, byOthers = false) {
  const key = conversationId ?? 'home';
  const marked = !!text.trim() && (byOthers || isGiven(key));
  if (marked) given.add(key);
  else given.delete(key);
  // In one place only: a new chat can become temporary, or stop being it, with text in the box.
  const memory = inMemory(key);
  if (memory && text.trim()) temporaryDrafts.set(key, text);
  else temporaryDrafts.delete(key);
  try {
    const all = draftsPref.get();
    if (!memory && text.trim()) all[key] = text;
    else delete all[key];
    // A few dozen drafts at most; the oldest go first.
    const keys = Object.keys(all);
    for (const k of keys.slice(0, Math.max(0, keys.length - 50))) delete all[k];
    givenPref.set([...givenPref.get().filter((k) => k !== key), ...(marked ? [key] : [])].filter((k) => k in all));
    draftsPref.set(all);
  } catch {
    // Drafts are a convenience.
  }
}

let saving: ReturnType<typeof setTimeout> | undefined;

/** Saves what is typed within half a second, so closing Cortex does not lose it. */
export function saveDraftSoon(active: { draftKey: string; textarea: { value: string } }) {
  saving ??= setTimeout(() => {
    saving = undefined;
    saveDraft(active.draftKey, active.textarea.value);
  }, 400);
}

/** Empties the box of `key`. The box still shows the chat being left until the page changes, and
 * what is typed there stays with that chat. */
export function clearDraft(key: string, active: { draftKey: string; setText(text: string): void }) {
  if (active.draftKey === key) active.setText('');
  saveDraft(key, '');
}

/** A failed first send may already have moved the shared composer to a
 * provisional chat. Preserve any typing there and in the original draft. */
export function recoverDraft(key: string, text: string, files: Attachment[], active: { draftKey: string; textarea: { value: string }; attachments: Attachment[] }, provisional?: string, byOthers = false) {
  const mixed = byOthers || (!!provisional && isGiven(provisional));
  const attached = active.draftKey === key;
  const target = attached ? active.attachments : (draftAttachments.get(key) ?? []);
  const existing = attached ? active.textarea.value : drafts()[key];
  let later: string | undefined;
  if (provisional && provisional !== key) {
    if (active.draftKey === provisional) {
      later = active.textarea.value;
      active.textarea.value = '';
      target.unshift(...active.attachments);
      active.attachments = [];
    } else {
      later = drafts()[provisional];
      target.unshift(...(draftAttachments.get(provisional) ?? []));
      draftAttachments.delete(provisional);
    }
    saveDraft(provisional, '');
  }
  target.unshift(...files);
  const restored = [text, later, existing].filter(Boolean).join('\n');
  if (attached) active.textarea.value = restored;
  else draftAttachments.set(key, target);
  saveDraft(key, restored, mixed);
}
