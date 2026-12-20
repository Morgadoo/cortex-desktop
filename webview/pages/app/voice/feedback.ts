/** Hardware choice and the lifetime of provisional composer text. */
export function silenceHint(show: (visible: boolean) => void) {
  let timer: ReturnType<typeof setTimeout>;
  const reset = () => {
    show(false);
    clearTimeout(timer);
    timer = setTimeout(() => show(true), 3000);
  };
  reset();
  return {
    level(value: number) {
      if (value > 0.045) reset();
    },
    stop: () => clearTimeout(timer),
  };
}

export function speechModel(ramMb: number, gpu: boolean, native: boolean): string {
  if (gpu || ramMb >= 16 * 1024) return native ? 'whisper-turbo-q5' : 'whisper-large-v3-turbo';
  return native ? 'whisper-small-q5' : 'whisper-base';
}

export function captions(chunk: () => { start: number; wav: Blob } | null, recognize: (audio: Blob) => Promise<string>, show: (text: string) => void) {
  let busy = false;
  let stopped = false;
  let words = '';
  let prefix = '';
  let lastStart = -1;
  return {
    stop: () => {
      stopped = true;
    },
    async tick() {
      if (busy || stopped) return;
      const audio = chunk();
      if (!audio) return;
      busy = true;
      try {
        const text = (await recognize(audio.wav)).trim();
        if (stopped || !text) return;
        if (audio.start !== lastStart) prefix = words;
        lastStart = audio.start;
        words = `${prefix} ${text}`.trim();
        show(words);
      } catch {
        // The final pass still covers this window and reports errors.
      } finally {
        busy = false;
      }
    },
  };
}

export type SpeechState = { state: 'cold' | 'loading' | 'ready' | 'error'; device: string };
export function micFeedback({ state, device }: SpeechState) {
  const title = state === 'ready' ? `Ready on ${device}` : state === 'loading' ? 'Loading the speech model…' : 'Dictate';
  return { title, ring: state };
}

export function shouldWarm(engine: string | undefined, startup: boolean, enabled = true) {
  return engine === 'builtin' && (!startup || enabled);
}
