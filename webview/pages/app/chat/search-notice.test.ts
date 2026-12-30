import test from 'node:test';
import assert from 'node:assert/strict';
import { byTag, installFakeDom } from '../../../testing/fake-dom';
import type { Part } from '../core/api';
import { fromWikipedia, nothingRead, onlyWikipedia, searchFailed, searchNotice, searchReasons, withoutCode } from './search-notice';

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
  assert.match(notice.textContent ?? '', /No web pages were used\. A free search key/);
  assert.ok(!notice.className.includes('error'));
  assert.ok(!/free/.test(onPrivate.textContent ?? ''));
  byTag(notice, 'button')[0]!.fire('click');
  assert.equal(opened, 1);
});

test('the step gives the reason to the person and leaves out what the model is told', () => {
  const output = '[web-search-failed] The web search did not work: Bing could not be reached. There are no results to cite. Tell the user in one short sentence.';
  assert.equal(withoutCode(output), 'The web search did not work: Bing could not be reached.');
  assert.equal(withoutCode('edit failed. There are no results to cite.'), 'edit failed. There are no results to cite.');
});

test('each reason of a failed search is a sentence of the interface', () => {
  const said = (why: string) => searchReasons(`[web-search-failed] The web search did not work: ${why} There are no results to cite. Tell the user.`);
  assert.deepEqual(said('Bing asked for a robot check; DuckDuckGo refused the search (HTTP 403).'), ['Bing wanted to check that you are not a robot.', 'DuckDuckGo refused the search (HTTP 403).']);
  assert.deepEqual(said('Bing could not be reached; DuckDuckGo returned no results.'), ['Bing could not be reached.', 'DuckDuckGo returned no results.']);
  assert.deepEqual(said('there is no connection to the internet.'), ['There is no connection to the internet.']);
  assert.deepEqual(said('Bing: operation timed out.'), ['Bing: operation timed out']);
  assert.equal(searchReasons('edit failed.'), null);
});

test('without a connection the notice names it, and offers no key', async () => {
  installFakeDom();
  const offline = search('[web-search-failed] The web search did not work: there is no connection to the internet. There are no results to cite. Tell the user.', true);
  const notice = searchNotice(
    [offline, offline],
    () => {},
    async () => false
  )!;
  await new Promise((done) => setTimeout(done, 0));
  assert.match(notice.textContent ?? '', /no connection to the internet/);
  assert.equal(byTag(notice, 'button').length, 0);
  assert.match(searchNotice([offline, failed])!.textContent ?? '', /Web search settings/);
});

test('links in an answer that read nothing are not its sources', () => {
  const page = (isError: boolean): Part => ({ kind: 'tool', callId: 'b', name: 'browser__fetch', arguments: { url: 'https://example.org' }, output: 'x', isError }) as Part;
  assert.equal(nothingRead([failed, page(true)]), true);
  assert.equal(nothingRead([failed, page(false)]), false);
  assert.equal(nothingRead([page(true)]), false);
  installFakeDom();
  const read = searchNotice([failed, page(false)])!.textContent ?? '';
  assert.match(read, /1 web search did not work\./);
  assert.ok(!/No web pages were used/.test(read));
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
