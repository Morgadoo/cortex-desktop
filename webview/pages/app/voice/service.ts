/** One local WebSocket per take. A null result asks the caller to use the original WAV. */
import { invoke } from '../core/call';
import { interfaceLanguage } from '../core/i18n';
import { audioSettings } from './audio';
import { downsample } from './dictation';

export function speechStream(display: (text: string) => void) {
  const settings = audioSettings?.stt;
  if (!settings?.service || settings.engine !== 'builtin' || (settings.model && !settings.model.startsWith('whisper-'))) return null;
  let socket: WebSocket | undefined;
  let closed = false;
  let ending = false;
  let completed = '';
  const queue: Int16Array<ArrayBuffer>[] = [];
  let resolve!: (value: string | null) => void;
  const result = new Promise<string | null>((done) => (resolve = done));
  const close = (text: string | null = null) => {
    closed = true;
    queue.length = 0;
    resolve(text);
    socket?.close();
  };
  const flush = () => {
    if (socket?.readyState !== WebSocket.OPEN || closed) return;
    for (const pcm of queue.splice(0)) socket.send(pcm);
    if (ending) socket.send('end');
  };
  void invoke<[number, string]>('chat_speech_service')
    .then(([port, token]) => {
      if (closed) return;
      const ws = new WebSocket(['ws://127.0.0.1:', port, '/v1/audio/stream'].join(''), ['speech', token]);
      socket = ws;
      ws.onopen = () => {
        const language = settings.language.split(/[-_]/)[0] || (interfaceLanguage().startsWith('pt') ? 'pt' : '');
        if (language) ws.send(language);
        flush();
      };
      ws.onclose = ws.onerror = () => close();
      ws.onmessage = ({ data }) => {
        if (closed) return;
        const event = JSON.parse(data);
        if (event.type === 'done') return close(completed || null);
        const text = [completed, event.text].filter(Boolean).join(' ');
        if (event.type === 'final') completed = text;
        if (!ending && text) display(text);
      };
    })
    .catch(() => close());
  return {
    onPcm(samples: Float32Array, rate: number) {
      if (closed || ending) return;
      if (queue.length > 60 || (socket?.bufferedAmount ?? 0) > 320000) return close();
      queue.push(Int16Array.from(downsample(samples, rate, 16000), (s) => Math.max(-1, Math.min(1, s)) * 32767));
      flush();
    },
    cancel: () => close(),
    finish() {
      ending = true;
      flush();
      const timeout = setTimeout(() => close(), 10000);
      return result.finally(() => clearTimeout(timeout));
    },
  };
}
