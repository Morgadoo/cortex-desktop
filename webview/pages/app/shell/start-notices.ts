/** What Cortex found by itself, at start or while syncing, that the person has to know about. */
import { invoke } from '../core/call';
import { openSettings } from '../settings';
import { actionToast } from '../ui/overlay';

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
