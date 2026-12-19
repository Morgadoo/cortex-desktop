/** Local sidebar order. Only a drop on a project changes the chat itself. */
import { json } from '../core/prefs';

function moved(ids: string[], from: string, to: string, after: boolean): string[] {
  if (from === to || !ids.includes(from) || !ids.includes(to)) return ids;
  const next = ids.filter((id) => id !== from);
  next.splice(next.indexOf(to) + Number(after), 0, from);
  return next;
}

export function sidebarOrder(group: string) {
  const pref = json<string[]>(`cortex.sidebar.${group}`, () => []);
  const saved = pref.get();
  let order = Array.isArray(saved) ? saved : [];
  return {
    manual: () => order.length > 0,
    save(ids: string[]) {
      order = ids;
      pref.set(ids);
    },
    sort<T extends { id: string }>(items: T[]) {
      const rank = new Map(order.map((id, i) => [id, i]));
      return [...items].sort((a, b) => (rank.get(a.id) ?? -1) - (rank.get(b.id) ?? -1));
    },
  };
}

export const projectsOrder = sidebarOrder('projects');
type Source = { id: string; chat?: string; order: ReturnType<typeof sidebarOrder> };
let source: Source | undefined;
let sidebar: Element | null = null;

function finish() {
  source = undefined;
  sidebar?.classList.remove('drag-chat');
  sidebar = null;
}

export function projectTarget(row: HTMLElement, project: string, move: (chat: string, project: string) => void) {
  row.addEventListener('dragover', (e) => {
    if (!source?.chat) return;
    e.preventDefault();
    row.classList.add('drop-project');
  });
  row.addEventListener('dragleave', () => row.classList.remove('drop-project'));
  row.addEventListener('drop', (e) => {
    if (!source?.chat) return;
    e.preventDefault();
    row.classList.remove('drop-project');
    const chat = source.chat;
    finish();
    move(chat, project);
  });
}

export function draggable(row: HTMLElement, item: Source, ids: string[], redraw: () => void): HTMLElement {
  row.draggable = true;
  row.addEventListener('dragstart', (e) => {
    if (!e.dataTransfer) return;
    e.dataTransfer.effectAllowed = 'move';
    e.dataTransfer.setData('application/x-cortex-sidebar', item.id);
    source = item;
    sidebar = row.closest('.sidebar');
    if (item.chat) sidebar?.classList.add('drag-chat');
  });
  const clear = () => row.classList.remove('drop-before', 'drop-after');
  const after = (e: DragEvent) => e.clientY > row.getBoundingClientRect().top + row.offsetHeight / 2;
  row.addEventListener('dragover', (e) => {
    if (source?.order !== item.order || source.id === item.id) return;
    e.preventDefault();
    clear();
    row.classList.add(after(e) ? 'drop-after' : 'drop-before');
  });
  row.addEventListener('dragleave', clear);
  row.addEventListener('drop', (e) => {
    if (source?.order !== item.order || source.id === item.id) return;
    e.preventDefault();
    clear();
    item.order.save(moved(ids, source.id, item.id, after(e)));
    finish();
    redraw();
  });
  row.addEventListener('dragend', finish);
  return row;
}
