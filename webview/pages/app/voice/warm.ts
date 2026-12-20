/** Readiness is shared by composer buttons, including ones created after startup. */
import { listen } from '../../../shared/tauri';
import { invoke } from '../core/call';
import { audioSettings } from './audio';
import { micFeedback, shouldWarm, type SpeechState } from './feedback';

let current: SpeechState = { state: 'cold', device: '' };
let warming: Promise<void> | undefined;
function update(state: SpeechState) {
  current = state;
  document.querySelectorAll<HTMLButtonElement>('.speech-mic').forEach(paint);
  document.querySelectorAll<HTMLElement>('.speech-loading').forEach((el) => {
    el.hidden = !loading();
  });
}
export function loading() {
  return current.state === 'loading';
}
function paint(button: HTMLButtonElement) {
  const { title, ring } = micFeedback(current);
  button.dataset.speech = ring;
  button.title = title;
  button.setAttribute('aria-busy', String(loading()));
}
export function warmSpeech() {
  if (!shouldWarm(audioSettings?.stt.engine, false)) return;
  return (warming ??= invoke<SpeechState>('chat_speech_warm')
    .then(update, () => update({ state: 'error', device: '' }))
    .finally(() => {
      warming = undefined;
    }));
}
export function speechButton(button: HTMLButtonElement) {
  button.classList.add('speech-mic');
  paint(button);
  button.addEventListener('mouseenter', warmSpeech);
  button.addEventListener('focus', warmSpeech);
}
export async function initSpeech() {
  await listen<SpeechState>('speech-model-state', update).catch(() => {});
  if (shouldWarm(audioSettings?.stt.engine, true, audioSettings?.stt.loadAtStart)) void warmSpeech();
}
