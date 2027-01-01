/** What went wrong in a step: the app's own sentences, and not what follows them for the assistant. */
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { byTag, installFakeDom } from '../../../testing/fake-dom';
import { ownWords } from './run-output';

installFakeDom();
const sentences = (output: string) =>
  byTag(ownWords(output), 'p').map((p) => {
    // In a step only the text right under the mark is translated (`walkAppText` in core/i18n.ts).
    assert.ok(p.classList.contains('app-text'), "the sentence itself is marked as the app's");
    return p.textContent;
  });

test('a connection that is off says where to turn it on, in the words that the backend uses', () => {
  const errors = readFileSync('src-tauri/crates/cortex-tools/src/error.rs', 'utf8');
  const said = errors.match(/#\[error\("([^"]+)"\)\]\s*ConnectorDisabled/)![1]!;
  assert.deepEqual(sentences(`${said} Only the user can do that: say so, and do not retry it.`), [said]);
  assert.match(said, /turn it on in Connections/);
  const catalog = JSON.parse(readFileSync('src-tauri/i18n/catalog.json', 'utf8')) as string[];
  assert.ok(catalog.includes(said), 'it is translated');
});

test('a search that failed keeps its reasons, and the words of another program stay as they are', () => {
  assert.equal(sentences('[web-search-failed] The web search did not work: DuckDuckGo asked for a robot check.').length, 1);
  assert.equal(ownWords('No such file'), null);
});
