/** Unsent text and attachments by conversation, kept on this device. */
import { json } from '../core/prefs';
import type { Attachment } from './composer/composer';

/** Unsent attachments by conversation, for this session. */
export const draftAttachments = new Map<string, Attachment[]>();

export function draftKey(conversationId: string | null, agentId?: string | null): string {
  return conversationId ?? (agentId ? `agent:${agentId}` : 'home');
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

/** Unsent text by conversation (`home` for a new chat), kept on this device. */
const draftsPref = json<Record<string, string>>('cortex.drafts', () => ({}));

export function drafts(): Record<string, string> {
  return draftsPref.get();
}

export function saveDraft(conversationId: string | null, text: string) {
  try {
    const all = drafts();
    const key = conversationId ?? 'home';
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
