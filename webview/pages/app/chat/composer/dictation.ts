/** Dictating into the message box: recording, provisional words and final recognition. */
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
import { downloadEnded, downloadRing } from '../../ui/download-ring';
import { toast } from '../../ui/overlay';
import { openSettings } from '../../settings/index';
import { startRecording, type Recording } from '../../voice/dictation';
import { blobToBase64 } from '../../core/format';
import { liveCapable } from '../../voice/live';
import { audioApi, audioSettings } from '../../voice/audio';
import { textOf } from '../transcript';
import { send } from '../send';
import { h } from '../../ui/h';
import { dictatedText } from './dictated-text';
import { Composer } from './composer';
import { speechStream } from '../../voice/service';

const streams = new WeakMap<Recording, NonNullable<ReturnType<typeof speechStream>>>();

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
  const ring = downloadRing('Downloading Whisper…');
  clear(el, h('span', {}, 'Downloading Whisper…', ring.el));
  const unsubscribe = await listen<{ id: string; done: number; total: number }>('local-model-progress', (p) => {
    if (p.id === id) ring.update(p.done, p.total);
  });
  try {
    await invoke('chat_download_local_model', { id });
  } finally {
    unsubscribe();
    downloadEnded(id);
  }
}

function meter() {
  const el = h('span', { class: 'mic-level', 'aria-hidden': 'true' });
  const resize = new ResizeObserver(([entry]) => {
    if (!entry) return;
    const count = Math.floor(entry.contentRect.width / 7);
    while (el.childElementCount > count) el.firstElementChild?.remove();
    while (el.childElementCount < count) el.prepend(h('i'));
  });
  resize.observe(el);
  const hint = h('button', { hidden: true, class: 'pill-btn', on: { click: () => void openSettings('model', 'speech-to-text') } }, 'No sound detected. Choose a microphone.');
  const silence = silenceHint((visible) => {
    hint.hidden = !visible;
  });
  return {
    el,
    hint,
    stop() {
      resize.disconnect();
      silence.stop();
    },
    onLevel(level: number) {
      silence.level(level);
      el.style.setProperty('--level', String(level));
      const oldest = el.firstElementChild;
      if (!(oldest instanceof HTMLElement)) return;
      oldest.style.height = `${level <= 0.045 ? 2 : Math.max(3, 22 * Math.sqrt(level))}px`;
      el.append(oldest);
    },
  };
}

const methods = {
  startLive(this: Composer, recording: Recording, input: ReturnType<typeof meter>, live: boolean) {
    this.waveform = input.el;
    clear(this.liveEl, input.hint);
    this.focus();
    const localOnly = this.localDictation;
    const preview = captions(
      recording.chunk ?? (() => null),
      async (wav) => invoke<string>('chat_transcribe', { audio: await blobToBase64(wav), mime: wav.type, live: true, localOnly }),
      (text) => {
        this.dictated?.replace(text);
        this.autosize();
      }
    );
    const timer = live ? setInterval(() => void preview.tick(), 1000) : undefined;
    this.stopLive = () => {
      input.stop();
      this.waveform = null;
      clear(this.liveEl);
      clearInterval(timer);
      preview.stop();
    };
  },

  endLive(this: Composer) {
    this.stopLive?.();
    this.stopLive = null;
    this.dictated?.replace('');
    this.dictated = null;
    this.autosize();
    clear(this.liveEl);
  },

  cancelDictation(this: Composer) {
    if (this.recorder) streams.get(this.recorder)?.cancel();
    this.recorder?.cancel();
    this.recorder = null;
    this.endLive();
    this.renderBar();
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
    this.focus();
    const draft = dictatedText(this.textarea);
    this.dictated = draft;
    const chat = this.conversationId;
    let input: ReturnType<typeof meter> | undefined;
    let openingMicrophone = false;
    let stream: ReturnType<typeof speechStream> = null;
    try {
      const view = await audioApi.get();
      const { engine, baseUrl } = view.settings.stt;
      if (this.dictated !== draft) return;
      if (engine === 'off') {
        toast('Voice input is off. Choose a speech-to-text engine in Settings → Model.', 'error');
        return void openSettings('model', 'speech-to-text');
      }
      this.localDictation = engine === 'builtin' || (engine === 'provider' && !view.providerSpeechModel);
      if (this.localDictation) await prepareWhisper(this.liveEl);
      if (this.dictated !== draft || !this.el.isConnected || chat !== this.conversationId) return this.endLive();
      openingMicrophone = true;
      stream = speechStream((text) => {
        if (this.dictated !== draft) return;
        draft.replace(text);
        this.autosize();
      }, view.settings.stt);
      const recording = await startRecording({ onLevel: (level) => input?.onLevel(level), onPcm: stream?.onPcm });
      input = meter();
      if (this.dictated !== draft || !this.el.isConnected || chat !== this.conversationId) {
        recording.cancel();
        input.stop();
        return this.endLive();
      }
      this.recorder = recording;
      if (stream) streams.set(recording, stream);
      this.startLive(recording, input, !stream && (this.localDictation || liveCapable(engine, baseUrl)));
      this.renderBar();
    } catch (error) {
      input?.stop();
      this.recorder?.cancel();
      this.recorder = null;
      this.endLive();
      const blocked = blockedSentence(error);
      if (blocked) return showBlocked(blocked);
      toast(
        openingMicrophone ? 'Allow microphone access or choose another microphone in Settings → Model.' : 'Whisper could not start. Check your connection and free space, then retry the download in Settings → Model → Built-in models.',
        'error'
      );
    } finally {
      this.startingDictation = false;
      if (!this.recorder) stream?.cancel();
      if (!this.recorder && this.dictated === draft) this.endLive();
    }
  },

  async finishDictation(this: Composer, sendAfter = false) {
    const recording = this.recorder;
    const draft = this.dictated;
    if (!recording || !draft) return;
    this.recorder = null;
    const chat = this.conversationId;
    this.transcribing = true;
    this.stopLive?.();
    this.stopLive = null;
    this.focus();
    this.renderBar();
    try {
      const audio = await recording.stop();
      const silent = audio.size < 1000 || recording.hasSound?.() === false;
      const final = silent ? '' : await streams.get(recording)?.finish();
      const text = final ?? (await invoke<string>('chat_transcribe', { audio: await blobToBase64(audio), mime: audio.type, localOnly: this.localDictation }));
      if (this.dictated !== draft || !this.el.isConnected || chat !== this.conversationId) return;
      if (!text.trim()) return void toast('No sound detected. Choose a microphone.', 'error');
      draft.replace(text);
      this.dictated = null;
      this.focus();
    } catch (error) {
      if (this.dictated !== draft) return;
      const blocked = blockedSentence(error);
      if (blocked) return showBlocked(blocked);
      return void toast(
        this.localDictation ? 'Whisper could not transcribe the recording. Check the microphone and the downloaded model.' : 'The speech service failed. Check its key or select Built-in in Settings → Model → Speech to text.',
        'error'
      );
    } finally {
      streams.get(recording)?.cancel();
      this.endLive();
      this.transcribing = false;
      this.renderBar();
    }
    if (sendAfter) await this.submit();
  },
};

type Methods = typeof methods;

declare module './composer' {
  interface Composer extends Methods {}
}

Object.assign(Composer.prototype, methods);
