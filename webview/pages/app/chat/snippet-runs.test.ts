/** What Run printed stays under its code when the chat is drawn again, and never goes under another reply's or other code. */
import assert from 'node:assert/strict';
import test from 'node:test';
import type { Conversation, Turn } from '../core/api';
import { all, byClass, byTag, FakeElement, type FakeNode } from '../../../testing/fake-dom';
import { keepRuns, savedReply } from './snippet-runs';

// What the code under test asks of the page, for the one shape a block has.
Object.assign(FakeElement.prototype, {
  querySelectorAll(this: FakeElement) {
    return all(this).filter((e) => e.getAttribute('data-run'));
  },
  querySelector(this: FakeElement, of: string) {
    return (of === 'pre' ? byTag(this, 'pre') : byClass(this, of.slice(1)))[0] ?? null;
  },
  closest(this: FakeElement) {
    let at: FakeElement | null = this;
    while (at && !at.classList.contains('code-block')) at = at.parentNode;
    return at;
  },
  hasAttribute(this: FakeElement, name: string) {
    return this.attributes.has(name);
  },
  after(this: FakeElement, next: FakeElement) {
    next.remove.call(next.parentNode ? next : new FakeElement('i'));
    next.parentNode = this.parentNode;
    this.parentNode!.childNodes.splice(this.parentNode!.childNodes.indexOf(this) + 1, 0, next);
  },
  replaceWith(this: FakeElement, other: FakeElement) {
    if (other.parentNode) other.remove();
    other.parentNode = this.parentNode;
    this.parentNode!.childNodes.splice(this.parentNode!.childNodes.indexOf(this), 1, other);
    this.parentNode = null;
  },
});

const make = (tag: string, name: string, ...children: (FakeNode | string)[]) => {
  const el = new FakeElement(tag);
  el.className = name;
  el.append(...children);
  return el;
};

/** A drawing of a reply with these blocks. Run does what the one of ui/markdown.ts does. */
function draw(...codes: string[]) {
  return make(
    'div',
    'turn',
    ...codes.map((code) => {
      const button = make('button', '');
      button.setAttribute('data-run', 'python');
      const output = make('pre', 'run-output');
      button.addEventListener('click', () => {
        button.setAttribute('disabled', '');
        output.textContent = 'Running…';
        const pre = byTag((button as unknown as Element).closest('.code-block'), 'pre')[0]!;
        (pre as unknown as Element).after(output as unknown as Node);
      });
      return make('div', 'code-block', make('div', 'code-actions', button), make('pre', '', code));
    })
  );
}
const buttons = (el: FakeElement) => all(el).filter((e) => e.getAttribute('data-run'));
/** What each block shows under its code; null for nothing. */
const shown = (el: FakeElement) => byClass(el, 'code-block').map((b) => byClass(b, 'run-output')[0]?.textContent ?? null);
const busy = (el: FakeElement) => buttons(el).map((b) => b.attributes.has('disabled'));
const press = (el: FakeElement, nth = 0) => buttons(el)[nth]!.fire('click');
/** The run ends, wherever its output is by now; `null`: the person said no to this computer. */
function end(button: FakeElement, output: FakeElement, text: string | null) {
  button.removeAttribute('disabled');
  if (text === null) output.remove();
  else output.textContent = text;
}
const running = (el: FakeElement, nth = 0) => [buttons(el)[nth]!, byClass(byClass(el, 'code-block')[nth], 'run-output')[0]!] as const;

let chats = 0;
/** A chat with a question and a reply for each time, the reply of message 1, 3, 5… */
function chat(times: (string | null)[], versions: Conversation['versions'] = []) {
  const turns = times.flatMap((time, i) => [
    { role: 'user', index: i * 2, time, parts: [] },
    { role: 'assistant', index: i * 2 + 1, time: null, parts: [], at: [i * 2 + 1] },
  ]) as unknown as Turn[];
  return { id: `chat ${chats}`, turns, versions };
}
const saved = (c: ReturnType<typeof chat>, reply: number, ...codes: string[]) => {
  const el = draw(...codes);
  const turn = c.turns[reply * 2 + 1]!;
  keepRuns(el as unknown as ParentNode, savedReply(c, turn), turn.at);
  return el;
};
const each = (name: string, fn: () => void) =>
  test(name, () => {
    chats += 1;
    fn();
  });

each('a finished output and one that still runs are there in the next drawing', () => {
  const c = chat(['t0']);
  const first = saved(c, 0, 'a', 'b');
  press(first, 0);
  end(...running(first, 0), 'done a');
  press(first, 1);
  const second = saved(c, 0, 'a', 'b');
  assert.deepEqual(
    [shown(second), busy(second)],
    [
      ['done a', 'Running…'],
      [false, true],
    ]
  );
  end(...running(second, 1), 'done b');
  const third = saved(c, 0, 'a', 'b');
  assert.deepEqual(
    [shown(third), busy(third)],
    [
      ['done a', 'done b'],
      [false, false],
    ]
  );
  // Run again from the new drawing: the output is where the button is.
  press(third, 0);
  assert.deepEqual(shown(third), ['Running…', 'done b']);
});

each('of two equal blocks each keeps its own, and other code has none', () => {
  const c = chat(['t0']);
  const first = saved(c, 0, 'a', 'a');
  press(first, 1);
  end(...running(first, 1), 'second');
  assert.deepEqual(shown(saved(c, 0, 'a', 'a')), [null, 'second']);
  assert.deepEqual(shown(saved(c, 0, 'a', 'changed')), [null, null]);
});

each('a question answered with Cancel leaves nothing, also with a drawing in between', () => {
  const c = chat(['t0']);
  press(saved(c, 0, 'a'));
  const asked = saved(c, 0, 'a');
  end(...running(asked), null);
  const after = saved(c, 0, 'a');
  assert.deepEqual([shown(asked), shown(after), busy(after)], [[null], [null], [false]]);
});

each('what ran while the reply streamed goes to the saved reply, and to no other', () => {
  const c = chat(['t0', 't1']);
  const live = draw('a');
  const reply = { chat: c.id, id: 'live', from: 3 };
  keepRuns(live as unknown as ParentNode, reply);
  press(live);
  // A frame of the stream changes nothing.
  keepRuns(live as unknown as ParentNode, reply);
  assert.deepEqual(shown(live), ['Running…']);
  assert.deepEqual(shown(saved(c, 0, 'a')), [null]);
  assert.deepEqual(shown(saved(c, 1, 'a')), ['Running…']);
  assert.deepEqual(shown(saved(c, 1, 'a')), ['Running…']);
});

each('what ran in a reply that failed does not go to the one that takes its place', () => {
  const c = chat(['t0']);
  const failed = draw('a');
  keepRuns(failed as unknown as ParentNode, { chat: c.id, id: 'live 1', from: 1 });
  press(failed);
  keepRuns(draw('a') as unknown as ParentNode, { chat: c.id, id: 'live 2', from: 1 });
  assert.deepEqual(shown(saved(c, 0, 'a')), [null]);
});

each('another chat, a reply made again and a deleted one show nothing of it', () => {
  const c = chat(['t0', 't1']);
  const drawn = saved(c, 1, 'a');
  press(drawn);
  end(...running(drawn), 'of t1');
  assert.deepEqual(shown(saved({ ...c, id: 'another' }, 1, 'a')), [null]);
  assert.deepEqual(shown(saved(chat(['t0', 't1'], [{ from: 2, current: 1, total: 2, kind: 'answer' }]), 1, 'a')), [null], 'made again');
  assert.deepEqual(shown(saved(chat(['t0', 't2']), 1, 'a')), [null], 'deleted, and another one has its place');
  assert.deepEqual(shown(saved(chat(['t1']), 0, 'a')), ['of t1'], 'an earlier message was deleted');
});

each('going to an earlier answer, which takes the time of the question away, shows what ran there', () => {
  const answers = (current: number) => [{ from: 0, current, total: 2, kind: 'answer' as const }];
  const c = chat(['t0']);
  const drawn = saved(c, 0, 'a');
  press(drawn);
  end(...running(drawn), 'first answer');
  assert.deepEqual(shown(saved(chat(['t0'], answers(1)), 0, 'a')), [null], 'made again');
  assert.deepEqual(shown(saved(chat([null], answers(0)), 0, 'a')), ['first answer'], 'back');
  assert.deepEqual(shown(saved(chat([null], answers(1)), 0, 'a')), [null], 'and forward');
  const other = chat([null], answers(0));
  other.turns[0]!.parts = [{ kind: 'text', text: 'Another question' }];
  assert.deepEqual(shown(saved(other, 0, 'a')), [null], 'another question in its place');
});

each('it stays when the next message is sent', () => {
  const c = chat(['t0']);
  const drawn = saved(c, 0, 'a');
  press(drawn);
  end(...running(drawn), 'done');
  c.turns.push({ role: 'user', index: -1, time: 't1', parts: [] } as unknown as Turn);
  assert.deepEqual(shown(saved(c, 0, 'a')), ['done']);
});

each('the newest fifty finished runs are kept, up to a size, and every one that goes on', () => {
  const c = chat(['t0']);
  const codes = Array.from({ length: 53 }, (_, i) => `code ${i}`);
  const many = saved(c, 0, ...codes);
  codes.forEach((_, i) => {
    press(many, i);
    if (i) end(...running(many, i), 'x');
  });
  const next = saved(c, 0, ...codes);
  // The last press counts itself as one that goes on, so the oldest two finished ones have gone.
  assert.deepEqual(shown(next).slice(0, 4), ['Running…', null, 'x', 'x']);
  end(...running(next, 52), 'y'.repeat(999_999));
  press(next, 1);
  assert.deepEqual(shown(saved(c, 0, ...codes)).filter(Boolean), ['Running…', 'Running…']);
});
