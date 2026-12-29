/** One local recording, compared across installed engines without changing provider settings. */
import { listen } from '../../../shared/tauri';
import { call, reported, shown } from '../core/call';
import { blobToBase64, fileSize } from '../core/format';
import { showAdvanced } from '../core/prefs';
import { clear, h } from '../ui/h';
import { button } from '../ui/ui';
import { downloadEnded, downloadRing } from '../ui/download-ring';
import type { SttSettings } from '../voice/audio';
import { startRecording, type Recording } from '../voice/dictation';
import type { LocalModel } from './local-models';
import { formatNumber } from '../core/locale';

interface Result {
  id: string;
  device: string;
  seconds: number;
  factor: number;
  text: string | null;
}

export function speechChoice(settings: SttSettings): HTMLElement {
  const select = h('select', { class: 'input', 'aria-label': 'Model' });
  const controls = h('div');
  const results = h('div', { 'aria-live': 'polite' });
  const choose = (id: string) => {
    settings.model = select.value = id;
    draw();
  };
  const device = h('select', { class: 'input' }, h('option', { value: 'automatic' }, 'Automatic'), ...['GPU', 'NPU', 'CPU'].map((name) => h('option', { value: name.toLowerCase() }, name)));
  device.value = settings.device ?? 'automatic';
  device.onchange = () => {
    settings.device = device.value as NonNullable<SttSettings['device']>;
  };
  const advanced = showAdvanced.get();
  const startup = h('input', { type: 'checkbox', checked: settings.loadAtStart !== false });
  startup.onchange = () => {
    settings.loadAtStart = startup.checked;
  };
  const idle = h('select', { class: 'input' }, ...[1, 5, 10, 30].map((n) => h('option', { value: String(n) }, `${n} min`)), h('option', { value: '0' }, 'Keep loaded'));
  idle.value = String(settings.idleMinutes ?? 10);
  idle.onchange = () => {
    settings.idleMinutes = Number(idle.value);
  };
  let models: LocalModel[] = [];
  // Automatic names no model: with none here yet, this is the one its button downloads.
  let recommended = '';
  const compare = comparison(settings, results, choose, () => models);
  const draw = () => {
    const model = models.find((m) => m.id === select.value);
    const wanted = model ?? (models.some((m) => m.installed) ? undefined : models.find((m) => m.id === recommended));
    const missing = wanted && !wanted.installed;
    clear(
      controls,
      model ? h('p', { class: 'muted small' }, h('span', {}, model.note), ' · ', h('span', {}, 'Multilingual, including Portuguese'), model.speechDevice ? ` · ${model.speechDevice}` : '') : null,
      missing ? button({ label: wanted.downloading ? 'Cancel' : model ? 'Download' : `Download the speech model (${fileSize(wanted.sizeMb * 1_000_000)})`, onClick: () => void download(wanted).catch(shown) }) : null
    );
    compare.disabled = !models.some((m) => m.installed);
  };
  const load = async () => {
    models = (await call<LocalModel[]>('chat_local_models')).filter((m) => m.kind === 'speech');
    recommended = await call<string>('chat_speech_recommendation').catch(() => '');
    clear(
      select,
      h('option', { value: '' }, 'Automatic'),
      models.map((m) => h('option', { value: m.id }, `${m.name} · ${fileSize(m.sizeMb * 1_000_000)}${m.installed ? ' ✓' : ''}`))
    );
    select.value = models.some((m) => m.id === settings.model) ? settings.model : '';
    draw();
  };
  const download = async (model: LocalModel) => {
    if (model.downloading) return call('chat_cancel_local_model', { id: model.id });
    model.downloading = true;
    draw();
    const ring = downloadRing(model.name);
    controls.append(ring.el);
    const stop = await listen<{ id: string; done: number; total: number }>('local-model-progress', (p) => {
      if (p.id === model.id) ring.update(p.done, p.total);
    });
    try {
      await call('chat_download_local_model', { id: model.id });
    } finally {
      stop();
      downloadEnded(model.id);
      await load();
    }
  };
  select.onchange = () => choose(select.value);
  void load().catch(shown);
  return h(
    'div',
    { class: 'field' },
    h('label', { class: 'field-label' }, 'Model'),
    select,
    controls,
    h('small', { class: 'field-hint' }, 'Download the model, then save to use it for dictation and voice chat.'),
    advanced ? h('label', {}, 'Device', device) : null,
    advanced ? h('label', {}, startup, 'Load at start') : null,
    advanced ? h('label', {}, 'Unload after inactivity', idle) : null,
    advanced ? h('p', { class: 'muted small' }, 'For faster dictation, use Whisper Turbo Q5 on GPU or Parakeet v3 int8 on CPU.') : null,
    advanced ? h('details', {}, h('summary', {}, 'Compare models'), h('p', { class: 'muted small' }, 'Record up to 25 seconds. Each installed model hears the same phrase. Audio stays in memory.'), compare, results) : null
  );
}

function comparison(settings: SttSettings, results: HTMLElement, choose: (id: string) => void, models: () => LocalModel[]) {
  let recording: Recording | undefined;
  let timer: number;
  const record = button({ label: 'Record a phrase', disabled: true });
  const reset = () => {
    window.clearInterval(timer);
    recording = undefined;
    record.disabled = false;
    clear(record, 'Record a phrase');
  };
  const finish = async () => {
    if (!recording) return;
    window.clearInterval(timer);
    record.disabled = true;
    const take = recording;
    recording = undefined;
    clear(record, 'Comparing models…');
    try {
      const audio = await blobToBase64(await take.stop());
      const rows = await call<Result[]>('chat_compare_speech', { audio, language: settings.language });
      clear(
        results,
        h('p', { class: 'muted small' }, 'Time includes loading. A real-time factor below 1 means faster than playback.'),
        rows.map((r) => {
          const model = models().find((m) => m.id === r.id);
          if (model && r.text !== null) model.speechDevice = r.device;
          return h(
            'div',
            { class: 'field' },
            h('strong', {}, model?.name ?? r.id),
            h('small', {}, `${r.device} · ${formatNumber(r.seconds, 2, true)} s · RTF ${formatNumber(r.factor, 2, true)}`),
            r.text === null ? h('p', {}, 'Transcription failed.') : h('p', { class: 'no-translate' }, r.text),
            r.text !== null ? button({ label: 'Use this model', onClick: () => choose(r.id) }) : null
          );
        })
      );
    } finally {
      reset();
    }
  };
  record.onclick = async () => {
    if (recording) return finish().catch(shown);
    record.disabled = true;
    clear(results);
    try {
      const take = await reported(startRecording());
      if (!record.isConnected || !take.peek) {
        take.cancel();
        clear(results, 'WAV recording is unavailable.');
        reset();
        return;
      }
      recording = take;
      record.disabled = false;
      clear(record, 'Stop and compare');
      const start = performance.now();
      timer = window.setInterval(() => {
        if (!record.isConnected || !record.closest('details')?.open) {
          take.cancel();
          reset();
        } else if (performance.now() - start >= 25000) void finish().catch(shown);
      }, 200);
    } catch {
      reset();
    }
  };
  return record;
}
