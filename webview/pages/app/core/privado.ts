/**
 * What the window says when Privado kept something on this computer. The backend's egress gate
 * (`chat/models/egress.rs`) refuses with a code, `[privado-blocked:<kind>]`; here each kind has
 * one calm sentence, shown with a link to the setting that allows web search in Privado. A
 * refusal is never silent.
 */
import { actionToast } from '../ui/overlay';

/** Sent on `window` to open Settings at "In Private, allow internet search" (`shell/main.ts`). */
export const OPEN_PRIVATE_SETTING = 'cortex:open-private-setting';

const CODE = /\[privado-blocked:([a-z-]+)\]/;

/** One sentence per kind of destination; an unknown kind gets the general one. */
const SENTENCES: Record<string, string> = {
  'web-search': 'Blocked by Private: a web search would send your words outside this computer.',
  'web-page': 'Blocked by Private: this page is outside this computer.',
  'site-icon': 'Blocked by Private: the preview would come from the site, outside this computer.',
  'link-preview': 'Blocked by Private: the preview would come from the site, outside this computer.',
  speech: 'Blocked by Private: this voice service is outside this computer.',
  media: 'Blocked by Private: this image or video service is outside this computer.',
  embeddings: 'Blocked by Private: library search would send passages outside this computer.',
  model: 'Blocked by Private: this model server is outside this computer.',
  connector: 'Blocked by Private: this connection is outside this computer.',
  messaging: 'Blocked by Private: this chat platform is outside this computer.',
  webhook: 'Blocked by Private: this webhook is outside this computer.',
  'skill-download': 'Blocked by Private: the skill would be downloaded from outside this computer.',
  'program-download': 'Blocked by Private: the program this tool needs would be downloaded from outside this computer.',
  'container-image': 'Blocked by Private: the container image would be downloaded from outside this computer.',
  update: 'Blocked by Private: the update check would ask GitHub.',
};
const GENERAL = 'Blocked by Private: this would leave this computer.';

/** What the engine says in a chat when Privado kept its code offline (`turn/engine/runner.rs`), listed so that it is translated. */
export const CODE_NOTICES = [
  'Private is on, so this code ran without the internet.',
  'Private is on, so the container image for this code was not downloaded.',
  'This chat looked up something confidential, so it stays on this computer from now on.',
] as const;

/** The sentence for an error the gate gave, or null for any other error. */
export function blockedSentence(error: unknown): string | null {
  const kind = CODE.exec(String(error))?.[1];
  if (!kind) return null;
  return SENTENCES[kind] ?? GENERAL;
}

/** Why speech that stays on this computer did not become text (`chat_transcribe`), or null for any other error. */
export function staysSentence(error: unknown): string | null {
  return /\[speech-stays\] (.*)/s.exec(String(error))?.[1] ?? null;
}

/** Shows `sentence` with a link to the setting. */
export function showBlocked(sentence: string): void {
  actionToast(sentence, 'Private settings', () => window.dispatchEvent(new Event(OPEN_PRIVATE_SETTING)), 8000);
}
