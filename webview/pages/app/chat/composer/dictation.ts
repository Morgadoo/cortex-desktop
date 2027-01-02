/** Dictating into the message box: recording, provisional words and final recognition. */
import { api } from '../../core/api';
import { composerDestination } from '../../core/state';
import { startVoiceConversation } from '../../voice/voice';
import { clear } from '../../ui/h';
import { invoke } from '../../core/call';
import { blockedSentence, showBlocked } from '../../core/privado';
import { listen } from '../../../../shared/tauri';
import type { ThisComputer } from '../../core/generated/ipc';
import type { LocalModel } from '../../settings/local-models';
import { phrases } from '../../voice/phrases';
import { loading, warmSpeech } from '../../voice/warm';
import { captions, silenceHint, speechModel } from '../../voice/feedback';
import { downloadEnded, downloadRing } from '../../ui/download-ring';
import { confirmDialog, toast } from '../../ui/overlay';
import { readySpeechModel } from '../../voice/speech-download';
import { openSettings } from '../../settings/index';
import { startRecording, type Recording } from '../../voice/dictation';
import { blobToBase64, fileSize } from '../../core/format';
import { liveCapable } from '../../voice/live';
import { audioApi, audioSettings } from '../../voice/audio';
import { textOf } from '../transcript';
import { send } from '../send';
import { h } from '../../ui/h';
import { finishDictation, mistralDictation, streams } from './finish-dictation';
import { dictatedText } from './dictated-text';
import { hear, keepUnheard, speechPlace } from './hear';
import { Composer } from './composer';
import { speechStream } from '../../voice/service';

function prepareWhisper(el: HTMLElement, models: LocalModel[], stays: boolean) {
  return readySpeechModel({
    models,
    pick: async () => {
      if (models.some((m) => m.id === 'parakeet-v3-int8')) return invoke<string>('chat_speech_recommendation');
      const hw = await invoke<ThisComputer>('chat_this_computer')
        .then((v) => v.hardware)
        .catch(() => null);
      return speechModel(
        hw?.ramTotalMb ?? 0,
        Boolean(hw?.appleSilicon || hw?.gpus.length),
        models.some((m) => m.id === 'whisper-turbo-q5')
      );
    },
    ask: (sizeMb) => {
      const size = `It is ${fileSize(sizeMb * 1_000_000)}. After that, dictation works without the internet.`;
      return confirmDialog('Download the speech model?', stays ? ['What you say here stays on this computer, so a speech model here has to turn it into text.', size] : size, 'Download', false, 'Not now');
    },
    download: async (id) => {
      const ring = downloadRing('Downloading the speech model…');
      clear(el, h('span', {}, 'Downloading the speech model…', ring.el));
      const unsubscribe = await listen<{ id: string; done: number; total: number }>('local-model-progress', (p) => {
        if (p.id === id) ring.update(p.done, p.total);
      });
      try {
        await invoke('chat_download_local_model', { id });
      } finally {
        unsubscribe();
        downloadEnded(id);
      }
    },
  });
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
  const hint = h('button', { hidden: true, class: 'pill-btn', on: { click: () => void openSettings('voice', 'speech-to-text') } }, 'No sound detected. Choose a microphone.');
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
    clear(this.liveEl, input.hint, this.localDictation ? h('span', { class: 'speech-loading', hidden: !loading() }, 'Loading the speech model…') : null);
    this.focus();
    const localOnly = this.localDictation;
    const draft = this.dictated;
    if (localOnly && recording.phrases) {
      this.phrases = phrases(
        recording.phrases,
        async (wav, live, history) => invoke<string>('chat_transcribe', { audio: await blobToBase64(wav), mime: wav.type, live, history, localOnly, place: live ? undefined : speechPlace(this) }),
        (text, stable, final) => {
          if (!draft || this.dictated !== draft || !this.el.isConnected) return;
          if (final) draft.commit(text);
          else draft.replace(text, stable);
          this.autosize();
        }
      );
    }
    const preview = captions(
      recording.chunk ?? (() => null),
      async (wav) => invoke<string>('chat_transcribe', { audio: await blobToBase64(wav), mime: wav.type, live: true, localOnly }),
      (text) => {
        this.dictated?.replace(text);
        this.autosize();
      }
    );
    let step = 0;
    const timer = this.phrases ? setInterval(() => void this.phrases?.tick(++step % 5 === 0), 100) : live ? setInterval(() => void preview.tick(), 1000) : undefined;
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
    this.phrases?.cancel();
    this.phrases = null;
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

  /** Whether a speech model is here now; `stays`: what is said may not leave, which the offer says. */
  async speechModel(this: Composer, stays: boolean): Promise<boolean> {
    return prepareWhisper(this.liveEl, await invoke<LocalModel[]>('chat_local_models'), stays);
  },

  /** Starts a hands-free voice conversation in this chat. */
  startVoice(this: Composer) {
    if (audioSettings?.stt.engine === 'off') {
      toast('Voice input is off. Turn it on in Settings → Voice.', 'error');
      return void openSettings('voice', 'speech-to-text');
    }
    startVoiceConversation({
      hear: (audio, key = this.draftKey) => hear(speechPlace(this), audio).catch((e) => (keepUnheard(this, key, audio, e) ? null : Promise.reject(e))),
      send: async (text, bind) => !!(await send(text, composerDestination(this.conversationId), [], bind, undefined, [], true)),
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
    if (this.recorder) return void this.finishDictation(audioSettings?.stt.autoSend);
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
      const view = await audioApi.get(speechPlace(this));
      const { engine, baseUrl } = view.settings.stt;
      if (this.dictated !== draft) return;
      if (engine === 'off') {
        toast('Voice input is off. Turn it on in Settings → Voice.', 'error');
        return void openSettings('voice', 'speech-to-text');
      }
      this.localDictation = view.stays || engine === 'builtin' || (engine === 'provider' && !view.providerSpeechModel);
      if (this.localDictation) {
        if (!(await this.speechModel(view.stays))) return this.endLive();
        void warmSpeech();
      }
      if (this.dictated !== draft || !this.el.isConnected || chat !== this.conversationId) return this.endLive();
      openingMicrophone = true;
      stream = speechStream((text) => {
        if (this.dictated !== draft) return;
        draft.replace(text);
        this.autosize();
      }, view.settings.stt);
      const recording = await startRecording({
        segment: this.localDictation && !stream,
        onPcm: stream?.onPcm,
        onLevel: (level) => input?.onLevel(level),
        onPause: view.settings.stt.autoSend
          ? () => {
              if (this.dictated === draft) void this.finishDictation(true);
            }
          : undefined,
        pauseMs: 1800,
      });
      input = meter();
      if (this.dictated !== draft || !this.el.isConnected || chat !== this.conversationId) {
        recording.cancel();
        input.stop();
        return this.endLive();
      }
      this.recorder = recording;
      if (engine === 'mistral' && view.attachmentDestination) mistralDictation.set(recording, view.attachmentDestination);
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
        openingMicrophone
          ? 'Allow microphone access or choose another microphone in Settings → Voice.'
          : 'Whisper could not start. Check your connection and free space, then retry the download in Settings → Model → Models on this computer.',
        'error'
      );
    } finally {
      this.startingDictation = false;
      if (!this.recorder) stream?.cancel();
      if (!this.recorder && this.dictated === draft) this.endLive();
    }
  },

  finishDictation,
};

type Methods = typeof methods;

declare module './composer' {
  interface Composer extends Methods {}
}

Object.assign(Composer.prototype, methods);
