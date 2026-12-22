import test from 'node:test';
import assert from 'node:assert/strict';
import { byTag, installFakeDom } from '../../../testing/fake-dom';
import type { Part } from '../core/api';
import { searchFailed, searchNotice, withoutCode } from './search-notice';

const search = (output: string | null, isError: boolean): Part => ({ kind: 'tool', callId: 'a', name: 'web_search', arguments: {}, output, isError }) as Part;
const failed = search('[web-search-failed] The web search did not work: Bing sent a page about something else.', true);

test('the notice shows only when no search of the reply worked', () => {
  assert.equal(searchFailed([failed]), true);
  assert.equal(searchFailed([failed, search('{"results":[]}', false)]), false);
  assert.equal(searchFailed([search('Give a search query.', true)]), false);
  assert.equal(searchFailed([]), false);
});

test('the notice leads to the search setting and the mark is not shown', () => {
  installFakeDom();
  let opened = 0;
  assert.equal(
    searchNotice([], () => opened++),
    null
  );
  const notice = searchNotice([failed], () => opened++)!;
  assert.match(notice.textContent ?? '', /The web search did not work/);
  byTag(notice, 'button')[0]!.fire('click');
  assert.equal(opened, 1);
  assert.equal(withoutCode('[web-search-failed] The web search did not work.'), 'The web search did not work.');
});
