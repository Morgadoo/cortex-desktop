/** Unsent text and attachments by conversation, kept on this device. */
import { json } from '../core/prefs';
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

/** Unsent text by conversation (`home` for a new chat), kept on this device. */
const draftsPref = json<Record<string, string>>('cortex.drafts', () => ({}));
/** The same for temporary chats, for this session. */
const temporaryDrafts = new Map<string, string>();

export function drafts(): Record<string, string> {
  return { ...draftsPref.get(), ...Object.fromEntries(temporaryDrafts) };
}

export function saveDraft(conversationId: string | null, text: string) {
  const key = conversationId ?? 'home';
  if (temporaryChats.has(key)) {
    if (text.trim()) temporaryDrafts.set(key, text);
    else temporaryDrafts.delete(key);
    return;
  }
  try {
    const all = draftsPref.get();
    if (text.trim()) all[key] = text;
    else delete all[key];
    // A few dozen drafts at most; the oldest go first.
    const keys = Object.keys(all);
    for (const k of keys.slice(0, Math.max(0, keys.length - 50))) delete all[k];
    draftsPref.set(all);
  } catch {
    // Drafts are a convenience.
  }
}

/** A failed first send may already have moved the shared composer to a
 * provisional chat. Preserve any typing there and in the original draft. */
export function recoverDraft(key: string, text: string, files: Attachment[], active: { draftKey: string; textarea: { value: string }; attachments: Attachment[] }, provisional?: string) {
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
  saveDraft(key, restored);
}
