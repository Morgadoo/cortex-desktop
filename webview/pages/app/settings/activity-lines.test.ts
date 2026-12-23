/** What the plain activity log says of a line: the recipient, the kind of data, and what it does not know. */
import assert from 'node:assert/strict';
import test from 'node:test';
import type { ActivityLine, ProviderView } from '../core/generated/ipc';
import { lineFacts } from './activity-lines';

const providers = [{ vendor: 'openai', label: 'OpenAI', local: false, ready: true, settings: { baseUrl: 'https://models.example.org/v1' } }] as ProviderView[];
const line = (over: Partial<ActivityLine>) => ({ kind: 'message', temporary: false, to: [], files: [], filesUnrecorded: false, images: 0, searches: [], pages: [], connections: [], refused: false, ...over }) as ActivityLine;

test('a message with a file names the server, the message and the file', () => {
  const facts = lineFacts(line({ to: [{ vendor: 'openai', host: 'models.example.org', hostRecorded: true }], files: ['q1.csv'] }), providers);
  assert.deepEqual(facts, ['Sent to models.example.org: your message and what was said before it in the chat.', 'Files sent: q1.csv']);
});

test('an old entry is not named after a vendor it may not have gone to, nor shown as complete', () => {
  const facts = lineFacts(line({ to: [{ vendor: 'openai', host: null, hostRecorded: false }], filesUnrecorded: true, searches: [{ words: null, services: [] }] }), providers);
  assert.deepEqual(facts, ['Sent to a compatible service. Its address was not recorded.', 'Whether files went with it was not recorded.', 'Searched the web.', 'The words are not shown for this entry.']);
});

test('a temporary chat shows no words', () => {
  const facts = lineFacts(line({ temporary: true, searches: [{ words: null, services: ['Bing', 'DuckDuckGo'] }] }), providers);
  assert.deepEqual(facts, ['Searched Bing, DuckDuckGo.', 'The words of a temporary chat are not kept.']);
});

test('a model on this computer sends nothing', () => {
  assert.deepEqual(lineFacts(line({}), providers), ['Nothing was sent to another computer: the model is on this one.']);
});

test('a server on this computer is called that, and only when the address is this computer', () => {
  const to = (host: string) => lineFacts(line({ to: [{ vendor: 'openai', host, hostRecorded: true }] }), providers)[0] ?? '';
  for (const host of ['127.0.0.1', '127.8.0.1', 'localhost', '[::1]', '::1']) assert.equal(to(host), 'Sent to a server on this computer: your message and what was said before it in the chat.', host);
  for (const host of ['127.0.0.1.example.org', 'localhost.example.org', '192.168.1.5', '10.0.0.1', '0.0.0.0']) assert.ok(to(host).startsWith(`Sent to ${host}:`), host);
  assert.deepEqual(lineFacts(line({ kind: 'service', about: 'transcription', pages: ['127.0.0.1'] }), providers), ['Sent to a server on this computer.']);
  assert.deepEqual(lineFacts(line({ kind: 'service', about: 'transcription', pages: ['voice.example.org'] }), providers), ['Sent to voice.example.org.']);
  assert.deepEqual(lineFacts(line({ to: [{ vendor: 'openai', host: 'x.org', hostRecorded: true }], searches: [{ words: 'tea', services: ['localhost'] }] }), providers)[1], 'Searched for “tea” with a server on this computer.');
});
