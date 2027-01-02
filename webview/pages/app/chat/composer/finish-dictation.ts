/** Stop capture synchronously, then submit only if this draft still owns the result. */
import type { Composer } from './composer';
import { hear, keepUnheard, speechPlace } from './hear';
import { blockedSentence, showBlocked } from '../../core/privado';
import { recordRefusal } from '../../core/record';
import { toast } from '../../ui/overlay';
import { audioSettings } from '../../voice/audio';
import type { Recording } from '../../voice/dictation';
import type { speechStream } from '../../voice/service';

export const streams = new WeakMap<Recording, NonNullable<ReturnType<typeof speechStream>>>();
// Only the manual composer recording owns this approval, pinned at microphone start.
export const mistralDictation = new WeakMap<Recording, string>();

export async function finishDictation(this: Composer, sendAfter = audioSettings?.stt.autoSend ?? false) {
  const recording = this.recorder;
  const draft = this.dictated;
  if (!recording || !draft) return;
  this.recorder = null;
  const session = this.phrases;
  const chat = this.conversationId;
  const key = this.draftKey;
  const place = speechPlace(this);
  let audio: Blob | undefined;
  this.transcribing = true;
  this.stopLive?.();
  this.stopLive = null;
  this.focus();
  this.renderBar();
  try {
    audio = await recording.stop();
    const text = session ? await session.finish() : audio.size < 1000 || recording.hasSound?.() === false ? '' : ((await streams.get(recording)?.finish()) ?? (await hear(place, audio, this.localDictation, mistralDictation.get(recording))));
    if (this.dictated !== draft || !this.el.isConnected || chat !== this.conversationId) return;
    if (!text.trim()) return void toast('No sound detected. Choose a microphone.', 'error');
    if (!session) draft.commit(text);
    this.dictated = null;
    this.focus();
  } catch (error) {
    // In another chat by now, it waits in its own; Esc threw it away.
    if (audio && (this.dictated === draft || this.draftKey !== key) && keepUnheard(this, key, session?.unheard() ?? audio, error)) return;
    if (this.dictated !== draft) return;
    const blocked = blockedSentence(error);
    if (blocked) return showBlocked(blocked);
    const unrecorded = recordRefusal(error);
    if (unrecorded) return void toast(unrecorded, 'error');
    return void toast(
      this.localDictation ? 'Whisper could not transcribe the recording. Check the microphone and the downloaded model.' : 'The speech service failed. Check its key or select Built-in in Settings → Voice → Dictation.',
      'error'
    );
  } finally {
    streams.get(recording)?.cancel();
    this.endLive();
    this.transcribing = false;
    this.renderBar();
  }
  if (sendAfter && !mistralDictation.has(recording)) await this.submit();
}
