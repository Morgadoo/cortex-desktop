/** Library's local vault. Keep an unsaved draft across Library remounts. */
import type { EditorView } from '@codemirror/view';
import { listen } from '../../../shared/tauri';
import { openLibrary } from '../core/library';
import { call, invoke } from '../core/call';
import type { VaultNote, VaultPanels, VaultTarget, VaultTree } from '../core/generated/ipc';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { confirmDialog, modal, promptText, toast } from '../ui/overlay';
import { button, emptyState, modalHeader } from '../ui/ui';
import { noteEditor, sourcePatch } from './notes-editor';
import { dailyPath, dailyTemplate, expandTemplate, outline, properties, propertyEdit, tagGroups, templatePaths } from './notes-tools';

type Draft = { id: string; path: string; base: VaultNote; text: string; conflict: boolean };
let current: Draft | undefined;
const normalized = (text: string) => text.replace(/\r\n?/g, '\n');
const dirty = (note: Draft) => normalized(note.base.text) !== note.text;
const tree = (query = '') => call<VaultTree | null>('chat_vault_tree', { query });

type Suggestion = { name: string; body: string };
let suggestion: Suggestion | undefined;

export function draftNote(draft: Suggestion) {
  suggestion = draft;
  openLibrary('notes');
}

export class NotesPage {
  el = h('div', { class: 'notes-page' });
  private files = h('div', { class: 'notes-files no-translate' });
  private pane = h('section', { class: 'notes-pane' });
  private side = h('section', { class: 'notes-side' });
  private panel?: 'Backlinks' | 'Outline' | 'Properties' | 'Tags';
  private metadata?: VaultPanels;
  private groups = new Map<string, Set<string>>();
  private tag?: string;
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
    this.query.oninput = () => {
      this.tag = undefined;
      void this.search();
    };
    this.query.onkeydown = (e) => {
      if (e.key === 'Enter') this.files.querySelector('button')?.click();
      if (e.key === 'Escape') {
        this.tag = undefined;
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
    } else {
      if (event.target instanceof HTMLElement && this.side.contains(event.target)) event.target.blur();
      void this.save();
    }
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
        suggestion ? h('p', { class: 'no-translate', style: { 'white-space': 'pre-wrap', 'overflow-wrap': 'anywhere' } }, suggestion.body) : null,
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
    const create = createVault ? (await promptText('Create vault', '', 'Vault name', 'Create'))?.trim() : null;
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

  private async newNote(draft?: Suggestion) {
    const name = (await promptText('New note', draft?.name ?? '', 'Note name', 'Create'))?.trim();
    if (name && !this.disposed) await this.open(name.replace(/(?:\.md)?$/i, '.md'), true, 1, { draft: draft?.body });
  }

  private mount(vault: VaultTree) {
    this.vault = vault;
    this.tag = undefined;
    this.metadata = undefined;
    this.groups.clear();
    void this.loadPanels(vault);
    if (suggestion) {
      void this.newNote(suggestion);
      suggestion = undefined;
    }
    const add = button({
      icon: 'plus',
      label: 'New note',
      size: 'sm',
      onClick: () => void this.newNote(),
    });
    const folder = button({ icon: 'folder', title: 'Open Obsidian folder', size: 'sm', onClick: () => void this.choose(false) });
    const create = button({ icon: 'plus', title: 'Create vault', size: 'sm', onClick: () => void this.choose(true) });
    const daily = button({ icon: 'calendar', title: "Today's note", size: 'sm', onClick: () => void this.today() });
    clear(this.el, h('div', { class: 'notes-layout' }, h('aside', {}, h('div', { class: 'notes-tools' }, add, daily, folder, create), this.query, this.files), this.pane, this.side));
    this.drawFiles();
    this.drawNote();
  }

  private async loadPanels(vault: VaultTree) {
    const data = await call<VaultPanels>('chat_vault_panels', { id: vault.id });
    if (this.disposed || this.vault !== vault) return;
    this.metadata = data;
    this.groups = tagGroups(data.tagged);
    this.drawPanel();
    if (this.tag) this.drawFiles();
  }

  private jump(anchor: number) {
    this.view?.dispatch({ selection: { anchor }, scrollIntoView: true });
    this.view?.focus();
  }

  private drawPanel() {
    const rail = h('div', { class: 'notes-rail' });
    const list = h('div', { class: 'notes-files notes-details' });
    const panel = this.panel;
    for (const [title, glyph] of [
      ['Backlinks', 'link'],
      ['Outline', 'list'],
      ['Properties', 'checklist'],
      ['Tags', 'tag'],
    ] as const) {
      const control = button({
        title,
        icon: glyph,
        size: 'sm',
        onClick: () => {
          this.panel = this.panel === title ? undefined : title;
          this.drawPanel();
        },
      });
      control.setAttribute('aria-expanded', String(panel === title));
      rail.append(control);
    }
    clear(this.side, rail, panel && list);
    if (!panel) return;
    list.append(h('strong', {}, panel));
    const row = (label: string, click: () => void) => h('button', { class: 'no-translate', on: { click } }, label);
    const note = current;
    const view = this.view;
    if (panel === 'Tags') {
      for (const [name, paths] of [...this.groups].sort(([a], [b]) => a.localeCompare(b))) {
        const item = row(`#${name} (${paths.size})`, () => {
          this.tag = this.tag === name ? undefined : name;
          this.query.value = this.tag ? `#${name}` : '';
          this.drawFiles();
        });
        item.style.setProperty('--tag-depth', String(Math.min(6, name.split('/').length - 1)));
        list.append(item);
      }
    } else if (note && view) {
      if (panel === 'Outline') {
        for (const { label, pos } of outline(note.text)) list.append(row(label, () => this.jump(pos)));
      } else if (panel === 'Properties') {
        for (const field of properties(note.text, this.metadata?.types ?? {})) {
          const attrs = { class: 'input', disabled: this.reading, value: field.value };
          const input = field.kind === 'list' ? h('textarea', attrs) : h('input', { ...attrs, type: field.kind, step: field.kind === 'number' ? 'any' : undefined, checked: field.value === 'true' });
          input.value = field.value;
          input.onchange = () => {
            if (view !== this.view || !input.reportValidity()) return;
            const value = input instanceof HTMLInputElement && field.kind === 'checkbox' ? String(input.checked) : input.value;
            view.dispatch({ changes: propertyEdit(field, value) });
          };
          list.append(h('label', { class: 'no-translate' }, field.key, input));
        }
      } else {
        const { id, path } = note;
        void call<[string, number, boolean][]>('chat_vault_mentions', { id, path }).then((hits) => {
          if (!this.side.contains(list)) return;
          for (const linked of [true, false]) {
            list.append(h('h4', {}, linked ? 'Linked mentions' : 'Unlinked mentions'));
            for (const [source, line, link] of hits) if (link === linked) list.append(row(`${source}:${line}`, () => void this.open(source, false, line)));
          }
        });
      }
    }
  }

  private async today() {
    const meta = this.metadata;
    const vault = this.vault;
    if (!meta || !vault || this.pending) return;
    const now = new Date();
    const path = dailyPath(meta.daily, now);
    if (current?.path === path) {
      this.view?.focus();
      return;
    }
    if (vault.paths.includes(path)) return this.open(path);
    let initial = '';
    if (meta.daily.template) {
      const template = dailyTemplate(vault.paths, meta.daily.template, meta.templates.folder);
      const source = await call<VaultNote>('chat_vault_read', { id: vault.id, path: template, create: false });
      if (this.disposed || this.vault?.id !== vault.id) return;
      initial = expandTemplate(source.text, path, meta.templates, now);
    }
    await this.open(path, true, 1, { daily: initial });
  }

  private async insertTemplate() {
    const meta = this.metadata;
    const view = this.view;
    const note = current;
    if (!meta || !view || !note || this.reading) return;
    const paths = templatePaths(this.vault?.paths ?? [], meta.templates.folder);
    if (!paths.length) {
      toast('No templates found.');
      return;
    }
    await modal((close) =>
      h(
        'div',
        {},
        modalHeader('Insert template', close),
        h(
          'div',
          { class: 'notes-files notes-templates no-translate' },
          paths.map((path) =>
            h(
              'button',
              {
                on: {
                  click: async () => {
                    close();
                    const source = await call<VaultNote>('chat_vault_read', { id: note.id, path, create: false });
                    if (this.disposed || view !== this.view || current !== note) return;
                    view.dispatch(view.state.replaceSelection(normalized(expandTemplate(source.text, note.path, meta.templates, new Date()))), { scrollIntoView: true });
                    view.focus();
                  },
                },
              },
              path
            )
          )
        )
      )
    );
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
      if (this.tag && !this.groups.get(this.tag)?.has(path)) continue;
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

  private async open(path: string, create = false, line = 1, { daily: initial, draft }: { daily?: string; draft?: string } = {}) {
    const id = this.vault?.id;
    if (!id || this.pending || !(await this.discard())) return;
    this.pending = true;
    const previous = current?.text;
    try {
      const base = initial === undefined ? await call<VaultNote>('chat_vault_read', { id, path, create }) : await call<VaultNote>('chat_vault_daily', { id, path, initial });
      if (this.disposed || previous !== current?.text) return;
      current = { id, path, base, text: normalized(base.text || draft || ''), conflict: false };
      this.tag = undefined;
      this.query.value = '';
      if (create) {
        this.reading = false;
        await this.refresh();
      }
      this.drawFiles();
      this.drawNote();
      if (this.view) this.jump(this.view.state.doc.line(Math.min(line, this.view.state.doc.lines)).from);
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
      this.drawPanel();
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
    const insert = button({ icon: 'files', title: 'Insert template', disabled: this.reading, onClick: () => void this.insertTemplate() });
    clear(this.pane, h('div', { class: 'notes-tools' }, h('strong', { class: 'no-translate' }, note.path), insert, toggle, this.saveButton), this.warning, host);
    this.view = noteEditor(
      host,
      note.text,
      this.reading,
      () => this.vault ?? vault,
      (text) => {
        note.text = text;
        if (this.panel === 'Outline' || this.panel === 'Properties') this.drawPanel();
        this.status();
      },
      (raw, el) => void this.follow(note, raw, el)
    );
    this.drawPanel();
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
    void this.loadPanels(vault);
    if (this.query.value && !this.tag) void this.search();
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
