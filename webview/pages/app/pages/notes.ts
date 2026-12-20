/** Library's local vault. Keep an unsaved draft across Library remounts. */
import type { EditorView } from '@codemirror/view';
import { listen } from '../../../shared/tauri';
import { call, invoke } from '../core/call';
import type { VaultNote, VaultTarget, VaultTree } from '../core/generated/ipc';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { confirmDialog, modal, promptText, toast } from '../ui/overlay';
import { button, emptyState, modalHeader } from '../ui/ui';
import { noteEditor, sourcePatch } from './notes-editor';

type Draft = { id: string; path: string; base: VaultNote; text: string; conflict: boolean };
let current: Draft | undefined;
const normalized = (text: string) => text.replace(/\r\n?/g, '\n');
const dirty = (note: Draft) => normalized(note.base.text) !== note.text;
const tree = (query = '') => call<VaultTree | null>('chat_vault_tree', { query });

export class NotesPage {
  el = h('div', { class: 'notes-page' });
  private files = h('div', { class: 'notes-files no-translate' });
  private pane = h('section', { class: 'notes-pane' });
  private query = h('input', { class: 'input', type: 'search', placeholder: 'Find a note (Ctrl+O)' });
  private vault?: VaultTree;
  private view?: EditorView;
  private reading = false;
  private disposed = false;
  private pending = false;
  private saveButton = button({ label: 'Save', variant: 'primary', onClick: () => void this.save() });
  private warning = h('div', { class: 'notes-warning', role: 'alert' });
  private unlisten = listen('vault-changed', () => {
    if (this.vault) void this.refresh();
  });

  constructor() {
    document.addEventListener('keydown', this.key, true);
    this.query.oninput = () => void this.search();
    this.query.onkeydown = (e) => {
      if (e.key === 'Enter') this.files.querySelector('button')?.click();
      if (e.key === 'Escape') {
        this.query.value = '';
        this.drawFiles();
        this.view?.focus();
      }
    };
    void this.init();
  }

  dispose() {
    this.disposed = true;
    this.view?.destroy();
    document.removeEventListener('keydown', this.key, true);
    void this.unlisten.then((stop) => stop());
  }

  private key = (event: KeyboardEvent) => {
    if (!this.vault || !(event.ctrlKey || event.metaKey) || event.altKey || event.shiftKey) return;
    const key = event.key.toLowerCase();
    if (key !== 'o' && key !== 's') return;
    event.preventDefault();
    event.stopPropagation();
    if (key === 'o') {
      this.query.focus();
      this.query.select();
    } else void this.save();
  };

  private async init() {
    const vault = await tree();
    if (this.disposed) return;
    if (vault) {
      this.mount(vault);
      if (current) await this.refresh();
    } else
      clear(
        this.el,
        emptyState(
          'book',
          'Notes',
          'Read and edit local Markdown notes without importing them.',
          button({ label: 'Open Obsidian folder', icon: 'folder', variant: 'primary', onClick: () => void this.choose(false) }),
          button({ label: 'Create vault', icon: 'plus', onClick: () => void this.choose(true) })
        )
      );
  }

  private async discard() {
    return !current || !dirty(current) || confirmDialog('Discard changes?', 'Your unsaved edits will be lost.', 'Discard');
  }

  private async choose(createVault: boolean) {
    if (this.pending || !(await this.discard())) return;
    const create = createVault ? (await promptText('Create vault', '', 'Vault name'))?.trim() : null;
    if (createVault && !create) return;
    this.pending = true;
    try {
      const vault = await call<VaultTree | null>('chat_vault_open', { create });
      if (!vault || this.disposed) return;
      current = undefined;
      this.query.value = '';
      this.mount(vault);
    } finally {
      this.pending = false;
    }
  }

  private mount(vault: VaultTree) {
    this.vault = vault;
    const add = button({
      icon: 'plus',
      label: 'New note',
      size: 'sm',
      onClick: async () => {
        const name = (await promptText('New note', '', 'Note name'))?.trim();
        if (name) await this.open(name.replace(/(?:\.md)?$/i, '.md'), true);
      },
    });
    const folder = button({ icon: 'folder', title: 'Open Obsidian folder', size: 'sm', onClick: () => void this.choose(false) });
    const create = button({ icon: 'plus', title: 'Create vault', size: 'sm', onClick: () => void this.choose(true) });
    clear(this.el, h('div', { class: 'notes-layout' }, h('aside', {}, h('div', { class: 'notes-tools' }, add, folder, create), this.query, this.files), this.pane));
    this.drawFiles();
    this.drawNote();
  }

  private async search() {
    const query = this.query.value;
    const results = await tree(query);
    if (results && results.id === this.vault?.id && query === this.query.value) this.drawFiles(results.paths);
  }

  private drawFiles(paths = this.vault?.paths ?? []) {
    clear(this.files);
    const folders = new Map<string, HTMLElement>();
    for (const path of paths) {
      let parent: HTMLElement = this.files;
      let prefix = '';
      const parts = path.split('/');
      const name = parts.pop() ?? path;
      for (const part of parts) {
        prefix += `${part}/`;
        let folder = folders.get(prefix);
        if (!folder) {
          folder = h('details', { open: !!this.query.value || !!current?.path.startsWith(prefix) }, h('summary', {}, icon('folder', 15), part));
          folders.set(prefix, folder);
          parent.append(folder);
        }
        parent = folder;
      }
      parent.append(h('button', { title: path, 'aria-current': current?.path === path ? 'true' : null, on: { click: () => void this.open(path) } }, icon('file', 15), name.slice(0, -3)));
    }
  }

  private async open(path: string, create = false) {
    const id = this.vault?.id;
    if (!id || this.pending || !(await this.discard())) return;
    this.pending = true;
    const previous = current?.text;
    try {
      const base = await call<VaultNote>('chat_vault_read', { id, path, create });
      if (this.disposed || previous !== current?.text) return;
      current = { id, path, base, text: normalized(base.text), conflict: false };
      this.query.value = '';
      if (create) {
        this.reading = false;
        await this.refresh();
      }
      this.drawFiles();
      this.drawNote();
      this.view?.focus();
    } finally {
      this.pending = false;
      this.status();
    }
  }

  private drawNote() {
    this.view?.destroy();
    this.view = undefined;
    const note = current;
    const vault = this.vault;
    if (!note || !vault || this.disposed) {
      clear(this.pane);
      return;
    }
    const toggle = button({
      icon: this.reading ? 'edit' : 'eye',
      label: this.reading ? 'Edit' : 'Reading view',
      onClick: () => {
        this.reading = !this.reading;
        this.drawNote();
      },
    });
    const host = h('div', { class: `notes-host no-translate${this.reading ? ' reading' : ''}` });
    clear(this.pane, h('div', { class: 'notes-tools' }, h('strong', { class: 'no-translate' }, note.path), toggle, this.saveButton), this.warning, host);
    this.view = noteEditor(
      host,
      note.text,
      this.reading,
      () => this.vault ?? vault,
      (text) => {
        note.text = text;
        this.status();
      },
      (raw, el) => void this.follow(note, raw, el)
    );
    this.status();
  }

  private async follow(note: Draft, source: string, el?: HTMLElement) {
    const { id, path: from } = note;
    const target = await call<VaultTarget | null>('chat_vault_resolve', { id, from, source });
    if (this.disposed || current !== note) return;
    if (!target) {
      if (!el) toast('Could not resolve this link.');
      return;
    }
    if (!el) {
      if (!target.image) await this.open(target.path);
      return;
    }
    if (target.image) clear(el, h('img', { src: target.image, alt: target.path }));
    else {
      const embedded = await call<VaultNote>('chat_vault_read', { id, path: target.path, create: false });
      clear(el, h('button', { on: { click: () => void this.open(target.path) } }, target.path), h('span', {}, embedded.text));
    }
  }

  private async compare() {
    const note = current;
    if (!note) return;
    const disk = await call<VaultNote>('chat_vault_read', { id: note.id, path: note.path, create: false });
    if (this.disposed || current !== note) return;
    const column = (label: string, text: string) => h('section', {}, h('strong', {}, label), h('pre', {}, text));
    await modal((close) => h('div', {}, modalHeader('Compare', close), h('div', { class: 'notes-compare' }, column('Your edits', note.text), column('On disk', disk.text))), true);
  }

  private status() {
    this.saveButton.disabled = this.pending || !current || !dirty(current) || current.conflict;
    clear(this.warning);
    if (current?.conflict)
      clear(
        this.warning,
        'This note changed on disk.',
        button({ label: 'Compare', size: 'sm', onClick: () => void this.compare() }),
        button({
          label: 'Reload',
          size: 'sm',
          onClick: () => {
            if (current) void this.open(current.path);
          },
        })
      );
  }

  private async refresh() {
    const vault = await tree();
    if (this.disposed || !vault || vault.id !== this.vault?.id) return;
    this.vault = vault;
    if (this.query.value) void this.search();
    else this.drawFiles();
    const note = current;
    if (!note) return;
    const { id, path, base } = note;
    const disk = await invoke<VaultNote>('chat_vault_read', { id, path, create: false }).catch(() => null);
    if (current === note && base === note.base) {
      note.conflict = disk?.hash !== base.hash;
      this.status();
    }
  }

  private async save() {
    const note = current;
    if (!note || note.conflict || this.pending) return;
    const { id, path, base, text } = note;
    const edit = sourcePatch(base.text, text);
    if (!edit) return;
    this.pending = true;
    this.status();
    try {
      const saved = await call<VaultNote | null>('chat_vault_patch', { id, path, base, ...edit });
      if (!saved) note.conflict = true;
      else {
        note.base = saved;
        await this.refresh();
      }
    } finally {
      this.pending = false;
      this.status();
    }
  }
}
