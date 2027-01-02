/** Exercise the sidebar's actual event handlers without a desktop window. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { BOTTOM_ENTRIES, PILLARS } from '../core/pillars';
import { draggable, navigationOrder, projectTarget, sidebarOrder } from './sidebar-drag';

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
  order.sort(ids.map((id) => ({ id })));
  const start = () => Object.assign(new Event('dragstart'), { dataTransfer: { setData() {} } });
  const a = draggable(row(), { id: 'a', chat: 'a', order }, () => {});
  const b = draggable(row(), { id: 'b', order }, () => {});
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

test('navigation moves stay in their group, survive reload and reset independently of projects', (t) => {
  const saved = new Map<string, string>();
  const g = globalThis as { localStorage?: unknown };
  const before = g.localStorage;
  t.after(() => {
    g.localStorage = before;
  });
  g.localStorage = { getItem: (key: string) => saved.get(key) ?? null, setItem: (key: string, value: string) => saved.set(key, value) };
  sidebarOrder('projects').save(['p']);
  let order = navigationOrder();
  let draws = 0;
  const redraw = () => {
    draws++;
  };
  const button = (id: string) => Object.assign(row(), { id });
  const top = () => order.pillars(PILLARS, button, redraw);
  const bottom = () => order.bottom(BOTTOM_ENTRIES, button, redraw);
  const ids = (rows: HTMLElement[]) => rows.map((r) => r.id);
  const key = (row: HTMLElement, key: string, altKey = true) => row.dispatchEvent(Object.assign(new Event('keydown', { cancelable: true }), { key, altKey }));
  const at = (rows: HTMLElement[], index: number) => {
    const item = rows[index];
    assert.ok(item);
    return item;
  };
  const chat = at(top(), 0);
  const projects = at(top(), 1);
  projects.dispatchEvent(Object.assign(new Event('dragstart'), { dataTransfer: { setData() {} } }));
  at(bottom(), 0).dispatchEvent(new Event('drop'));
  assert.equal(draws, 0);
  chat.dispatchEvent(Object.assign(new Event('drop'), { clientY: 1 }));
  assert.deepEqual(ids(top()), ['projects', 'chat', 'code', 'agents']);
  assert.equal(key(at(top(), 0), 'ArrowUp'), false);
  assert.equal(key(at(bottom(), 2), 'ArrowUp', false), true);
  assert.equal(draws, 1);
  key(at(bottom(), 2), 'ArrowUp');
  assert.equal(draws, 2);
  order = navigationOrder();
  assert.deepEqual(ids(bottom()), ['library', 'settings', 'connections']);
  assert.deepEqual(ids(top()), ['projects', 'chat', 'code', 'agents']);
  key(at(order.pillars(['chat', 'projects', 'agents'], button, redraw), 1), 'ArrowDown');
  assert.deepEqual(ids(top()), ['projects', 'code', 'agents', 'chat']);
  order.reset();
  assert.deepEqual(ids(top()), PILLARS);
  order = navigationOrder();
  assert.deepEqual(ids(top()), PILLARS);
  assert.deepEqual(ids(bottom()), BOTTOM_ENTRIES);
  assert.equal(sidebarOrder('projects').manual(), true);
});

test('a row that stays for many drawings takes a drop into the list as it is now', () => {
  const order = sidebarOrder('kept');
  const draw = (...ids: string[]) => order.sort(ids.map((id) => ({ id }))).map((r) => r.id);
  draw('a', 'b');
  const b = draggable(row(), { id: 'b', order }, () => {});
  // A chat that came after the row of `b` was made goes below it.
  draw('new', 'a', 'b');
  const late = draggable(row(), { id: 'new', order }, () => {});
  late.dispatchEvent(Object.assign(new Event('dragstart'), { dataTransfer: { setData() {} } }));
  b.dispatchEvent(Object.assign(new Event('drop'), { clientY: 19 }));
  assert.deepEqual(draw('new', 'a', 'b'), ['a', 'b', 'new']);
});
