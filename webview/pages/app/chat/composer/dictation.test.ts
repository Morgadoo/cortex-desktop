/** Starting to dictate where what is said stays here: the model here, and a download only after a yes. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { installFakeDom } from '../../../../testing/fake-dom';
import { installFakeMic, settled } from '../../../../testing/fake-mic';
import type { Composer } from './composer';

async function start(stays: boolean, agree: boolean) {
  installFakeDom();
  const { mic, AudioContext } = installFakeMic();
  const dialogs: string[] = [];
  const body = {
    append(el: { textContent: string; className: string }) {
      if (!el.className.includes('modal-backdrop')) return;
      dialogs.push(el.textContent);
      const find = (n: { childNodes?: unknown[]; className?: string; fire?(t: string): void }, name: string): typeof n | undefined => (n.className?.includes(name) ? n : n.childNodes?.map((c) => find(c as typeof n, name)).find(Boolean));
      setTimeout(() => find(el as never, agree ? 'btn-primary' : 'btn-secondary')?.fire?.('click'));
    },
  };
  Object.assign(document, { querySelector: () => null, querySelectorAll: () => [], addEventListener() {}, removeEventListener() {}, activeElement: null, body, nodeType: 9, implementation: {} });
  const plain = document.createElement.bind(document);
  const createElement = (tag: string) => Object.assign(plain(tag), { querySelector: () => null, querySelectorAll: () => [] });
  Object.assign(document, { createElement });
  const asked: [string, { place?: unknown }][] = [];
  const answers: Record<string, unknown> = {
    chat_audio_settings: { stays, attachmentDestination: null, providerSpeechModel: null, settings: { stt: { engine: 'openai', baseUrl: 'https://voice.example.org/v1' } } },
    chat_local_models: [{ id: 'whisper-base', kind: 'speech', installed: false, sizeMb: 60 }],
  };
  const invoke = async (command: string, args: { place?: unknown }) => {
    asked.push([command, args]);
    return answers[command] ?? null;
  };
  const Shared = {
    HTMLElement: class {},
    ResizeObserver: class {
      observe() {}
      disconnect() {}
    },
  };
  // The sanitiser that the composer imports sets itself up while it loads.
  const window = { document, Element: class {}, AudioContext, setTimeout: () => 0, clearTimeout() {}, addEventListener() {}, matchMedia: () => ({ matches: true }), __TAURI_INTERNALS__: { invoke } };
  Object.assign(globalThis, { window, matchMedia: window.matchMedia, localStorage: { getItem: () => null }, ...Shared });
  const { Composer: Real } = await import('./composer');
  await import('./dictation');
  const textarea = { value: '', selectionStart: 0, selectionEnd: 0, setRangeText() {} };
  const composer = Object.assign(Object.create(Real.prototype), {
    conversationId: 'closed',
    attachments: [],
    textarea,
    el: { isConnected: true },
    liveEl: document.createElement('div'),
    focus() {},
    renderBar() {},
    autosize() {},
  }) as Composer;
  await composer.toggleDictation();
  await settled();
  const commands = asked.map(([name]) => name);
  const result = { mic: mic.open, commands, dialogs, local: composer.localDictation, place: asked.find(([name]) => name === 'chat_audio_settings')?.[1].place };
  composer.cancelDictation();
  return result;
}

test('where speech stays here, dictation asks before a download, and a no downloads and records nothing', async () => {
  const no = await start(true, false);
  assert.deepEqual(no.place, { chat: 'closed', project: null, text: '\n' });
  assert.match(no.dialogs[0] ?? '', /stays on this computer/);
  assert.ok(!no.commands.includes('chat_download_local_model'));
  assert.equal(no.mic, 0);
  const yes = await start(true, true);
  assert.ok(yes.commands.includes('chat_download_local_model'));
  assert.deepEqual([yes.mic, yes.local], [1, true]);
});

test('an ordinary chat records for the service that was chosen, and nothing is asked', async () => {
  const open = await start(false, false);
  assert.deepEqual([open.mic, open.local, open.dialogs], [1, false, []]);
});
