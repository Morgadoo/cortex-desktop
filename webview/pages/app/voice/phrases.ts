/** Local dictation: each audio range has one final, independent of repeated words. */
import { joinWavs } from './wav';

export type Phrase = { start: number; wav: Blob; closed: boolean };
export type Recognize = (audio: Blob, live: boolean, history: string) => Promise<string>;

export function agreement(previous: string, next: string) {
  const a = previous.split(/\s+/);
  const b = next.split(/\s+/);
  let n = 0;
  while (n < b.length && a[n] === b[n]) n++;
  return b.slice(0, n).join(' ').length;
}

export function phrases(read: (finish: boolean, preview: boolean) => Phrase[], recognize: Recognize, show: (text: string, stable: number, final: boolean) => void) {
  let stopped = false;
  let finishing = false;
  let previewing = false;
  let failed = false;
  let generation = 0;
  let previous = '';
  let committed = '';
  let running: Promise<void> | undefined;
  const pending: Phrase[] = [];
  const history = () => Array.from(committed).slice(-150).join('');

  async function drain() {
    while (pending.length && !stopped) {
      const phrase = pending[0]!;
      const text = (await recognize(phrase.wav, false, history())).trim();
      if (stopped) return;
      pending.shift();
      committed = `${committed} ${text}`.trim();
      show(text, text.length, true);
    }
  }
  function flush() {
    return (running ??= drain().finally(() => {
      running = undefined;
    }));
  }
  async function tick(preview = true) {
    if (stopped || finishing) return;
    for (const phrase of read(false, preview && !previewing && !pending.length)) {
      if (phrase.closed) {
        generation++;
        previous = '';
        pending.push(phrase);
        continue;
      }
      if (previewing || pending.length || !preview) continue;
      previewing = true;
      const current = generation;
      try {
        const text = (await recognize(phrase.wav, true, history())).trim().replace(/\s+/g, ' ');
        if (stopped || finishing || current !== generation || !text) return;
        show(text, agreement(previous, text), false);
        previous = text;
      } catch {
        // Previews are optional. The final still has the original audio.
      } finally {
        previewing = false;
      }
    }
    if (pending.length && !running && !stopped && !failed) {
      await flush().catch(() => {
        failed = true;
      });
    }
  }
  return {
    tick,
    cancel() {
      stopped = true;
      pending.length = 0;
    },
    /** What was said and is not text yet. */
    unheard: () => joinWavs(pending.map((p) => p.wav)),
    async finish() {
      if (stopped || finishing) return '';
      finishing = true;
      pending.push(...read(true, false));
      if (running) await running.catch(() => {});
      // After a failure it can be asked for again: what is pending is still here.
      if (pending.length && !stopped) await flush().finally(() => (finishing = !pending.length));
      return stopped ? '' : committed;
    },
  };
}
