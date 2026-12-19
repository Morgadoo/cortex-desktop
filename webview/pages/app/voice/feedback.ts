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
  return native ? 'whisper-base-q5' : 'whisper-base';
}

export function captions(chunk: () => Blob | null, recognize: (audio: Blob) => Promise<string>, show: (text: string) => void) {
  let busy = false;
  let stopped = false;
  let words = '';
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
        const text = (await recognize(audio)).trim();
        if (stopped || !text) return;
        words = `${words} ${text}`.trim();
        show(words);
      } catch {
        // The final pass still covers this window and reports errors.
      } finally {
        busy = false;
      }
    },
  };
}
