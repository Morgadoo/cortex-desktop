/** A file an app offers through a download link (change `app-downloads`). */
import { invoke, shown } from '../core/call';
import { bytesToBase64 } from '../core/format';
import { toast } from '../ui/overlay';
import { DOWNLOAD_LIMIT, DownloadGate, downloadOf } from './app-download-protocol';

const gate = new DownloadGate();

/**
 * A click in Cortex itself counts as activation here too, so the click has to have left the focus
 * in the frame that asks.
 */
const focused = (source: unknown) => (document.activeElement as HTMLIFrameElement | null)?.contentWindow === source;

/** Asks the person where to save what an app offers, if they have just clicked. */
export async function offerDownload(source: unknown, params: unknown): Promise<void> {
  const file = downloadOf(params);
  if (!file || !focused(source) || !gate.take()) return;
  try {
    if (file.bytes.byteLength > DOWNLOAD_LIMIT) toast('This file is too large to save from an app.');
    else if (await invoke<boolean>('chat_app_save_file', { name: file.name, data: bytesToBase64(new Uint8Array(file.bytes)) })) toast('File saved.');
  } catch {
    shown();
  } finally {
    gate.done();
  }
}
