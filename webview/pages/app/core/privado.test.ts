import assert from 'node:assert/strict';
import test from 'node:test';
import { blockedSentence } from './privado';

test('a Privado refusal becomes one calm sentence; other errors are left alone', () => {
  const refusal = 'Error: [privado-blocked:web-search] Blocked by Privado: a web search would send your words to a search engine outside this computer.';
  assert.equal(blockedSentence(refusal), 'Blocked by Private: a web search would send your words outside this computer.');
  assert.match(blockedSentence('[privado-blocked:link-preview] …') ?? '', /^Blocked by Private: /);
  assert.equal(blockedSentence('[privado-blocked:program-download] …'), 'Blocked by Private: the program this tool needs would be downloaded from outside this computer.');
  assert.equal(blockedSentence('[privado-blocked:something-new] …'), 'Blocked by Private: this would leave this computer.');
  assert.equal(blockedSentence('HTTP 500'), null);
});
