/** Audio: speech-to-text for voice input and text-to-speech for reading answers aloud. */
import { invoke } from '../core/call';
import { interfaceLanguage } from '../core/i18n';
import { recordRefusal } from '../core/record';

export interface SttSettings {
  loadAtStart?: boolean;
  idleMinutes?: number;
  device?: 'automatic' | 'gpu' | 'npu' | 'cpu';
  service: boolean;
  serviceLogin: boolean;
  serviceIdle: number;
  servicePort: number;
  hexPort: number;
  hasHexKey: boolean;
  engine: 'provider' | 'builtin' | 'mistral' | 'openai' | 'hex-http' | 'elevenlabs' | 'off';
  mistralModel?: string;
  baseUrl: string;
  model: string;
  language: string;
  autoSend: boolean;
  hasKey: boolean;
}

export interface TtsSettings {
  engine: 'provider' | 'mistral' | 'openai' | 'xai' | 'elevenlabs' | 'browser' | 'off';
  mistralModel?: string;
  mistralVoice?: string;
  baseUrl: string;
  model: string;
  voice: string;
  speed: number;
  autoPlay: boolean;
  hasKey: boolean;
  /** For realtime voices: replaces the accent part of the app's instructions; empty keeps it. */
  instructions: string;
  /** The provider's model the person agreed to send answers to, and the one they declined. */
  sendTo: string;
  notTo: string;
}

export interface AudioView {
  mistralTranscription?: string[];
  mistralSpeech?: string[];
  attachmentDestination: string | null;
  stays: boolean;
  settings: { stt: SttSettings; tts: TtsSettings };
  providerSpeechModel: string | null;
  providerVoiceModel: string | null;
}

type SpeechOut = { kind: 'audio'; data: string; mime: string } | { kind: 'browser'; text: string; rate: number; voice: string; here?: boolean } | { kind: 'ask'; to: string; declined: boolean; text: string; rate: number; voice: string };

export const audioApi = {
  get: (place?: object) => invoke<AudioView>('chat_audio_settings', { place }),
  save: (settings: AudioView['settings'], keys: { sttKey?: string; ttsKey?: string; clearSttKey?: boolean; clearTtsKey?: boolean }) =>
    invoke<AudioView>('chat_save_audio_settings', {
      settings,
      sttKey: keys.sttKey || null,
      ttsKey: keys.ttsKey || null,
      clearSttKey: keys.clearSttKey ?? false,
      clearTtsKey: keys.clearTtsKey ?? false,
    }),
  voices: (engine: string, baseUrl: string) => invoke<[string, string][]>('chat_audio_voices', { engine, baseUrl }),
};

/** The settings, cached for the composer (auto-send) and replies (auto-play). */
export let audioSettings: AudioView['settings'] | null = null;
export async function refreshAudioSettings(): Promise<void> {
  audioSettings = (await audioApi.get().catch(() => null))?.settings ?? null;
}

/** Something playing; stopping it ends the audio or the system voice. */
export interface Playback {
  stop(): void;
  done: Promise<void>;
  /** How loud it is now, 0–1, where the sound can be measured (audio from a provider). */
  level?: () => number;
}

/** A meter on an audio element: its loudness, 0–1, read when asked. */
function meter(audio: HTMLAudioElement): (() => number) | undefined {
  try {
    const Context = window.AudioContext ?? (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
    const ctx = new Context();
    const source = ctx.createMediaElementSource(audio);
    const analyser = ctx.createAnalyser();
    analyser.fftSize = 512;
    source.connect(analyser);
    analyser.connect(ctx.destination);
    const data = new Uint8Array(analyser.fftSize);
    // A context made before playback can start suspended, which would silence the voice.
    void ctx.resume();
    audio.addEventListener('ended', () => void ctx.close());
    audio.addEventListener('pause', () => void ctx.close());
    audio.addEventListener('error', () => void ctx.close());
    return () => {
      analyser.getByteTimeDomainData(data);
      let sum = 0;
      for (const v of data) sum += ((v - 128) / 128) ** 2;
      return Math.min(1, Math.sqrt(sum / data.length) * 4);
    };
  } catch {
    return undefined;
  }
}

/** A provider error, made short and plain: what went wrong, not the service's JSON. */
export function shortError(e: unknown): string {
  const text = String(e).replace(/\\"/g, '"');
  const status = Number(text.match(/status (\d{3})/)?.[1] ?? 0);
  const message = text.match(/"(?:message|error)"\s*:\s*"([^"]{4,200})"/)?.[1];
  const reason =
    status === 401 || status === 403
      ? 'the service refused the key'
      : status === 402 || /credit|balance|quota|payment/i.test(text)
        ? 'the account is out of credit'
        : status === 429
          ? 'too many requests; try again shortly'
          : /auth_unavailable|no auth available/i.test(text)
            ? 'the service has no access to that model right now'
            : status >= 500
              ? 'the service is unavailable'
              : null;
  const detail = (message ?? text.replace(/^(?:Error:\s*)+/, '').replace(/^\w*Error:\s*/, '')).trim();
  const short = detail.length > 120 ? `${detail.slice(0, 120)}…` : detail;
  return reason ? `${reason}${status ? ` (HTTP ${status})` : ''}` : short;
}

let fallbackNoticeShown = false;

/** Speaks `text` with the chosen engine; when that service fails, with the system voice. */
/** Whether the computer has a voice of its own; the list can arrive a moment after the first look. */
async function systemVoice(): Promise<boolean> {
  if (!('speechSynthesis' in window)) return false;
  if (speechSynthesis.getVoices().length) return true;
  await new Promise<void>((resolve) => {
    speechSynthesis.addEventListener('voiceschanged', () => resolve(), { once: true });
    setTimeout(resolve, 1000);
  });
  return speechSynthesis.getVoices().length > 0;
}

let question: Promise<boolean> | null = null;

/** Asks once, naming what would get the text, and keeps the answer. */
function askVoice(to: string): Promise<boolean> {
  question ??= (async () => {
    const { confirmDialog } = await import('../ui/overlay');
    const yes = await confirmDialog(`Read aloud with ${to}?`, 'This computer has no voice of its own. The text of each answer you listen to is sent to this service to be turned into speech.', 'Use this service', false, 'Not now');
    const view = await audioApi.get();
    await audioApi.save({ ...view.settings, tts: { ...view.settings.tts, ...(yes ? { sendTo: to } : { notTo: to }) } }, {});
    await refreshAudioSettings();
    return yes;
  })().finally(() => {
    question = null;
  });
  return question;
}

/** The text stays on this computer, which has no voice: other texts can still be read. */
export class NoVoiceHere extends Error {}

/** `chat`: whose text it is. Without one the text counts as confidential, and only this computer reads it. */
export async function speakText(text: string, chat: string | null, signal?: AbortSignal, started?: () => void, manual = false): Promise<Playback> {
  let out: SpeechOut;
  let failed = false;
  try {
    out = await invoke<SpeechOut>('chat_speak', { text, chat, uiLanguage: interfaceLanguage(), manual });
  } catch (e) {
    signal?.throwIfAborted();
    if (!('speechSynthesis' in window)) throw new Error(recordRefusal(e) ?? 'The voice service did not answer. Settings → Voice chooses another voice.');
    failed = true;
    // Keep talking: the system voice stands in, and the reason is shown once.
    if (!fallbackNoticeShown) {
      fallbackNoticeShown = true;
      const { toast } = await import('../ui/overlay');
      toast(recordRefusal(e) ?? 'The voice service did not answer, so this computer’s voice is reading. Settings → Voice changes it.', 'error');
    }
    out = { kind: 'browser', text, rate: audioSettings?.tts.speed ?? 1, voice: '', here: true };
  }
  signal?.throwIfAborted();
  // Nobody chose a service for voice: the computer's own reads, and only without one is it asked.
  if (out.kind === 'ask') {
    if (await systemVoice()) out = { kind: 'browser', text: out.text, rate: out.rate, voice: out.voice };
    else {
      if (out.declined || !(await askVoice(out.to))) throw new Error('This computer has no voice of its own. Choose one in Settings → Voice.');
      out = await invoke<SpeechOut>('chat_speak', { text, chat, uiLanguage: interfaceLanguage() });
      if (out.kind === 'ask') throw new Error('Choose a voice in Settings → Voice.');
    }
    signal?.throwIfAborted();
  }
  if (out.kind === 'audio') {
    const audio = new Audio(`data:${out.mime};base64,${out.data}`);
    const level = meter(audio);
    const done = new Promise<void>((resolve) => {
      audio.addEventListener('ended', () => resolve());
      audio.addEventListener('pause', () => resolve());
      audio.addEventListener('error', () => resolve());
    });
    const pause = () => audio.pause();
    signal?.addEventListener('abort', pause);
    try {
      await audio.play();
      started?.();
    } finally {
      signal?.removeEventListener('abort', pause);
    }
    return { stop: () => audio.pause(), done, level };
  }
  // A system can also offer voices that a service on the network speaks.
  const here = out.here && (await systemVoice()) ? speechSynthesis.getVoices().filter((v) => v.localService) : [];
  if (out.here && !here.length) throw new (failed ? Error : NoVoiceHere)('This computer has no voice of its own, and this text is sent to no other.');
  if (!('speechSynthesis' in window)) throw new Error('This system has no built-in voice. Choose another option in Settings → Voice.');
  const utterance = new SpeechSynthesisUtterance(out.text);
  if (started) utterance.onstart = started;
  utterance.rate = out.rate || 1;
  signal?.throwIfAborted();
  const voice = (out.here ? here : speechSynthesis.getVoices()).find((v) => v.name === out.voice) ?? here.find((v) => v.default) ?? here[0];
  if (voice) utterance.voice = voice;
  const done = new Promise<void>((resolve) => {
    utterance.onend = () => resolve();
    utterance.onerror = () => resolve();
  });
  speechSynthesis.cancel();
  speechSynthesis.speak(utterance);
  return { stop: () => speechSynthesis.cancel(), done };
}
