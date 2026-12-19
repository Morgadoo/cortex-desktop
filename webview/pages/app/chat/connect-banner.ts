/** Claim the suggestion only when it can be shown and remembered. */
import type { Pref } from '../core/prefs';

export async function offerConnections(seen: Pref<string | null>, chats: number, connected: () => Promise<boolean>, visible: () => boolean) {
  if (chats < 3 || seen.get() === '1' || (await connected().catch(() => true))) return false;
  return visible() && seen.get() !== '1' && seen.set('1');
}
