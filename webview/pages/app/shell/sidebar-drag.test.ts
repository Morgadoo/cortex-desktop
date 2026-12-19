/** Exercise the sidebar's actual event handlers without a desktop window. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { draggable, projectTarget, sidebarOrder } from './sidebar-drag';

function row() {
  return Object.assign(new EventTarget(), {
    classList: { add() {}, remove() {} },
    closest: () => null,
    offsetHeight: 20,
    getBoundingClientRect: () => ({ top: 0 }),
  }) as unknown as HTMLElement;
}

test('dragging reorders peers, and only a chat can move to a project', () => {
  const order = sidebarOrder('test');
  const ids = ['a', 'b', 'c'];
  const start = () => Object.assign(new Event('dragstart'), { dataTransfer: { setData() {} } });
  const a = draggable(row(), { id: 'a', chat: 'a', order }, ids, () => {});
  const b = draggable(row(), { id: 'b', order }, ids, () => {});
  assert.equal(a.draggable, true);
  a.dispatchEvent(start());
  assert.equal(b.dispatchEvent(new Event('dragover', { cancelable: true })), false);
  b.dispatchEvent(Object.assign(new Event('drop'), { clientY: 19 }));
  assert.deepEqual(
    order.sort(ids.map((id) => ({ id }))).map((r) => r.id),
    ['b', 'a', 'c']
  );
  const project = row();
  const moves: string[][] = [];
  projectTarget(project, 'p', (...args) => moves.push(args));
  b.dispatchEvent(start());
  project.dispatchEvent(new Event('drop'));
  a.dispatchEvent(start());
  project.dispatchEvent(new Event('drop'));
  project.dispatchEvent(new Event('drop'));
  a.dispatchEvent(start());
  a.dispatchEvent(new Event('dragend'));
  project.dispatchEvent(new Event('drop'));
  assert.deepEqual(moves, [['a', 'p']]);
});
