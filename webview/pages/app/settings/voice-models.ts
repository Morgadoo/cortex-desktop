/** Settings → Voice, advanced: which model of a chat provider transcribes and which one reads aloud. */
import { call, invoke } from '../core/call';
import { h } from '../ui/h';
import { toast } from '../ui/overlay';
import { button, card } from '../ui/ui';
import type { MediaModels } from './models';

export async function voiceModelsCard(): Promise<HTMLElement> {
  const media = await invoke<MediaModels>('chat_media_models');
  const speech = h('input', { class: 'input' });
  const voice = h('input', { class: 'input' });
  // The field holds only what the person chose; the default in use shows behind it.
  const show = (m: MediaModels) => {
    speech.value = m.savedSpeechModel ?? '';
    speech.placeholder = m.speechModel ?? 'Transcription model, e.g. openai/gpt-transcribe';
    voice.value = m.savedVoiceModel ?? '';
    voice.placeholder = m.voiceModel ?? 'Voice model, e.g. xai/grok-tts';
  };
  show(media);
  const save = button({
    variant: 'primary',
    label: 'Save',
    onClick: async () => {
      try {
        const saved = await call<MediaModels>('chat_set_voice_models', { speechModel: speech.value.trim() || null, voiceModel: voice.value.trim() || null });
        show(saved);
        toast(saved.speechModel || saved.voiceModel ? 'Saved.' : 'Saved. No provider set up can serve these yet.');
      } catch {
        // Already shown.
      }
    },
  });
  const note = (vendors: string[], what: string) => h('small', { class: 'muted' }, vendors.length ? `Available from: ${vendors.join(', ')}. Leave empty for the default.` : `Set up a provider that offers ${what} to use this.`);
  return card(
    h('h3', {}, 'Voice models'),
    h('p', { class: 'muted' }, 'Used when “Your chat providers” transcribes or reads aloud, above.'),
    h('label', { class: 'field-label' }, 'Speech-to-text model'),
    speech,
    note(media.speechVendors, 'speech-to-text (OpenAI or Groq)'),
    h('label', { class: 'field-label' }, 'Read-aloud model'),
    voice,
    note(media.voiceVendors, 'text-to-speech (OpenAI or xAI)'),
    h('div', { class: 'card-actions' }, save)
  );
}
