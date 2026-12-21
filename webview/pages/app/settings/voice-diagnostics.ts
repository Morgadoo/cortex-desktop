/** Local hands-free measurements, refreshed when the disclosure opens. */
import { h } from '../ui/h';
import { voiceLatency, type Stage } from '../voice/latency';

const labels: Record<Stage, string> = {
  pause: 'End of speech to confirmation',
  transcription: 'Confirmation to transcript',
  response: 'Transcript to first reply text',
  tools: 'First tool activity',
  synthesis: 'Speech synthesis to playback',
  total: 'End of speech to first sound',
};

export function voiceDiagnostics() {
  const body = h('tbody');
  const ms = (value?: number) => (value === undefined ? '—' : String(Math.round(value)));
  const refresh = () => {
    body.replaceChildren(...voiceLatency.summary().map(({ stage, count, p50, p95 }) => h('tr', {}, h('th', { scope: 'row' }, labels[stage]), h('td', {}, String(count)), h('td', {}, ms(p50)), h('td', {}, ms(p95)))));
  };
  const reset = () => {
    voiceLatency.reset();
    refresh();
  };
  return h(
    'details',
    { class: 'voice-diagnostics', on: { toggle: refresh } },
    h('summary', {}, 'Advanced: voice diagnostics'),
    h('p', { class: 'muted small' }, 'Times in milliseconds for the last 100 completed turns. Only timings are kept, in memory until you close the window.'),
    h('table', {}, h('thead', {}, h('tr', {}, h('th', {}, 'Stage'), h('th', {}, 'Samples'), h('th', {}, 'p50'), h('th', {}, 'p95'))), body),
    h('button', { type: 'button', class: 'btn btn-secondary', on: { click: reset } }, 'Reset measurements')
  );
}
