import assert from 'node:assert/strict';
import test from 'node:test';
import { readySpeechModel, type SpeechDownload } from './speech-download';

function deps(accept: boolean, installed = false) {
  const asked: number[] = [];
  const downloaded: string[] = [];
  const all: SpeechDownload = {
    models: [{ id: 'turbo', kind: 'speech', installed, sizeMb: 574 }],
    pick: async () => 'turbo',
    ask: async (size) => {
      asked.push(size);
      return accept;
    },
    download: async (id) => void downloaded.push(id),
  };
  return { all, asked, downloaded };
}

test('the speech model is downloaded only after its size was agreed to', async () => {
  const no = deps(false);
  assert.equal(await readySpeechModel(no.all), false);
  assert.deepEqual(no.asked, [574]);
  assert.deepEqual(no.downloaded, []);
  const yes = deps(true);
  assert.equal(await readySpeechModel(yes.all), true);
  assert.deepEqual(yes.downloaded, ['turbo']);
  const there = deps(false, true);
  assert.equal(await readySpeechModel(there.all), true);
  assert.deepEqual(there.asked, []);
});
