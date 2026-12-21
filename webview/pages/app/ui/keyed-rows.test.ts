import assert from 'node:assert/strict';
import test from 'node:test';
import { KeyedRows } from './keyed-rows';

test('a refresh keeps unchanged buttons, updates edited rows, restores focus and follows model order', () => {
  const children: HTMLElement[] = [];
  const ownerDocument = { activeElement: null as HTMLElement | null };
  const parent = {
    ownerDocument,
    get firstChild() {
      return children[0] ?? null;
    },
    insertBefore(node: HTMLElement, before: HTMLElement | null) {
      node.remove();
      children.splice(before ? children.indexOf(before) : children.length, 0, node);
    },
  } as HTMLElement;
  function button(textContent: string) {
    const node: HTMLElement = {
      textContent,
      contains: (other: Node) => node === other,
      focus: () => (ownerDocument.activeElement = node),
      remove() {
        if (ownerDocument.activeElement === node) ownerDocument.activeElement = null;
        if (children.includes(node)) children.splice(children.indexOf(node), 1);
      },
      get nextSibling() {
        return children[children.indexOf(node) + 1] ?? null;
      },
    } as unknown as HTMLElement;
    return node;
  }
  const list = new KeyedRows();
  const update = (...rows: string[]) => list.update(parent, rows, (text) => ({ key: text[0]!, fields: [text], render: () => button(text) }));
  update('A', 'B', 'C');
  const [a, b, c] = children;
  c!.focus();
  update('C', 'A', 'B2');
  assert.equal(children[0], c);
  assert.equal(children[1], a);
  assert.notEqual(children[2], b);
  assert.equal(ownerDocument.activeElement, c);
  assert.deepEqual(
    children.map((n) => n.textContent),
    ['C', 'A', 'B2']
  );
  update('C2', 'D');
  assert.equal(ownerDocument.activeElement, children[0]);
  assert.deepEqual(
    children.map((n) => n.textContent),
    ['C2', 'D']
  );
  update();
  assert.equal(children.length, 0);
});
