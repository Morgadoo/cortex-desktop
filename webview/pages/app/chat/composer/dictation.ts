/** Dictating into the message box: recording, the live caption, and the transcript it adds. */
import { api } from '../../core/api';
import { composerDestination } from '../../core/state';
import { startVoiceConversation } from '../../voice/voice';
import { clear } from '../../ui/h';
import { invoke } from '../../core/call';
import { blockedSentence, showBlocked } from '../../core/privado';
import { listen } from '../../../../shared/tauri';
import type { ThisComputer } from '../../core/generated/ipc';
import type { LocalModel } from '../../settings/models';
import { captions, silenceHint, speechModel } from '../../voice/feedback';
import { toast } from '../../ui/overlay';
import { openSettings } from '../../settings/index';
import { startRecording, type Recording } from '../../voice/dictation';
import { blobToBase64 } from '../../core/format';
import { liveCapable, renderLive } from '../../voice/live';
import { audioApi, audioSettings } from '../../voice/audio';
import { textOf } from '../transcript';
import { send } from '../send';
import { h } from '../../ui/h';
import { Composer } from './composer';

async function prepareWhisper(el: HTMLElement) {
  const models = await invoke<LocalModel[]>('chat_local_models');
  if (models.some((m) => m.kind === 'speech' && m.installed)) return;
  const hw = await invoke<ThisComputer>('chat_this_computer')
    .then((v) => v.hardware)
    .catch(() => null);
  const id = speechModel(
    hw?.ramTotalMb ?? 0,
    Boolean(hw?.appleSilicon || hw?.gpus.length),
    models.some((m) => m.id === 'whisper-turbo-q5')
  );
  const bar = h('progress', { max: 1 });
  clear(el, h('label', {}, 'Downloading Whisper…', bar));
  el.className = 'live-caption on';
  const unsubscribe = await listen<{ id: string; done: number; total: number }>('local-model-progress', (p) => {
    if (p.id === id && p.total) bar.value = p.done / p.total;
  });
  try {
    await invoke('chat_download_local_model', { id });
  } finally {
    unsubscribe();
  }
}

function meter() {
  const bars = Array.from({ length: 24 }, () => h('i'));
  const hint = h('button', { hidden: true, class: 'pill-btn', on: { click: () => void openSettings('model', 'speech-to-text') } }, 'No sound detected. Choose a microphone.');
  const silence = silenceHint((visible) => {
    hint.hidden = !visible;
  });
  const levels = bars.map(() => 0);
  return {
    el: h('div', {}, h('span', { class: 'mic-level', 'aria-hidden': 'true' }, bars), hint),
    stop: silence.stop,
    onLevel(level: number) {
      silence.level(level);
      levels.shift();
      levels.push(level);
      bars.forEach((bar, i) => {
        bar.style.setProperty('--level', String(Math.max(0.1, Math.sqrt(levels[i]!))));
      });
    },
  };
}

const methods = {
  startLive(this: Composer, recording: Recording, input: ReturnType<typeof meter>, live: boolean) {
    this.liveText = '';
    const caption = h('span', { class: 'live-wait' }, 'Listening…');
    clear(this.liveEl, input.el, caption);
    this.liveEl.className = 'live-caption on';
    const localOnly = this.localDictation;
    const preview = captions(
      recording.chunk ?? (() => null),
      async (wav) => invoke<string>('chat_transcribe', { audio: await blobToBase64(wav), mime: wav.type, live: true, localOnly }),
      (text) => {
        renderLive(caption, this.liveText, text);
        caption.scrollTop = caption.scrollHeight;
        this.liveText = text;
      }
    );
    const timer = live ? setInterval(() => void preview.tick(), 1000) : undefined;
    this.stopLive = () => {
      input.stop();
      input.el.remove();
      clearInterval(timer);
      preview.stop();
    };
  },

  endLive(this: Composer) {
    this.stopLive?.();
    this.stopLive = null;
    this.liveText = '';
    this.liveEl.className = 'live-caption';
    clear(this.liveEl);
  },

  /** Starts a hands-free voice conversation in this chat. */
  startVoice(this: Composer) {
    if (audioSettings?.stt.engine === 'off') {
      toast('Voice input is off. Choose a speech-to-text engine in Settings → Model.', 'error');
      return void openSettings('model', 'speech-to-text');
    }
    startVoiceConversation({
      send: (text, bind) => send(text, composerDestination(this.conversationId), [], bind),
      answer: async (id) => {
        try {
          const c = await api.conversation(id);
          const last = c.turns[c.turns.length - 1];
          return last?.role === 'assistant' ? textOf(last.parts) : null;
        } catch {
          return null;
        }
      },
    });
  },

  async toggleDictation(this: Composer) {
    if (this.recorder) return void this.finishDictation();
    if (this.startingDictation || this.transcribing) return;
    this.startingDictation = true;
    const chat = this.conversationId;
    let input: ReturnType<typeof meter> | undefined;
    let openingMicrophone = false;
    try {
      const view = await audioApi.get();
      const { engine, baseUrl } = view.settings.stt;
      if (engine === 'off') {
        toast('Voice input is off. Choose a speech-to-text engine in Settings → Model.', 'error');
        return void openSettings('model', 'speech-to-text');
      }
      this.localDictation = engine === 'builtin' || (engine === 'provider' && !view.providerSpeechModel);
      if (this.localDictation) await prepareWhisper(this.liveEl);
      if (!this.el.isConnected || chat !== this.conversationId) return this.endLive();
      openingMicrophone = true;
      const recording = await startRecording({ onLevel: (level) => input?.onLevel(level) });
      input = meter();
      if (!this.el.isConnected || chat !== this.conversationId) {
        recording.cancel();
        input.stop();
        return this.endLive();
      }
      this.recorder = recording;
      this.startLive(recording, input, this.localDictation || liveCapable(engine, baseUrl));
      this.renderBar();
    } catch (error) {
      input?.stop();
      this.endLive();
      const blocked = blockedSentence(error);
      if (blocked) return showBlocked(blocked);
      toast(
        openingMicrophone ? 'Allow microphone access or choose another microphone in Settings → Model.' : 'Whisper could not start. Check your connection and free space, then retry the download in Settings → Model → Built-in models.',
        'error'
      );
    } finally {
      this.startingDictation = false;
    }
  },

  async finishDictation(this: Composer) {
    const recording = this.recorder;
    if (!recording) return;
    this.recorder = null;
    const chat = this.conversationId;
    this.transcribing = true;
    this.stopLive?.();
    this.stopLive = null;
    this.liveEl.classList.add('settling');
    this.renderBar();
    try {
      const audio = await recording.stop();
      const text = audio.size < 1000 || recording.hasSound?.() === false ? '' : await invoke<string>('chat_transcribe', { audio: await blobToBase64(audio), mime: audio.type, localOnly: this.localDictation });
      if (!this.el.isConnected || chat !== this.conversationId) return;
      if (!text.trim()) return void toast('No sound detected. Choose a microphone.', 'error');
      const current = this.textarea.value;
      this.setText(current ? `${current.trimEnd()} ${text}` : text);
      this.focus();
      // Open WebUI's "instant auto-send": dictation goes straight out.
      if (audioSettings?.stt.autoSend && text.trim()) void this.submit();
    } catch (error) {
      const blocked = blockedSentence(error);
      if (blocked) return showBlocked(blocked);
      toast(this.localDictation ? 'Whisper could not transcribe the recording. Check the microphone and the downloaded model.' : 'The speech service failed. Check its key or select Built-in in Settings → Model → Speech to text.', 'error');
    } finally {
      this.endLive();
      this.transcribing = false;
      this.renderBar();
    }
  },
};

type Methods = typeof methods;

declare module './composer' {
  interface Composer extends Methods {}
}

Object.assign(Composer.prototype, methods);
