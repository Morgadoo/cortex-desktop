/** Personal groups are local to the Chats page. A drop and a keyboard choice use the same edit. */
import { api } from '../core/api';
import type { ChatGroup, ChatGroups, GroupColour, GroupEdit } from '../core/generated/ipc';
import { type Scope, groupDrop, neighbour } from '../core/chat-organisation';
import { UNDO_MS } from '../core/undo';
import { ACCENTS } from '../theme/appearance';
import { h, clear } from '../ui/h';
import { icon } from '../ui/icons';
import { confirmDialog, modal, popover, toast, undoToast } from '../ui/overlay';
import { assignmentLabel, assignProject, moveToProject } from '../chat/assignment';

const colours: GroupColour[] = ['blue', 'teal', 'violet', 'orange', 'rose', 'green'];
function swatch(colour: GroupColour) {
  const preset = ACCENTS.find((p) => p.id === colour);
  return h('span', { class: 'project-mark', style: { '--mark-light': preset?.light, '--mark-dark': preset?.dark }, 'aria-hidden': 'true' }, '●');
}
function label(group: ChatGroup | null) {
  return group ? h('span', { class: 'group-label conv-title' }, swatch(group.colour), group.name) : h('span', {}, 'Ungrouped');
}
export class GroupStrip {
  readonly el = h('div', { class: 'chat-groups' });
  scope: Scope;
  data: ChatGroups = { groups: [], membership: {} };
  private dragging?: { chat: string; from: string | null };
  private expanded = false;
  private busy = false;
  private visible: string[] = [];
  // The project picker restores focus to its original trigger, even after a list refresh.
  private triggers = new Map<string, { project: string | null; button: HTMLButtonElement }>();
  constructor(
    private redraw: () => void,
    private focusRow: (id: string) => void
  ) {}
  async load() {
    try {
      this.data = await api.chatGroups();
      if (this.scope && !this.data.groups.some((g) => g.id === this.scope)) this.scope = undefined;
      this.redraw();
    } catch {
      toast('Could not load chat groups.', 'error');
    }
  }
  private async save(edit: GroupEdit) {
    if (this.busy) return false;
    this.busy = true;
    try {
      this.data = await api.chatGroups(edit);
      if (this.scope && !this.data.groups.some((g) => g.id === this.scope)) this.scope = undefined;
      this.redraw();
      return true;
    } catch (e) {
      const duplicate = String(e) === 'group-name';
      toast(duplicate ? 'Choose a unique, non-empty group name.' : 'Could not save chat groups.', 'error');
      return false;
    } finally {
      this.busy = false;
    }
  }
  private edit(group?: ChatGroup) {
    void modal((close) => {
      const name = h('input', { class: 'input', value: group?.name ?? '', placeholder: 'Group name', 'aria-label': 'Group name' });
      let colour: GroupColour = group?.colour ?? 'blue';
      const palette = h('div', { class: 'chat-scope' });
      const draw = () =>
        clear(
          palette,
          colours.map((key) =>
            h(
              'button',
              {
                type: 'button',
                class: 'btn btn-secondary',
                'aria-pressed': String(key === colour),
                on: {
                  click: () => {
                    colour = key;
                    draw();
                    palette.querySelector<HTMLElement>('[aria-pressed=true]')?.focus();
                  },
                },
              },
              swatch(key),
              ACCENTS.find((p) => p.id === key)?.label
            )
          )
        );
      draw();
      const remove = async () => {
        if (!group) return;
        const count = Object.values(this.data.membership).filter((id) => id === group.id).length;
        if ((await confirmDialog('Delete group?', [group.name, `Chats returning to Ungrouped: ${count}`])) && (await this.save({ kind: 'delete', id: group.id, count }))) close();
      };
      return h(
        'form',
        {
          class: 'dialog-small',
          on: {
            submit: async (e) => {
              e.preventDefault();
              if (await this.save({ kind: 'save', id: group?.id ?? null, name: name.value, colour })) close();
              else name.focus();
            },
          },
        },
        h('h2', {}, group ? 'Edit group' : 'Create group'),
        name,
        palette,
        h(
          'div',
          { class: 'dialog-actions' },
          group ? h('button', { type: 'button', class: 'btn btn-danger', on: { click: remove } }, 'Delete') : null,
          h('button', { type: 'button', class: 'btn btn-secondary', on: { click: close } }, 'Cancel'),
          h('button', { type: 'submit', class: 'btn btn-primary' }, group ? 'Save' : 'Create')
        )
      );
    });
  }
  private cancel() {
    this.dragging = undefined;
    this.el.querySelector('.drop-group')?.classList.remove('drop-group');
  }
  private target(group: ChatGroup | null) {
    const id = group?.id ?? null;
    const target = h(
      'button',
      {
        class: 'btn btn-secondary',
        'aria-pressed': String(this.scope === id),
        on: {
          click: () => {
            this.scope = id;
            this.redraw();
            this.el.querySelector<HTMLElement>('[aria-pressed=true]')?.focus();
          },
          dragover: (e) => {
            if (!this.dragging) return;
            e.preventDefault();
            target.classList.add('drop-group');
          },
          dragleave: () => target.classList.remove('drop-group'),
          drop: (e) => {
            if (!this.dragging) return;
            e.preventDefault();
            const source = this.dragging;
            this.cancel();
            void this.move(source.chat, source.from, id);
          },
        },
      },
      label(group)
    );
    return h('div', { class: 'chat-scope' }, target, group ? h('button', { class: 'icon-btn small', title: 'Edit group', on: { click: () => this.edit(group) } }, icon('edit', 14)) : null);
  }
  draw(ids: string[]) {
    this.cancel();
    this.visible = ids;
    const visible = new Set(ids);
    for (const id of this.triggers.keys()) if (!visible.has(id)) this.triggers.delete(id);
    const groups = this.data.groups;
    if (!groups.length && !this.expanded)
      return clear(
        this.el,
        h(
          'button',
          {
            class: 'link-btn',
            on: {
              click: () => {
                this.expanded = true;
                this.draw(ids);
                this.el.querySelector<HTMLElement>('.link-btn')?.focus();
              },
            },
          },
          'Groups'
        )
      );
    clear(
      this.el,
      h(
        'button',
        {
          class: 'btn btn-secondary',
          'aria-pressed': String(this.scope === undefined),
          on: {
            click: () => {
              this.scope = undefined;
              this.redraw();
              this.el.querySelector<HTMLElement>('[aria-pressed=true]')?.focus();
            },
          },
        },
        'All'
      ),
      groups.map((g) => this.target(g)),
      this.target(null),
      h('button', { class: 'link-btn', on: { click: () => this.edit() } }, 'Create group')
    );
  }
  private async move(chat: string, from: string | null, to: string | null, undo = false) {
    const edit = groupDrop(chat, from, to, this.data);
    if (!edit) {
      if (from !== to) toast('Could not save chat groups.', 'error');
      return;
    }
    const before = this.visible;
    if (!(await this.save(edit))) return;
    this.focusRow(neighbour(before, this.visible, chat));
    const group = this.data.groups.find((g) => g.id === to);
    const message = group ? `Moved to group: ${group.name}` : 'Moved to Ungrouped.';
    if (undo) toast(message);
    else undoToast(message, () => void this.move(chat, to, from, true), UNDO_MS);
  }
  badge(chat: string) {
    const group = this.data.groups.find((g) => g.id === this.data.membership[chat]);
    return group ? label(group) : null;
  }
  handle(chat: string) {
    if (!this.data.groups.length) return null;
    const handle = h(
      'button',
      {
        class: 'icon-btn small group-handle',
        draggable: true,
        title: 'Move to group…',
        on: {
          click: (e) => {
            e.stopPropagation();
            this.pick(handle, chat);
          },
          dragstart: (e) => {
            if (!e.dataTransfer) return;
            e.dataTransfer.effectAllowed = 'move';
            e.dataTransfer.setData('application/x-cortex-group', chat);
            this.dragging = { chat, from: this.data.membership[chat] ?? null };
          },
          dragend: () => this.cancel(),
          keydown: (e) => {
            if (e.key === 'Escape') this.cancel();
          },
        },
      },
      icon('list', 15)
    );
    return handle;
  }
  private pick(anchor: HTMLElement, chat: string) {
    const from = this.data.membership[chat] ?? null;
    const close = popover(
      anchor,
      h(
        'div',
        { class: 'menu' },
        [...this.data.groups, null].map((group) =>
          h(
            'button',
            {
              class: 'menu-item',
              on: {
                click: () => {
                  close();
                  anchor.focus();
                  void this.move(chat, from, group?.id ?? null);
                },
              },
            },
            label(group)
          )
        )
      ),
      'below',
      { focus: true }
    );
  }
  menu(chat: string, project: string | null) {
    const trigger = this.triggers.get(chat);
    if (trigger && trigger.project === project) return trigger.button;
    const button = h(
      'button',
      {
        class: 'icon-btn small',
        title: 'More',
        on: {
          click: (e) => {
            e.stopPropagation();
            button.focus();
            const item = (text: string, run: () => void) =>
              h(
                'button',
                {
                  class: 'menu-item',
                  on: {
                    click: () => {
                      close();
                      button.focus();
                      run();
                    },
                  },
                },
                text
              );
            const close = popover(
              button,
              h(
                'div',
                { class: 'menu' },
                item(assignmentLabel(project), () => moveToProject(chat)),
                project ? item('Remove from project', () => void assignProject(chat, null)) : null,
                this.data.groups.length ? item('Move to group…', () => this.pick(button, chat)) : item('Create group', () => this.edit())
              ),
              'below',
              { focus: true }
            );
          },
        },
      },
      icon('more', 15)
    );
    this.triggers.set(chat, { project, button });
    return button;
  }
}
