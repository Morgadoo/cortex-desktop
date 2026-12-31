/** What a start found that the person has to know about, said once the window is up. */
import { invoke } from '../core/call';
import { openSettings } from '../settings';
import { actionToast } from '../ui/overlay';

/** Tools the person approved that are off until they approve them again (`settings/waiting-tools.ts`). */
export async function noticeWaitingTools(): Promise<void> {
  const tools = await invoke<{ waits: unknown }[]>('chat_script_tools').catch(() => []);
  if (!tools.some((tool) => tool.waits)) return;
  actionToast('Some tools you approved are off until you approve them again.', 'Review', () => void openSettings('developer', 'your-tools'), 15_000);
}
