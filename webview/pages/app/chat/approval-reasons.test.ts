/**
 * The approval card says why it asks: the Decisor's sentence when it raised the ask, and a line
 * about content from outside when the chat has read some.
 */
import assert from 'node:assert/strict';
import test from 'node:test';
import type { RiskLevel } from '../core/api';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { cwd } from 'node:process';
import { GUARD_REASON, HIDDEN_TEXT, KERNEL_REASONS, READ_BEFORE, READ_ELSEWHERE, READ_SINCE, READ_THEN_ACTS, TASK_SANDBOX, UNCLEAR_PUSH, WITHOUT_ISOLATION, askedAgain, decisorSentence, reasonLines } from './approval-reasons';

const decisor = (level: RiskLevel) => ({ kind: 'decisor', sources: [], level, detail: 'english from the backend' });

test("a raised ask shows the Decisor's sentence for its level", () => {
  assert.deepEqual(reasonLines({ reason: decisor('hard_to_undo'), untrusted: null }), [{ style: 'risk', text: 'Cortex asks first: this may be hard to undo.' }]);
  assert.equal(reasonLines({ reason: decisor('destructive') })[0]?.text, 'Cortex asks first: this may be destructive or irreversible.');
  assert.equal(decisorSentence('beyond'), 'Cortex asks first: this may go beyond what you asked.');
  // Never the backend's free text: only the fixed, translated sentences.
  assert.equal(decisorSentence(undefined), 'Cortex asks first: this may go beyond what you asked.');
});

test('a card says what the chat has read from outside, and names its own commands only where nothing else asks', () => {
  const risky = { kind: 'risky', sources: [], detail: 'it runs as administrator' };
  for (const reason of [decisor('beyond'), risky, null]) {
    const beside = (...sources: string[]) =>
      reasonLines({ reason, untrusted: { kind: 'untrusted_content', sources } })
        .slice(reason ? 1 : 0)
        .map((l) => l.text);
    assert.deepEqual(beside('web', 'shell'), [READ_BEFORE.web]);
    assert.deepEqual(beside('mail', 'connector'), [READ_BEFORE.mail]);
    assert.deepEqual(beside('service'), [READ_BEFORE.service]);
    assert.deepEqual(beside('mail', 'web'), [READ_BEFORE.several]);
    // The chat's own commands, and a connection that is only offered, are not why this card asks.
    assert.deepEqual(beside('shell'), []);
    assert.deepEqual(beside('shell', 'connector'), []);
  }
  const asked = (...sources: string[]) => reasonLines({ reason: { kind: 'untrusted_write', sources } }).map((l) => l.text);
  assert.deepEqual(asked('shell'), [READ_BEFORE.own]);
  assert.deepEqual(asked('shell', 'connector'), [READ_BEFORE.connector]);
  assert.deepEqual(asked('web', 'shell'), [READ_BEFORE.web]);
});

test('characters that cannot be seen are always said', () => {
  const hidden = { kind: 'hidden_text', sources: ['shell'] };
  assert.deepEqual(reasonLines({ reason: hidden }), [{ style: 'risk', text: HIDDEN_TEXT }]);
  assert.equal(reasonLines({ reason: decisor('beyond'), untrusted: hidden })[1]?.text, HIDDEN_TEXT);
});

test('no name of a part of the app is on the card', () => {
  for (const text of [...Object.values(READ_BEFORE), HIDDEN_TEXT]) assert.ok(!/shell|terminal|untrusted|gate|call/i.test(text), text);
});

test("the registry's own card keeps its reason, and a card without one says nothing", () => {
  assert.deepEqual(
    reasonLines({ reason: { kind: 'untrusted_content', sources: ['web'] } }).map((l) => l.style),
    ['note']
  );
  assert.deepEqual(reasonLines({ reason: { kind: 'risky', sources: [], detail: 'it deletes something' } }), [{ style: 'risk', text: 'This asks even in the current mode: it deletes something.' }]);
  assert.deepEqual(reasonLines({ reason: null }), []);
});

test("every reason the kernel gives is listed, so the card's sentence is translated whole", () => {
  const source = readFileSync(join(cwd(), 'src-tauri/crates/cortex-kernel/src/approval.rs'), 'utf8');
  const policy = readFileSync(join(cwd(), 'src-tauri/crates/cortex-kernel/src/approval/code_auto.rs'), 'utf8');
  const decide = readFileSync(join(cwd(), 'src-tauri/crates/cortex-kernel/src/approval/decide.rs'), 'utf8');
  const facts = readFileSync(join(cwd(), 'src-tauri/src/chat/turn/tools/facts.rs'), 'utf8').match(/const \w+: &str = "[^"]+";/g);
  const code = [source, policy, decide, facts?.join('\n') ?? ''].map((text) => text.split('#[cfg(test)]')[0]).join('\n');
  const said = new Set([...code.matchAll(/"((?:it|this|you|Cortex|the reviewer) [^"\\]+)"/g)].map((m) => m[1]!));
  assert.ok(said.size > 15, 'the reasons are found in the kernel');
  assert.deepEqual(
    [...said].filter((r) => !(KERNEL_REASONS as readonly string[]).includes(r)),
    []
  );
  assert.deepEqual(
    KERNEL_REASONS.filter((r) => !said.has(r)),
    []
  );
});

test("the messenger says what the chat had read in the card's own words", () => {
  const messenger = readFileSync(join(cwd(), 'src-tauri/src/chat/base/remote_approval.rs'), 'utf8');
  for (const text of [...Object.values(READ_BEFORE), READ_ELSEWHERE, READ_THEN_ACTS]) assert.ok(messenger.includes(`"${text}"`), text);
});

test('a card shows only the reasons in the list, in every language', () => {
  // What a model answered never reaches the card, whatever the event carries.
  const free = 'the code is a local preview that stubs the glob.';
  assert.deepEqual(reasonLines({ reason: { kind: 'risky', sources: [], detail: free } }), [{ style: 'risk', text: 'This asks even in the current mode: it is hard to undo.' }]);
  assert.deepEqual(reasonLines({ reason: { kind: 'task', sources: [], detail: free } }), [{ style: 'note', text: TASK_SANDBOX }]);
  const levels = (['beyond', 'hard_to_undo', 'destructive'] as const).map(decisorSentence);
  const shown = [
    ...KERNEL_REASONS,
    ...Object.values(READ_BEFORE),
    HIDDEN_TEXT,
    ...levels,
    GUARD_REASON,
    READ_SINCE,
    READ_ELSEWHERE,
    READ_THEN_ACTS,
    TASK_SANDBOX,
    WITHOUT_ISOLATION,
    'Also: {0}.',
    'This asks even in the current mode: {0}.',
    'it is hard to undo',
  ];
  for (const language of ['pt', 'es', 'fr', 'de', 'ar']) {
    const words = JSON.parse(readFileSync(join(cwd(), `src-tauri/i18n/${language}.json`), 'utf8')) as Record<string, string>;
    const same = shown.filter((text) => !words[text] || words[text] === text);
    assert.deepEqual(same, [], language);
  }
});

test("a code task's sandboxed command says that one yes covers the task", () => {
  assert.deepEqual(reasonLines({ reason: { kind: 'task', sources: [] } }), [{ style: 'note', text: TASK_SANDBOX }]);
  assert.match(TASK_SANDBOX, /no network/);
});

test('the question about missing isolation says what a yes covers, then every other reason', () => {
  const missing = { kind: 'risky', sources: [], detail: 'it would run on this computer, where nothing isolates it' };
  assert.deepEqual(reasonLines({ reason: missing, chat: true, also: [] }), [{ style: 'risk', text: WITHOUT_ISOLATION }]);
  assert.deepEqual(
    reasonLines({ reason: missing, chat: true, also: ['this agent asks first before using it'], untrusted: { kind: 'untrusted_content', sources: ['web'] } }).map((l) => l.text),
    [WITHOUT_ISOLATION, 'Also: this agent asks first before using it.', READ_BEFORE.web]
  );
  // Where nothing can be kept, the card gives the reason alone.
  assert.deepEqual(
    reasonLines({ reason: missing, chat: false, once_only: true }).map((l) => l.text),
    ['This asks even in the current mode: it would run on this computer, where nothing isolates it.']
  );
  assert.deepEqual(
    reasonLines({ reason: missing, once_only: true, also: ['anything else'] })
      .map((l) => l.text)
      .pop(),
    'Also: it is hard to undo.'
  );
});

test('after content from outside the card says why it asks again, once, and where the command runs', () => {
  const again = { kind: 'risky', sources: [], detail: 'this chat has read content from outside since you let it work on this computer' };
  const computer = 'it runs on your computer, with access to your files and the internet';
  const request = { reason: again, also: [computer], untrusted: { kind: 'untrusted_content', sources: ['web'] } };
  assert.ok(askedAgain(request));
  assert.deepEqual(
    reasonLines(request).map((l) => l.text),
    [READ_SINCE, `Also: ${computer}.`]
  );
  // Someone who chose to be asked each time is not told that the next commands run.
  assert.match(reasonLines({ ...request, once_only: true })[0]?.text ?? '', /current mode: this chat has read content from outside/);
  assert.ok(!askedAgain({ reason: { kind: 'risky', sources: [], detail: computer } }) && !askedAgain({ reason: null }));
});

test("a website's card names the sites that a kept yes would cover", () => {
  const website = { kind: 'risky', sources: [], detail: 'it acts on a website' };
  const lines = reasonLines({ reason: website, sites: ['example.invalid', 'other.invalid'] }).map((l) => l.text);
  assert.equal(lines.length, 2);
  assert.match(lines[1] ?? '', /click, type and send on example\.invalid, other\.invalid without asking again/);
  assert.match(reasonLines({ reason: website, sites: [] }).pop()?.text ?? '', /the agent’s machine/);
  assert.equal(reasonLines({ reason: website, sites: ['example.invalid'], once_only: true }).length, 1);
  // After the chat read from somewhere else, any yes covers what comes next there.
  const again = { reason: { ...website, detail: 'this chat has read content from somewhere else since you let it act there' }, untrusted: { kind: 'untrusted_content', sources: ['web'] } };
  assert.ok(askedAgain(again));
  assert.deepEqual(reasonLines(again), [{ style: 'risk', text: READ_ELSEWHERE }]);
});

test('a run that may send by itself says why it asks, and promises nothing where each message asks', () => {
  const detail = 'this chat has read content from outside since you let it send messages and act on websites by itself';
  const request = { reason: { kind: 'risky', sources: [], detail } };
  assert.ok(askedAgain(request));
  assert.deepEqual(reasonLines(request), [{ style: 'risk', text: READ_THEN_ACTS }]);
  const mail = { ...request, once_only: true, untrusted: { kind: 'untrusted_content', sources: ['mail'] } };
  assert.deepEqual(
    reasonLines(mail).map((l) => l.text),
    [`This asks even in the current mode: ${detail}.`, READ_BEFORE.mail]
  );
});

test('a command on this computer says so whatever else the card says', () => {
  const risky = { kind: 'risky', sources: [], detail: 'it runs as administrator' };
  const computer = 'it runs on your computer, with access to your files and the internet';
  assert.deepEqual(
    reasonLines({ reason: risky, also: [computer], untrusted: { kind: 'untrusted_content', sources: ['web'] } }).map((l) => l.text),
    ['This asks even in the current mode: it runs as administrator.', `Also: ${computer}.`, READ_BEFORE.web]
  );
  assert.deepEqual(reasonLines({ reason: null, also: [computer] }), [{ style: 'risk', text: `Also: ${computer}.` }]);
});

test('a push whose address is not certain says so, and no other card does', () => {
  const says = (pushes?: string[] | null) => reasonLines({ reason: { kind: 'risky', sources: [], detail: 'x' }, pushes }).some((l) => l.text === UNCLEAR_PUSH);
  assert.deepEqual([says([]), says(['/srv/a.git']), says(null), says()], [true, false, false, false]);
});
