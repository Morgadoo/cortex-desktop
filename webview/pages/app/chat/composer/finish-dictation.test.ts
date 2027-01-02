/** Exercise the real composer finish handler without microphone or model access. */
import test from 'node:test';
import assert from 'node:assert/strict';
import type { Composer } from './composer';
import { type FakeElement, installFakeDom } from '../../../../testing/fake-dom';
import { state } from '../../core/state';
import { draftAttachments } from '../drafts';
import { finishDictation, mistralDictation, streams } from './finish-dictation';
import { speechPlace } from './hear';

function recording() {
  const events: string[] = [];
  let resolve!: (text: string) => void;
  const final = new Promise<string>((done) => {
    resolve = done;
  });
  const composer = {
    el: { isConnected: true },
    dictated: {},
    conversationId: 'original',
    draftKey: 'original',
    textarea: { value: '' },
    quote: null,
    attachments: [],
    recorder: {
      stop: async () => {
        events.push('stop');
        return new Blob();
      },
    },
    phrases: { finish: () => final },
    focus() {},
    renderBar() {},
    endLive() {
      events.push('end');
    },
    submit() {
      events.push('send');
    },
  } as unknown as Composer;
  return { composer, events, resolve };
}

test('Send and Enter during one recording submit exactly once after the final', async () => {
  const { composer, events, resolve } = recording();
  const click = finishDictation.call(composer, true);
  await finishDictation.call(composer, true);
  assert.equal(composer.transcribing, true);
  assert.deepEqual(events, ['stop']);
  resolve('text');
  await click;
  assert.deepEqual(events, ['stop', 'end', 'send']);
  assert.equal(composer.transcribing, false);
});
test('A streamed take commits the service final once and closes before sending', async () => {
  const { composer, events } = recording();
  composer.phrases = null;
  const take = { stop: async () => new Blob([new Uint8Array(2000)]), cancel() {} };
  composer.recorder = take;
  assert.ok(composer.dictated);
  composer.dictated.commit = (text) => events.push(text);
  streams.set(take, {
    onPcm() {},
    finish: async () => 'service final',
    cancel: () => events.push('close'),
  });
  await finishDictation.call(composer, true);
  assert.deepEqual(events, ['service final', 'close', 'end', 'send']);
});

test('Stop and a chat switch both prevent submission', async () => {
  for (const send of [false, true]) {
    const { composer, events, resolve } = recording();
    const done = finishDictation.call(composer, send);
    if (send) composer.conversationId = 'different';
    resolve('text');
    await done;
    assert.deepEqual(events, ['stop', 'end']);
  }
});

/** A recording of a service elsewhere that the backend answers with `answer`. */
function unheard(answer: (approved?: string) => Promise<string>) {
  installFakeDom();
  const shown: string[] = [];
  Object.assign(document, { querySelector: () => null, querySelectorAll: () => [], body: { append: (el: FakeElement) => void shown.push(el.textContent) } });
  const places: unknown[] = [];
  const invoke = (command: string, args: { place: unknown; approved?: string }) => {
    assert.equal(command, 'chat_transcribe');
    places.push(args.place);
    return answer(args.approved);
  };
  Object.assign(globalThis, { window: { setTimeout: () => 0, clearTimeout() {}, __TAURI_INTERNALS__: { invoke } } });
  const { composer } = recording();
  const take = new Blob([new Uint8Array(2000).fill(7)], { type: 'audio/wav' });
  let offered = 0;
  Object.assign(composer, { phrases: null, recorder: { stop: async () => take, cancel() {} }, liveEl: { replaceChildren() {} }, renderChips() {}, speechModel: async () => !!++offered });
  return { composer, take, shown, places, offered: () => offered };
}

const STAYS = () => Promise.reject('[speech-stays] This is confidential.');

test('A recording that stays here unheard waits in its draft, says why and offers a model', async () => {
  const { composer, take, shown, offered } = unheard(STAYS);
  await finishDictation.call(composer, true);
  const [kept, ...others] = composer.attachments;
  assert.equal(others.length, 0);
  assert.equal(kept?.name, 'recording.wav');
  assert.deepEqual(await kept?.pending?.arrayBuffer(), await take.arrayBuffer());
  assert.deepEqual([shown, offered()], [['This is confidential.'], 1]);
});

test('Mistral approval belongs to this take and its text waits for review', async () => {
  const destination = 'mistral/stt · https://api.mistral.ai';
  const events: string[] = [];
  const { composer } = unheard(async (approved) => {
    assert.equal(approved, destination);
    return 'Lisboa';
  });
  assert.ok(composer.recorder && composer.dictated);
  mistralDictation.set(composer.recorder, destination);
  composer.dictated.commit = (text) => events.push(text);
  Object.assign(composer, { submit: () => events.push('send') });
  await finishDictation.call(composer, true);
  assert.deepEqual(events, ['Lisboa']);
});

test('Of a take in phrases, only what is not text yet waits', async () => {
  const { composer } = unheard(STAYS);
  const rest = new Blob(['rest'], { type: 'audio/wav' });
  Object.assign(composer, { phrases: { finish: STAYS, unheard: () => rest }, recorder: { stop: async () => new Blob(), cancel() {} } });
  await finishDictation.call(composer, true);
  assert.equal(await composer.attachments[0]?.pending?.text(), 'rest');
});

test('It waits in the chat it was said in after a move to another, and Esc throws it away', async () => {
  for (const moved of [true, false]) {
    draftAttachments.clear();
    const { composer, shown } = unheard(async () => {
      if (moved) Object.assign(composer, { conversationId: 'other', draftKey: 'other' });
      composer.dictated = null;
      return STAYS();
    });
    await finishDictation.call(composer, true);
    assert.equal(composer.attachments.length, 0);
    assert.equal(draftAttachments.get('original')?.length ?? 0, moved ? 1 : 0);
    assert.equal(shown.length, moved ? 1 : 0);
  }
});

test('A failure of a service in an ordinary chat keeps its sentence and no recording', async () => {
  const { composer, shown, offered } = unheard(() => Promise.reject('HTTP 500'));
  await finishDictation.call(composer, true);
  assert.deepEqual([composer.attachments.length, offered()], [0, 0]);
  assert.match(shown[0] ?? '', /^The speech service failed/);
});

test('Speech goes with its chat, the project of a new one and what the draft refers to', async () => {
  const id = '01890a5d-ac96-774b-bcce-b302099a8057';
  const { composer, places } = unheard(STAYS);
  composer.textarea.value = 'Like this:';
  composer.quote = 'said before';
  composer.attachments = [
    { name: 'Plan', text: '', ref: { tag: 'chat', id: 'closed', title: 'Plan' } },
    { name: 'note.txt', text: '', document: { libraryId: id, documentId: id } },
    { name: 'pasted', text: 'See <chat id="closed"/>' },
  ] as Composer['attachments'];
  const text = `said before\nLike this:\n<chat id="closed" title=""/>\n<document library="${id}" id="${id}" title=""/>\nSee <chat id="closed"/>`;
  await finishDictation.call(composer, false);
  assert.deepEqual(places, [{ chat: 'original', project: null, text }]);
  state.view = { kind: 'home', projectId: 'p1' };
  composer.conversationId = null;
  composer.attachments = [];
  composer.quote = null;
  assert.deepEqual(speechPlace(composer), { chat: null, project: 'p1', text: '\nLike this:' });
});
