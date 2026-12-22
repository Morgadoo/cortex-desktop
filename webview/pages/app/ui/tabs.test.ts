import assert from 'node:assert/strict';
import test from 'node:test';
import { byTag, type FakeElement, installFakeDom } from '../../../testing/fake-dom';
import { replaceStrip } from './tabs';
import { segmented, tabs } from './ui';

installFakeDom();
let rtl = false;
Object.assign(globalThis, { getComputedStyle: () => ({ direction: rtl ? 'rtl' : 'ltr' }) });
const options = ['one', 'two', 'three'].map((value) => ({ value, label: value, count: 0 }));

type TestButton = FakeElement & { tabIndex: number; focus(): void };

function buttons(root: HTMLElement) {
  const items = byTag(root, 'button');
  assert.equal(items.length, 3);
  for (const button of items)
    Object.assign(button, {
      focus: () => Object.assign(document, { activeElement: button }),
    });
  return items as [TestButton, TestButton, TestButton];
}

function press(button: FakeElement, key: string) {
  let prevented = false;
  for (const listener of button.listeners.get('keydown') ?? []) {
    Reflect.apply(listener, button, [
      {
        key,
        preventDefault: () => {
          prevented = true;
        },
      },
    ]);
  }
  return prevented;
}

for (const factory of [tabs, segmented]) {
  test(`${factory.name}: navigation keeps the active tab and panel linked`, () => {
    const panel = document.createElement('div');
    let value = 'two';
    const root = factory(
      options,
      value,
      (next) => {
        value = next;
      },
      { panel, label: 'Sections' }
    );
    const items = buttons(root);
    const check = (index: 0 | 1 | 2) => {
      assert.equal(value, options[index]?.value);
      assert.deepEqual(
        items.map((b) => b.tabIndex),
        items.map((_, i) => (i === index ? 0 : -1))
      );
      assert.deepEqual(
        items.map((b) => b.getAttribute('aria-selected')),
        items.map((_, i) => String(i === index))
      );
      assert.equal(panel.getAttribute('role'), 'tabpanel');
      assert.ok(panel.id);
      assert.equal(items[index].getAttribute('aria-controls'), panel.id);
      assert.ok(panel.getAttribute('aria-labelledby'));
      assert.equal(panel.getAttribute('aria-labelledby'), items[index].getAttribute('id'));
    };
    rtl = false;
    check(1);
    assert.equal(press(items[1], 'Tab'), false);
    assert.equal(press(items[1], 'ArrowDown'), false);
    assert.equal(press(items[1], 'ArrowRight'), true);
    check(2);
    assert.equal(document.activeElement, items[2]);
    press(items[2], 'ArrowRight');
    check(0);
    press(items[0], 'End');
    check(2);
    press(items[2], 'Home');
    check(0);
    items[1].fire('click');
    check(1);
    rtl = true;
    press(items[1], 'ArrowLeft');
    check(2);
    press(items[2], 'ArrowRight');
    check(1);
  });
}

test('a segmented setting has checked radios without panel semantics', () => {
  const root = segmented(options, 'one', () => {}, { label: 'Mode' });
  assert.equal(root.getAttribute('role'), 'radiogroup');
  const items = buttons(root);
  press(items[0], 'ArrowUp');
  assert.equal(items[2].getAttribute('role'), 'radio');
  assert.equal(items[2].getAttribute('aria-checked'), 'true');
  assert.equal(items[0].getAttribute('aria-checked'), 'false');
  assert.equal(items[2].getAttribute('aria-selected'), null);
});

test('redraw restores focus to the selected replacement only if focus was in the strip', () => {
  const panel = document.createElement('div');
  const draw = (value: string) => {
    const root = tabs(options, value, () => {}, { label: 'Sections', panel });
    const items = buttons(root);
    Object.assign(root, {
      contains: (node: unknown) => items.some((item) => item === node),
      replaceWith: () => {},
      querySelector: (selector: string) => selector === '[tabindex="0"]' && items.find((item) => item.tabIndex === 0),
    });
    return { root, items };
  };
  const first = draw('one');
  first.items[0].focus();
  const next = draw('two');
  replaceStrip(first.root, next.root);
  assert.equal(document.activeElement, next.items[1]);
  Object.assign(document, { activeElement: panel });
  replaceStrip(next.root, draw('three').root);
  assert.equal(document.activeElement, panel);
});
