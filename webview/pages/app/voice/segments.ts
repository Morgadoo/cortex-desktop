/** Split 16 kHz PCM at VAD boundaries without re-encoding earlier phrases. */
import { encodeWav } from './wav';
import type { Phrase } from './phrases';

const rate = 16000;
const limit = rate * 15;
export function segments() {
  const closed: Phrase[] = [];
  const buffer = new Float32Array(limit);
  let length = 0;
  let start = 0;
  let heard = false;
  let quiet = 0;
  function snapshot(final: boolean) {
    return { start, closed: final, wav: encodeWav(buffer.subarray(0, length), rate) };
  }
  function seal() {
    if (heard) closed.push(snapshot(true));
    start += length;
    length = quiet = 0;
    heard = false;
  }
  return {
    push(samples: Float32Array, speech: boolean, pause?: boolean) {
      let i = 0;
      while (i < samples.length) {
        const n = Math.min(limit - length, samples.length - i);
        buffer.set(samples.subarray(i, i + n), length);
        i += n;
        length += n;
        heard ||= speech;
        quiet = speech ? 0 : quiet + n;
        if (length === limit) seal();
      }
      if (heard && (pause ?? quiet >= rate / 2)) seal();
      // Keep onset context, even when the detector needs several frames to fire.
      if (!heard && length > rate / 2) {
        buffer.copyWithin(0, length - rate / 2, length);
        start += length - rate / 2;
        length = rate / 2;
      }
    },
    read(finish: boolean, preview: boolean) {
      if (finish) seal();
      const out = closed.splice(0);
      if (!out.length && preview && heard) out.push(snapshot(false));
      return out;
    },
  };
}
