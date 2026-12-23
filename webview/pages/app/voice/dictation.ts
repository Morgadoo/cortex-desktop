/**
 * Recording speech from the microphone for dictation.
 *
 * The Web Audio API captures raw samples, encoded as 16 kHz mono WAV: every speech-to-text
 * endpoint accepts it, and it does not depend on MediaRecorder, which WebKitGTK often ships
 * without. MediaRecorder is the fallback where Web Audio is unavailable.
 */

import { encodeWav } from './wav';
export { encodeWav } from './wav';
import { segments } from './segments';
import { invoke } from '../core/call';
import { createVad } from './vad';
import { number, textPref } from '../core/prefs';

export const microphoneId = textPref('cortex.microphone');

export interface Recording {
  /** Stops recording and returns the audio. */
  stop(): Promise<Blob>;
  /** Stops recording and discards it. */
  cancel(): void;
  /**
   * The audio so far, without stopping, for live transcripts, and whether speech has been heard
   * in it yet (Whisper invents words for silence); absent where the audio can't be read.
   */
  peek?(): { wav: Blob; seconds: number; heard: boolean };
  /** The current short window grows until sealed; stop still returns the whole take. */
  chunk?(): { start: number; wav: Blob } | null;
  /** Avoid asking Whisper to invent a transcript for a silent take. */
  hasSound?(): boolean;
  phrases?: ReturnType<typeof segments>['read'];
}

const WAV_RATE = 16_000;

/** For hands-free use: how loud the input is, and a call once the speaker pauses. */
export interface Listening {
  onPcm?: (samples: Float32Array, rate: number) => void;
  /** Input level, 0–1, a few times a second. */
  onLevel?: (level: number) => void;
  /** Called once, after speech and then this long a pause. */
  onPause?: (silenceMs: number) => void;
  pauseMs?: number;
  segment?: boolean;
}

/** How long a pause ends a turn in a voice conversation (Settings → Voice), in milliseconds. */
const defaultPause = 700;
const pauseMs = number('cortex.voicePauseMs', defaultPause);

export function voicePauseMs(): number {
  const v = pauseMs.get();
  return v >= 500 && v <= 5000 ? v : defaultPause;
}

export function setVoicePauseMs(ms: number) {
  pauseMs.set(ms);
}

/**
 * Feeds sample blocks; reports the level, and calls `onPause` once after speech and a pause.
 * Speech is told from the room by an adaptive detector (`vad.ts`), so steady noise such as a fan
 * does not hold a turn open.
 */
function pauseDetector(listening: Listening, sampleRate: number): (samples: Float32Array) => void {
  const vad = createVad({ sampleRate, pauseMs: listening.pauseMs ?? voicePauseMs() });
  return (samples) => {
    const state = vad.push(samples);
    listening.onLevel?.(state.level);
    if (state.paused) listening.onPause?.(state.silenceMs);
  };
}

/**
 * The microphone, mono with echo and noise reduction where the engine supports them. Some
 * (WebKitGTK with PulseAudio) refuse those constraints with an OverconstrainedError; then any
 * audio input will do, as recordings are mixed to mono anyway.
 */
async function openStream(device?: string): Promise<MediaStream> {
  const input = device ? { deviceId: { exact: device } } : {};
  try {
    return await navigator.mediaDevices.getUserMedia({ audio: { ...input, channelCount: 1, echoCancellation: true, noiseSuppression: true } });
  } catch (e) {
    if ((e as { name?: string })?.name !== 'OverconstrainedError') throw e;
    return navigator.mediaDevices.getUserMedia({ audio: device ? input : true });
  }
}

export async function startRecording(listening: Listening = {}): Promise<Recording> {
  const stream = await openStream(microphoneId.get() ?? undefined);
  const release = () => stream.getTracks().forEach((t) => t.stop());
  // WAV first: every speech-to-text endpoint takes it and it needs no codec support.
  try {
    return wavRecorder(stream, release, listening);
  } catch {
    try {
      return mediaRecorder(stream, release);
    } catch (e) {
      release();
      throw e;
    }
  }
}

function mediaRecorder(stream: MediaStream, release: () => void): Recording {
  if (typeof MediaRecorder === 'undefined') throw new Error('MediaRecorder is not available');
  const type = ['audio/webm;codecs=opus', 'audio/ogg;codecs=opus', 'audio/mp4', 'audio/webm'].find((t) => MediaRecorder.isTypeSupported?.(t));
  const recorder = new MediaRecorder(stream, type ? { mimeType: type } : undefined);
  const chunks: Blob[] = [];
  recorder.addEventListener('dataavailable', (e) => {
    if (e.data.size) chunks.push(e.data);
  });
  recorder.start(250);
  return {
    stop: () =>
      new Promise<Blob>((resolve) => {
        recorder.addEventListener(
          'stop',
          () => {
            release();
            resolve(new Blob(chunks, { type: recorder.mimeType || type || 'audio/webm' }));
          },
          { once: true }
        );
        recorder.stop();
      }),
    cancel: () => {
      recorder.stop();
      release();
    },
  };
}

function wavRecorder(stream: MediaStream, release: () => void, listening: Listening = {}): Recording {
  const Context = window.AudioContext ?? (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
  const context = new Context();
  const source = context.createMediaStreamSource(stream);
  // ScriptProcessor is deprecated but universally available, and needs no separate worklet file
  // (which the page's CSP would have to allow).
  const processor = context.createScriptProcessor(4096, 1, 1);
  const parts: Float32Array[] = [];
  const analyser = context.createAnalyser();
  analyser.fftSize = 2048;
  const frame = new Float32Array(analyser.fftSize);
  const detect = listening.onPause ? pauseDetector({ ...listening, onLevel: undefined }, context.sampleRate) : null;
  // Whether anyone has spoken yet, for live transcripts.
  const speech = createVad({ sampleRate: context.sampleRate, pauseMs: 1000 });
  const ranges = listening.segment ? segments() : null;
  const session = ranges ? crypto.randomUUID() : '';
  let silero = true;
  let pending = Promise.resolve();
  const feed = (samples: Float32Array, speaking: boolean) => {
    if (!ranges) return;
    const audio = downsample(samples, context.sampleRate, WAV_RATE);
    pending = pending.then(async () => {
      const vad = silero ? await invoke<{ speaking: boolean; paused: boolean } | null>('chat_speech_activity', { stream: session, audio: Array.from(audio) }).catch(() => null) : null;
      silero = !!vad;
      ranges.push(audio, vad?.speaking ?? speaking, vad?.paused);
    });
  };
  let heard = false;
  let sound = false;
  let start = 0;
  let voiced = false;
  processor.onaudioprocess = (e) => {
    const samples = new Float32Array(e.inputBuffer.getChannelData(0));
    if (!ranges) parts.push(samples);
    listening.onPcm?.(samples, context.sampleRate);
    e.outputBuffer.getChannelData(0).fill(0);
    detect?.(samples);
    const state = speech.push(samples);
    // The segmenter counts its own trailing silence. Avoid adding the voice chat hangover.
    feed(samples, state.level > 0.045);
    if (state.speaking) heard = voiced = true;
    if (state.level > 0.045) sound = true;
    if (listening.onLevel) {
      analyser.getFloatTimeDomainData(frame);
      const rms = Math.sqrt(frame.reduce((sum, v) => sum + v * v, 0) / frame.length);
      listening.onLevel(Math.min(1, rms * 8));
    }
  };
  source.connect(analyser);
  analyser.connect(processor);
  if (context.state === 'suspended') void context.resume();
  // The processor only runs while connected to the output, but the microphone must never be
  // heard there (WebKit passes the input through): a muted gain node keeps the output silent.
  const mute = context.createGain();
  mute.gain.value = 0;
  processor.connect(mute);
  mute.connect(context.destination);
  const finish = () => {
    processor.onaudioprocess = null;
    if (ranges) void pending.then(() => (silero ? invoke('chat_speech_activity', { stream: session, audio: null }).catch(() => {}) : undefined));
    analyser.disconnect();
    processor.disconnect();
    mute.disconnect();
    source.disconnect();
    release();
    void context.close();
  };
  return {
    stop: async () => {
      finish();
      if (ranges) {
        await pending;
        return new Blob();
      }
      return encodeWav(downsample(concat(parts), context.sampleRate, WAV_RATE), WAV_RATE);
    },
    cancel: finish,
    phrases: ranges?.read,
    hasSound: () => sound,
    chunk: () => {
      if (!voiced) {
        start = parts.length;
        return null;
      }
      voiced = false;
      const offset = start;
      const samples = concat(parts.slice(start));
      // Revisit about one second of context. Without word timestamps we can only
      // safely replace a whole window, never infer overlap from matching words.
      if (samples.length >= 1.8 * context.sampleRate) start = parts.length;
      return { start: offset, wav: encodeWav(downsample(samples, context.sampleRate, WAV_RATE), WAV_RATE) };
    },
    peek: () => {
      const samples = downsample(concat(parts), context.sampleRate, WAV_RATE);
      return { wav: encodeWav(samples, WAV_RATE), seconds: samples.length / WAV_RATE, heard };
    },
  };
}

function concat(parts: Float32Array[]): Float32Array {
  const out = new Float32Array(parts.reduce((n, p) => n + p.length, 0));
  let offset = 0;
  for (const p of parts) {
    out.set(p, offset);
    offset += p.length;
  }
  return out;
}

/** Averages samples down to `to` Hz; speech models want 16 kHz. */
export function downsample(samples: Float32Array, from: number, to: number): Float32Array {
  if (to >= from) return samples;
  const ratio = from / to;
  const out = new Float32Array(Math.floor(samples.length / ratio));
  for (let i = 0; i < out.length; i++) {
    const start = Math.floor(i * ratio);
    const end = Math.min(samples.length, Math.floor((i + 1) * ratio));
    let sum = 0;
    for (let j = start; j < end; j++) sum += samples[j]!;
    out[i] = sum / Math.max(1, end - start);
  }
  return out;
}

/**
 * A microphone kept open for a whole voice conversation, recording one take per turn. Reopening
 * the device for every turn is slow, and some engines hand a new stream stale audio; one
 * continuous stream avoids both. Between takes the samples are dropped.
 */
export interface Microphone {
  label: string;
  /** Starts a new take, with level and pause callbacks. */
  listen(listening: Listening): void;
  /** Ends the take and returns it as WAV; the microphone stays open. */
  take(): Blob;
  /** Drops the current take without returning it. */
  idle(): void;
  close(): void;
}

export async function openMicrophone(device?: string): Promise<Microphone> {
  const stream = await openStream(device);
  const Context = window.AudioContext ?? (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
  const context = new Context();
  const source = context.createMediaStreamSource(stream);
  const processor = context.createScriptProcessor(4096, 1, 1);
  const mute = context.createGain();
  mute.gain.value = 0;
  let parts: Float32Array[] = [];
  let detect: ((samples: Float32Array) => void) | null = null;
  processor.onaudioprocess = (e) => {
    e.outputBuffer.getChannelData(0).fill(0);
    if (!detect) return;
    const samples = new Float32Array(e.inputBuffer.getChannelData(0));
    parts.push(samples);
    detect(samples);
  };
  source.connect(processor);
  processor.connect(mute);
  mute.connect(context.destination);
  return {
    label: stream.getAudioTracks()[0]?.label ?? '',
    listen(listening) {
      parts = [];
      const pause = pauseDetector(listening, context.sampleRate);
      detect = (samples) => {
        listening.onPcm?.(samples, context.sampleRate);
        pause(samples);
      };
      // Playing the answer can suspend or interrupt the context; listening needs it running.
      if (context.state !== 'running') void context.resume();
    },
    take() {
      detect = null;
      const wav = encodeWav(downsample(concat(parts), context.sampleRate, WAV_RATE), WAV_RATE);
      parts = [];
      return wav;
    },
    idle() {
      detect = null;
      parts = [];
    },
    close() {
      detect = null;
      processor.disconnect();
      mute.disconnect();
      source.disconnect();
      stream.getTracks().forEach((t) => t.stop());
      void context.close();
    },
  };
}
