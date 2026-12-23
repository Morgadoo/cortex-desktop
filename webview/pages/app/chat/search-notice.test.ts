import test from 'node:test';
import assert from 'node:assert/strict';
import { byTag, installFakeDom } from '../../../testing/fake-dom';
import type { Part } from '../core/api';
import { fromWikipedia, onlyWikipedia, searchFailed, searchNotice, withoutCode } from './search-notice';

const search = (output: string | null, isError: boolean): Part => ({ kind: 'tool', callId: 'a', name: 'web_search', arguments: {}, output, isError }) as Part;
const failed = search('[web-search-failed] The web search did not work: Bing sent a page about something else.', true);

test('the notice shows only when no search of the reply worked', () => {
  assert.equal(searchFailed([failed]), true);
  assert.equal(searchFailed([failed, search('{"results":[]}', false)]), false);
  assert.equal(searchFailed([search('Give a search query.', true)]), false);
  assert.equal(searchFailed([]), false);
});

test('the notice leads to the search setting, with the free key only outside Private', async () => {
  installFakeDom();
  let opened = 0;
  const open = () => void opened++;
  assert.equal(
    searchNotice([], open, async () => false),
    null
  );
  const notice = searchNotice([failed], open, async () => false)!;
  const onPrivate = searchNotice([failed], open, async () => true)!;
  await new Promise((done) => setTimeout(done, 0));
  assert.match(notice.textContent ?? '', /free search key/);
  assert.ok(!/free/.test(onPrivate.textContent ?? ''));
  byTag(notice, 'button')[0]!.fire('click');
  assert.equal(opened, 1);
  assert.equal(withoutCode('[web-search-failed] The web search did not work.'), 'The web search did not work.');
});

const wikipedia = search('{"query":"q","source":"wikipedia","results":[]}', false);

test('a search only Wikipedia answered is marked, with one quiet line and no error', async () => {
  installFakeDom();
  const web = search('{"query":"q","results":[]}', false);
  assert.equal(fromWikipedia(wikipedia), true);
  assert.equal(fromWikipedia(web), false);
  assert.equal(onlyWikipedia([failed, wikipedia]), true);
  assert.equal(onlyWikipedia([wikipedia, web]), false);
  assert.equal(
    searchNotice(
      [wikipedia, web],
      () => {},
      async () => false
    ),
    null
  );
  let opened = 0;
  const open = () => void opened++;
  const notice = searchNotice([failed, wikipedia], open, async () => false)!;
  const onPrivate = searchNotice([wikipedia], open, async () => true)!;
  await new Promise((done) => setTimeout(done, 0));
  assert.match(notice.textContent ?? '', /The search only looked in Wikipedia\. A free search key covers the whole web\./);
  assert.ok(!/did not work/.test(notice.textContent ?? ''));
  assert.ok(!notice.className.includes('error'));
  assert.match(onPrivate.textContent ?? '', /The search only looked in Wikipedia\./);
  // Pages may be read after the search, so the line speaks of the search alone, not of the answer.
  assert.ok(!/Only Wikipedia was used/.test(notice.textContent ?? ''));
  assert.ok(!/free/.test(onPrivate.textContent ?? ''));
  byTag(notice, 'button')[0]!.fire('click');
  assert.equal(opened, 1);
});

test('a search that failed beside one that worked still leads to the setting, quietly', async () => {
  installFakeDom();
  const web = search('{"query":"q","results":[]}', false);
  let opened = 0;
  const notice = searchNotice(
    [web, failed],
    () => void opened++,
    async () => false
  )!;
  await new Promise((done) => setTimeout(done, 0));
  assert.match(notice.textContent ?? '', /1 web search did not work\./);
  assert.ok(!notice.className.includes('error'));
  byTag(notice, 'button')[0]!.fire('click');
  assert.equal(opened, 1);
});
