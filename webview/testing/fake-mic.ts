/** A microphone that hears what the test says: no device, no Web Audio. */

type Process = (e: { inputBuffer: { getChannelData(): Float32Array }; outputBuffer: { getChannelData(): Float32Array } }) => void;

const RATE = 16_000;

/** Installs it; `phrase` is one second of a voice and then silence, and `open` counts the microphones in use. */
export function installFakeMic() {
  const processors: { onaudioprocess: Process | null }[] = [];
  const mic = {
    open: 0,
    phrase() {
      const at = (seconds: number, loud: number) => Float32Array.from({ length: RATE * seconds }, (_, i) => loud * Math.sin((2 * Math.PI * 200 * i) / RATE));
      for (const block of [at(0.2, 0.001), at(1, 0.5), at(4, 0.001)]) {
        const buffer = { getChannelData: () => block.slice() };
        for (const p of [...processors]) p.onaudioprocess?.({ inputBuffer: buffer, outputBuffer: buffer });
      }
    },
  };
  const node = () => ({ connect() {}, disconnect() {}, gain: { value: 0 }, fftSize: 0, getFloatTimeDomainData() {} });
  class AudioContext {
    state = 'running';
    sampleRate = RATE;
    destination = node();
    createMediaStreamSource = node;
    createGain = node;
    createAnalyser = node;
    createScriptProcessor() {
      const processor = { ...node(), onaudioprocess: null as Process | null };
      processors.push(processor);
      return processor;
    }
    async close() {}
    async resume() {}
  }
  const getUserMedia = async () => {
    mic.open++;
    const track = { label: 'Fake', stop: () => void mic.open-- };
    return { getTracks: () => [track], getAudioTracks: () => [track] };
  };
  Object.defineProperty(globalThis, 'navigator', { value: { mediaDevices: { getUserMedia } }, configurable: true });
  return { mic, AudioContext };
}

/** Lets what is under way end. */
export const settled = () => new Promise((resolve) => setTimeout(resolve, 20));
