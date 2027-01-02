/** Speech on its way to text: where it goes, and what becomes of a recording that stays here unheard. */
import type { Composer } from './composer';
import { invoke, reportError } from '../../core/call';
import { blobToBase64 } from '../../core/format';
import { staysSentence } from '../../core/privado';
import { composerDestination, state } from '../../core/state';
import { clear } from '../../ui/h';
import { toast } from '../../ui/overlay';
import { recoverDraft } from '../drafts';

/** The chat that what is said is for, with the message so far. Whether it stays here is asked as it is sent. */
export function speechPlace({ conversationId, textarea, quote, attachments }: Composer) {
  const refers = attachments.map(({ ref, document, text }) => (ref ? `<${ref.tag} id="${ref.id}" title=""/>` : document ? `<document library="${document.libraryId}" id="${document.documentId}" title=""/>` : text));
  return { chat: composerDestination(conversationId), project: state.view.kind === 'home' ? (state.view.projectId ?? null) : null, text: [quote, textarea.value, ...refers].join('\n') };
}

export async function hear(place: ReturnType<typeof speechPlace>, audio: Blob, localOnly = false, approved?: string): Promise<string> {
  return invoke<string>('chat_transcribe', { audio: await blobToBase64(audio), mime: audio.type, localOnly, place, approved });
}

/** Offers a speech model when none is here; nothing is downloaded without a yes. */
export function offerModel(composer: Composer): void {
  const offer = composer.speechModel(true).catch(reportError);
  void offer.finally(() => clear(composer.liveEl));
}

/** Whether `error` says that `audio` stays here unheard: then it waits in the draft `key`, and becomes text when that is sent. */
export function keepUnheard(composer: Composer, key: string, audio: Blob, error: unknown): boolean {
  const why = staysSentence(error);
  if (!why) return false;
  const file = new File([audio], `recording.${/wav|ogg|mp4/.exec(audio.type)?.[0] ?? 'webm'}`, { type: audio.type });
  recoverDraft(key, '', [{ name: file.name, text: '', pending: file }], composer);
  composer.renderChips();
  toast(why, 'error');
  offerModel(composer);
  return true;
}
