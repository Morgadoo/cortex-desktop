import type { Classification } from '../core/generated/ipc';
import { staysHere } from '../canvas/classification';
import { invoke } from '../core/call';
import { composer } from './composer/current';

/**
 * "Ask about this": the selection as a quote, unless it comes from a confidential or restricted
 * artifact (R5.10), whose words must not go into the message: then the artifact's reference.
 */
export async function askAbout(quote: string, artifactId: string | null) {
  if (artifactId) {
    const canvas = await invoke<{ title: string; classification?: Classification }>('chat_get_canvas', { id: artifactId }).catch(() => null);
    // Unknown: the safe side, the reference (the backend reads it as the classification allows).
    if (!canvas || staysHere(canvas.classification)) return composer.askAboutArtifact(artifactId, canvas?.title ?? '');
  }
  composer.setQuote(quote);
}
