import assert from 'node:assert/strict';
import test from 'node:test';
import { authorizeSpeech, extracted, medium, representation } from './attachment-receipt';
import { prepareFiles } from '../drafts';

const pending = new File(['synthetic'], 'recording.wav');
const audio = { pending, name: pending.name, text: '' };

test('receipts distinguish actual cut, search, images, references and pending media without reading', () => {
  const text = 'a'.repeat(400_000);
  const full = extracted('notes.docx', text, 'cut');
  assert.deepEqual(
    representation(full, () => false),
    ['Text']
  );
  const part = extracted(full.name, `${text}b`, 'cut');
  assert.equal(part.text, `${text}\ncut`);
  assert.deepEqual(
    representation(part, (n) => n > 20_000),
    ['Partial text (first 400,000 characters)', 'Uploads reference; sends text if storage fails']
  );
  const skip = () => assert.fail('unexpected text lookup');
  assert.equal(representation({ ...full, document: { documentId: 'd', libraryId: 'l' } }, skip)[0], 'Reference to content');
  assert.equal(representation({ ...full, image: { data: '', mediaType: 'image/png' } }, skip)[0], 'Image');
  assert.equal(representation(audio, skip)[0], 'Transcript on send');
  assert.equal(medium(new File([], 'clip.mp4')), 'video');
});

test('removal or navigation during a read, settings lookup or approval prevents transcription', async () => {
  for (const stop of ['read', 'lookup', 'prompt', 'deny', 'allow']) {
    const files = [audio];
    let active = true;
    const current = () => active && files.includes(audio);
    let requests = 0;
    const ready = await prepareFiles(
      files,
      async () => {
        if (stop === 'read') files.pop();
        const approval = await authorizeSpeech(
          current,
          async () => {
            assert.notEqual(stop, 'read');
            if (stop === 'lookup') active = false;
            return 'speech';
          },
          async (name) => {
            assert.equal(name, 'speech');
            if (stop === 'prompt') active = false;
            return stop !== 'deny';
          }
        );
        if (approval === null) return [];
        requests++;
        return [{ name: 'transcript', text: 'synthetic' }];
      },
      current
    );
    assert.equal(requests, Number(stop === 'allow'));
    assert.equal(!!ready, stop === 'allow');
  }
  assert.equal(
    await authorizeSpeech(
      () => true,
      async () => null,
      async () => assert.fail()
    ),
    ''
  );
});
