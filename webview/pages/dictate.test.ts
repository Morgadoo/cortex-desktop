/** The dictation pill keeps what it may not send, until there is text or the person throws it away. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { FakeElement, installFakeDom } from '../testing/fake-dom';
import { installFakeMic, settled } from '../testing/fake-mic';

test('speech that stays here waits in the pill for Done, and Cancel throws it away', async () => {
  installFakeDom();
  const { mic, AudioContext } = installFakeMic();
  const ids = new Map(['pill', 'state', 'hint', 'level', 'done', 'cancel'].map((id) => [id, new FakeElement('div')]));
  for (const el of ids.values()) Object.assign(el.style, { width: '' });
  let load = () => {};
  Object.assign(document, { getElementById: (id: string) => ids.get(id), addEventListener: (_: string, run: () => void) => (load = run) });
  const sent: string[] = [];
  const inserted: string[] = [];
  let model = false;
  const handlers = new Map<string, (event: object) => void>();
  const invoke = async (command: string, args: { audio: string; text: string; place?: unknown }) => {
    if (command === 'dictation_prefs') return { shortcut: 'X', stopOnPause: false, holdToTalk: false };
    if (command === 'dictation_insert') return inserted.push(args.text);
    if (command !== 'chat_transcribe') return false;
    assert.equal(args.place, undefined, 'it belongs to no chat');
    sent.push(args.audio);
    if (!model) throw '[speech-stays] Private is on.';
    return 'Bom dia';
  };
  const listen = async (event: string, run: (event: object) => void) => handlers.set(event, run);
  Object.assign(globalThis, { window: { AudioContext, setTimeout: () => 0, __TAURI_INTERNALS__: { invoke, event: { listen } } } });
  await import('./dictate');
  const press = async (id: string) => {
    ids.get(id)!.fire('click');
    await settled();
  };
  load();
  await settled();
  mic.phrase();
  await press('done');
  assert.deepEqual([ids.get('hint')!.textContent, ids.get('pill')!.className], ['Private is on.', 'dictate-pill error']);
  model = true;
  await press('done');
  assert.deepEqual(inserted, ['Bom dia']);
  assert.equal(sent.length, 2);
  assert.ok(sent[0] && sent[0] === sent[1], 'the same recording');
  await press('done');
  assert.equal(sent.length, 2, 'what became text is not kept');

  model = false;
  handlers.get('dictation://start')!({});
  await settled();
  mic.phrase();
  await press('done');
  await press('cancel');
  await press('done');
  assert.equal(sent.length, 3);
  assert.equal(mic.open, 0);
});
