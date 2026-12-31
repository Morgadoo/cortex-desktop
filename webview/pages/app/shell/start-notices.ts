/** What Cortex found by itself, at start or while syncing, that the person has to know about. */
import { invoke } from '../core/call';
import { plural } from '../core/plural';
import { openSettings } from '../settings';
import { actionToast, toast } from '../ui/overlay';

/** Tools the person approved that are off until they approve them again (`settings/waiting-tools.ts`). */
export async function noticeWaitingTools(): Promise<void> {
  const tools = await invoke<{ waits: unknown }[]>('chat_script_tools').catch(() => []);
  if (!tools.some((tool) => tool.waits)) return;
  actionToast('Some tools you approved are off until you approve them again.', 'Review', () => void openSettings('developer', 'your-tools'), 15_000);
}

/** Something changed on two devices before they synced; Settings says what was kept. */
export function noticeKeptVersions(): void {
  actionToast('Something changed on two of your devices. Both versions were kept.', 'See which', () => void openSettings('profile', 'sync-between-devices'), 15_000);
}

/** What this start found of files that are not encrypted while encryption is on: whether it told the person, or asks them something. */
export async function noticeEncryption(): Promise<'told' | 'asks' | null> {
  type Found = { waiting: string[]; failed: unknown[]; encryptedAtStart: number };
  const found = await invoke<Found | null>('chat_encryption_status').catch(() => null);
  if (!found) return null;
  const review = (message: string) => actionToast(message, 'Review', () => void openSettings('privacy', 'encrypt-data'), 15_000);
  if (found.waiting.length) review('Some files are not encrypted, so Cortex does not use them until you decide. Chats or settings may be missing meanwhile.');
  else if (found.failed.length) review('Some files could not be encrypted.');
  else if (found.encryptedAtStart) toast(plural(found.encryptedAtStart, { one: 'Cortex encrypted {0} file that was still in the clear.', other: 'Cortex encrypted {0} files that were still in the clear.' }));
  else return null;
  return found.waiting.length || found.failed.length ? 'asks' : 'told';
}
