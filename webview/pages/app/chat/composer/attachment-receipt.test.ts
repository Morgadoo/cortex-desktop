import assert from 'node:assert/strict';
import test from 'node:test';
import { authorizeSpeech, extracted, medium, recipientNames, representation, workbook } from './attachment-receipt';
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
  const says = 'Not all of this workbook is here: "A" (first 5000 of 12000 rows), "C" (could not be read).\n\nSheet "A" (CSV, first 5000 of 12000 rows):\n';
  const book = (csv: string) =>
    workbook('plan.xlsx', [
      ['A', csv, 'first 5000 of 12000 rows'],
      ['B', '2', null],
      ['C', '', 'could not be read'],
    ]);
  const rows = book('1');
  assert.equal(rows.text, `${says}1\n\nSheet "B" (CSV):\n2\n\nSheet "C" (CSV, could not be read):\n`);
  assert.deepEqual(
    representation(rows, () => false),
    ['Partial text (rows or sheets are missing)']
  );
  // The heading of C is cut with the rest; the first line still names it.
  const both = book(text);
  assert.ok(both.text.startsWith(says) && !both.text.includes('Sheet "C"'));
  assert.deepEqual(
    representation(both, () => false),
    ['Partial text (first 400,000 characters)', 'Partial text (rows or sheets are missing)']
  );
  const whole = workbook('plan.xlsx', [['A', '1', null]]);
  assert.equal(whole.text, 'Sheet "A" (CSV):\n1');
  assert.deepEqual(
    representation(whole, () => false),
    ['Text']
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

test('the chip of an attachment names the model as a person knows it, without the media type', () => {
  const picture = { name: 'note.jpg', text: '', image: { data: '', mediaType: 'image/jpeg' } };
  assert.deepEqual(
    representation(picture, () => false),
    ['Image']
  );
  const names: Record<string, string> = { 'openai/a-1': 'A 1', 'openai/b-2': 'B 2' };
  assert.equal(
    recipientNames('openai/a-1 · openai/b-2', (ref) => names[ref]!),
    'A 1 · B 2'
  );
});
