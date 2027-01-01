/** Libraries: document collections the assistant searches, with a search box to test them. */
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { confirmDialog, modal, popover, promptText, toast } from '../ui/overlay';
import { timeLabel } from '../core/clock';
import { characterCount } from '../core/format';
import { modalHeader } from '../ui/ui';
import { choice, json, showAdvanced } from '../core/prefs';
import { call, invoke, reported, shown } from '../core/call';
import { translateFailure } from '../core/i18n';
import { openConnections } from '../core/connections';
import { plural } from '../core/plural';
import { classificationBadge, classificationItems, classifies } from '../canvas/classification';
import type { Classification } from '../core/generated/ipc';
import { selfTestSection } from './library-self-test';
import { shortDate } from '../core/locale';

interface Doc {
  id: string;
  name: string;
  source?: string;
  chars: number;
  addedAt: string;
}

export interface Library {
  id: string;
  name: string;
  description: string;
  createdAt: string;
  documents: Doc[];
  /** Folders mirrored into the library. */
  folders: string[];
  /** Connectors whose documents (MCP resources) are mirrored into the library. */
  connectors?: string[];
  syncedAt?: string;
  /** Mirrored folders the last sync did not read: a link is in their place. */
  notRead?: string[];
  /** Links in them that the last sync left out. */
  leftLinks?: string[];
  /** Who may read it (R5.10): confidential stays with models on this computer and off a vector store elsewhere. */
  classification?: Classification;
}

/** How the mirrored folder `f` stands: when it was read, or what to do when it no longer is. */
export function folderState(lib: { notRead?: string[]; syncedAt?: string }, f: string): HTMLElement {
  if (lib.notRead?.includes(f)) return h('span', { class: 'error-text' }, 'No longer updated: a link is in the place of this folder. Its documents stay as they were. Choose the folder again to go on.');
  return h('span', { class: 'muted' }, lib.syncedAt ? `synced ${timeLabel(lib.syncedAt)}` : '');
}

/** The folder `f` by its whole path, which is always seen, and under it how it stands. */
export const folderPlace = (lib: Parameters<typeof folderState>[0], f: string): HTMLElement => h('div', { class: 'root-text' }, h('bdi', { class: 'root-path', dir: 'ltr' }, f), folderState(lib, f));

/** The links that the last sync left out, also one that ran by itself. */
export function leftOut(links: string[] | undefined): HTMLElement | null {
  if (!links?.length) return null;
  return h(
    'p',
    { class: 'hint' },
    plural(links.length, { one: '{0} link leads outside the mirrored folder, so it was left out: {1}', other: '{0} links lead outside the mirrored folder, so they were left out: {1}' }, links.slice(0, 3).join(', '))
  );
}

interface SyncReport {
  added: number;
  updated: number;
  removed: number;
  errors: string[];
  /** Links in a mirrored folder that lead outside of it: not followed. */
  links: string[];
  /** Mirrored folders with a link in their place: not read. */
  replaced: string[];
}

interface Passage {
  library: string;
  document: string;
  passage: number;
  text: string;
  score: number;
}

const api = {
  list: () => invoke<Library[]>('chat_list_libraries'),
  create: (name: string, description: string) => invoke<Library>('chat_create_library', { name, description }),
  remove: (id: string) => invoke<void>('chat_delete_library', { id }),
  add: (id: string) => invoke<{ library: Library; errors: string[] } | null>('chat_add_documents', { id }),
  removeDoc: (libraryId: string, documentId: string) => invoke<Library>('chat_delete_document', { libraryId, documentId }),
  search: (query: string, libraryId: string | null) => invoke<Passage[]>('chat_search_libraries', { query, libraryId }),
};

/** A document's indexed text, with find-in-text. */
function previewDocument(libraryId: string, documentId: string, name: string) {
  void modal((close) => {
    const body = h('pre', { class: 'doc-preview' }, 'Loading…');
    const find = h('input', { class: 'input', type: 'search', placeholder: 'Find in this document' });
    let text = '';
    const render = () => {
      const q = find.value.trim();
      if (!q) return void (body.textContent = text);
      const pattern = new RegExp(`(${q.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')})`, 'gi');
      clear(
        body,
        text.split(pattern).map((piece, i) => (i % 2 ? h('mark', {}, piece) : piece))
      );
      body.querySelector('mark')?.scrollIntoView({ block: 'center' });
    };
    find.addEventListener('input', render);
    void invoke<string>('chat_document_text', { libraryId, documentId })
      .then((t) => {
        text = t;
        render();
      })
      .catch((e) => (body.textContent = String(e)));
    return h('div', { class: 'dialog-small wide' }, modalHeader(name, close, { flush: true }), find, body);
  });
}

/** Favourite libraries and documents, and how documents are listed (kept on this device). */
const FAV_KEY = 'cortex.libraryFavourites';
const SORT_KEY = 'cortex.librarySort';
type DocSort = 'favourites' | 'name' | 'newest' | 'largest';

const favouritesPref = json<string[]>(FAV_KEY, () => []);
const docSortPref = choice<DocSort>(SORT_KEY, ['favourites', 'name', 'newest', 'largest'], 'favourites');

function favourites(): Set<string> {
  const saved = favouritesPref.get();
  return new Set(Array.isArray(saved) ? saved : []);
}

function toggleFavourite(id: string) {
  const all = favourites();
  if (all.has(id)) all.delete(id);
  else all.add(id);
  favouritesPref.set([...all]);
}

function docSort(): DocSort {
  return docSortPref.get();
}

export function sortDocs<T extends { id: string; name: string; chars: number; addedAt: string }>(docs: T[], how: DocSort, favs: Set<string>, filter: string): T[] {
  const shown = docs.filter((d) => !filter || d.name.toLowerCase().includes(filter.toLowerCase()));
  const by = {
    favourites: (a: T, b: T) => Number(favs.has(b.id)) - Number(favs.has(a.id)) || b.addedAt.localeCompare(a.addedAt),
    name: (a: T, b: T) => a.name.localeCompare(b.name, undefined, { numeric: true }),
    newest: (a: T, b: T) => b.addedAt.localeCompare(a.addedAt),
    largest: (a: T, b: T) => b.chars - a.chars,
  }[how];
  return [...shown].sort(by);
}

/** Asks for a name and creates an empty library; its id, or null when cancelled or failed (shown). */
export async function createLibrary(): Promise<string | null> {
  const name = await promptText('New library', '', 'e.g. Energy regulation', 'Create');
  if (!name) return null;
  try {
    return (await reported(api.create(name, ''))).id;
  } catch {
    // Already shown.
    return null;
  }
}

/** Every library, for the Library's counts and search. */
export function listLibraries(): Promise<Library[]> {
  return api.list();
}

/** A library's advanced details; the self-test reads every document, so only once opened. */
function advancedDetails(libraryId: string): HTMLElement {
  const details = h('details', { class: 'library-advanced' }, h('summary', {}, 'Advanced details'));
  details.addEventListener('toggle', () => {
    if (details.open && details.childElementCount === 1) details.append(selfTestSection(libraryId));
  });
  return details;
}

export class LibrariesPage {
  private docFilter = '';
  readonly el = h('div', { class: 'page' });
  readonly key = 'page:libraries';
  private libraries: Library[] = [];
  private open: string | null = null;
  private body = h('div', { class: 'libraries' });

  /** `only`: show that library alone, without "New library" (a project's library, R4.8). */
  constructor(private readonly only: string | null = null) {
    const create = h('button', { class: 'btn btn-primary' }, icon('plus', 16), 'New library');
    create.addEventListener('click', async () => {
      const id = await createLibrary();
      if (!id) return;
      this.open = id;
      await reported(this.load()).catch(() => undefined);
    });
    this.el.append(
      h(
        'header',
        { class: 'page-header' },
        h(
          'div',
          {},
          h('h1', {}, 'Libraries'),
          h('p', { class: 'muted' }, 'Collections of documents the assistant searches when answering, and cites. They stay on this device unless you set a Qdrant server elsewhere to search by meaning.')
        ),
        only ? null : h('div', { class: 'page-actions' }, create)
      ),
      this.body
    );
    void this.load();
  }

  private async load() {
    const all = await api.list();
    this.libraries = this.only ? all.filter((l) => l.id === this.only) : all;
    if (!this.open && this.libraries[0]) this.open = this.libraries[0].id;
    this.render();
  }

  private render() {
    if (!this.libraries.length) {
      clear(
        this.body,
        h(
          'div',
          { class: 'empty-state' },
          h('div', { class: 'empty-icon' }, icon('library', 22)),
          h('h3', {}, 'No libraries yet'),
          h('p', { class: 'muted' }, 'Create a library and add PDFs, Markdown, text, HTML or code. The assistant searches them when your question needs them.')
        )
      );
      return;
    }
    const tabs = h(
      'div',
      { class: 'tabs' },
      [...this.libraries]
        .sort((a, b) => Number(favourites().has(b.id)) - Number(favourites().has(a.id)))
        .map((l) =>
          h(
            'button',
            {
              class: `tab${this.open === l.id ? ' active' : ''}`,
              on: {
                click: () => {
                  this.open = l.id;
                  this.render();
                },
              },
            },
            `${favourites().has(l.id) ? '★ ' : ''}${l.name} ${l.documents.length}`
          )
        )
    );
    const lib = this.libraries.find((l) => l.id === this.open) ?? this.libraries[0]!;
    const add = h('button', { class: 'btn btn-primary' }, icon('upload', 15), 'Add documents');
    add.addEventListener('click', async () => {
      add.textContent = 'Indexing…';
      try {
        const result = await reported(api.add(lib.id));
        if (result) {
          if (result.errors.length) toast(result.errors.map(translateFailure).join(' '), 'error');
          else toast('Documents added.');
        }
      } catch {
        // Already shown.
      }
      await this.load();
    });
    // A folder mirrored into the library: new, changed and deleted files follow (synced at start,
    // every 10 minutes, and on demand).
    const report = (r: SyncReport | null) => {
      if (!r) return;
      const parts = [r.added && `${r.added} added`, r.updated && `${r.updated} updated`, r.removed && `${r.removed} removed`].filter(Boolean);
      toast(parts.length ? `Synced: ${parts.join(', ')}.` : 'Already up to date.');
      // One at a time on screen: what the person has to do comes before what was left out.
      if (r.replaced.length) toast(`A link is in the place of the mirrored folder ${r.replaced[0]!}, so it was not read. Its documents stay. To go on, choose the folder again.`, 'error');
      else if (r.errors.length) toast(r.errors.slice(0, 3).map(translateFailure).join(' '), 'error');
      else if (r.links.length)
        toast(plural(r.links.length, { one: '{0} link leads outside the mirrored folder, so it was left out: {1}', other: '{0} links lead outside the mirrored folder, so they were left out: {1}' }, r.links.slice(0, 3).join(', ')), 'info');
    };
    /** The folder chosen takes the place of `old`, which is no longer mirrored. */
    const chooseAgain = async (old: string) => {
      const chosen = await call<SyncReport | null>('chat_add_library_folder', { id: lib.id }).catch(() => null);
      if (!chosen) return;
      // `old` goes now, so there is nothing more to do about it.
      report({ ...chosen, replaced: chosen.replaced.filter((f) => f !== old) });
      if (chosen.replaced.includes(old)) await call<SyncReport>('chat_delete_library_folder', { id: lib.id, folder: old }).catch(() => null);
      await this.load();
    };
    const addPage = h('button', { class: 'btn btn-secondary' }, icon('globe', 15), 'Add a web page');
    addPage.addEventListener('click', async () => {
      const url = await promptText('Add a web page', '', 'https://example.com/article', 'Add');
      if (!url) return;
      toast('Fetching the page…');
      await call('chat_add_web_page', { libraryId: lib.id, url }).then(() => toast('Page added.'), shown);
      await this.load();
    });
    // A Notion (or Confluence, or notes app) export: every page becomes a document.
    const importZip = h('button', { class: 'btn btn-secondary', title: 'A ZIP export from Notion, Confluence or a notes app: each page becomes a document' }, icon('download', 15), 'Import an export');
    importZip.addEventListener('click', async () => {
      try {
        const r = await call<{ added: number; skipped: string[] } | null>('chat_import_archive', { libraryId: lib.id });
        if (r) {
          toast(
            r.skipped.length
              ? plural(r.added, { one: 'Added {0} page; {1} left out ({2}).', other: 'Added {0} pages; {1} left out ({2}).' }, r.skipped.length, r.skipped.slice(0, 2).map(translateFailure).join('; '))
              : plural(r.added, { one: 'Added {0} page.', other: 'Added {0} pages.' }),
            r.added ? 'info' : 'error'
          );
        }
      } catch {
        // Already shown.
      }
      await this.load();
    });
    const addFolder = h('button', { class: 'btn btn-secondary' }, icon('folder', 15), 'Mirror a folder');
    addFolder.addEventListener('click', async () => {
      addFolder.textContent = 'Indexing…';
      try {
        report(await call<SyncReport | null>('chat_add_library_folder', { id: lib.id }));
      } catch {
        // Already shown.
      }
      await this.load();
    });
    const addConnector = h('button', { class: 'btn btn-secondary' }, icon('plug', 15), 'Mirror a connection');
    addConnector.addEventListener('click', async () => {
      const list = await invoke<{ id: string; name: string; mirrored: boolean }[]>('chat_library_connectors', { id: lib.id }).catch(() => []);
      const close = popover(
        addConnector,
        h(
          'div',
          { class: 'menu' },
          h('div', { class: 'menu-heading' }, 'Index the documents of'),
          list.length
            ? list.map((c) =>
                h(
                  'button',
                  {
                    class: 'menu-item',
                    disabled: c.mirrored,
                    on: {
                      click: async () => {
                        close();
                        addConnector.textContent = 'Indexing…';
                        try {
                          report(await call<SyncReport>('chat_set_library_connector', { id: lib.id, connectorId: c.id, on: true }));
                        } catch {
                          // Already shown.
                        }
                        await this.load();
                      },
                    },
                  },
                  icon('plug', 15),
                  h('span', {}, c.name),
                  c.mirrored ? h('small', { class: 'muted' }, 'mirrored') : null
                )
              )
            : [
                h('div', { class: 'menu-empty muted' }, 'No connections yet.'),
                h(
                  'button',
                  {
                    class: 'menu-item',
                    on: {
                      click: () => {
                        close();
                        openConnections();
                      },
                    },
                  },
                  icon('plug', 15),
                  h('span', {}, 'Add one in Connections')
                ),
              ]
        )
      );
    });
    const connectorRows = (lib.connectors ?? []).map((id) => {
      const count = lib.documents.filter((d) => d.source?.startsWith(`mcp:${id}:`)).length;
      return h(
        'div',
        { class: 'doc-row' },
        icon('plug', 16),
        h('span', { class: 'doc-name', dataset: { connector: id } }, id),
        h('span', { class: 'muted' }, plural(count, { one: '{0} document', other: '{0} documents' })),
        h(
          'button',
          {
            class: 'link-btn',
            on: {
              click: async () => {
                report(await call<SyncReport>('chat_sync_library', { id: lib.id }).catch(() => null));
                await this.load();
              },
            },
          },
          'Sync now'
        ),
        h(
          'button',
          {
            class: 'icon-btn small',
            title: 'Stop mirroring (its documents leave the library)',
            on: {
              click: async () => {
                report(await call<SyncReport>('chat_set_library_connector', { id: lib.id, connectorId: id, on: false }).catch(() => null));
                await this.load();
              },
            },
          },
          icon('close', 15)
        )
      );
    });
    const connectors = connectorRows.length ? h('div', { class: 'folder-list' }, connectorRows) : null;
    if (connectors) {
      // Their names, once the list of connectors answers.
      void invoke<{ id: string; name: string }[]>('chat_library_connectors', { id: lib.id })
        .then((all) => {
          connectors.querySelectorAll<HTMLElement>('[data-connector]').forEach((el) => {
            el.textContent = all.find((c) => c.id === el.dataset.connector)?.name ?? el.textContent;
          });
        })
        .catch(() => undefined);
    }
    const folders = lib.folders.length
      ? h(
          'div',
          { class: 'folder-list' },
          lib.folders.map((f) =>
            h(
              'div',
              { class: 'doc-row' },
              icon('folder', 16),
              folderPlace(lib, f),
              lib.notRead?.includes(f)
                ? h('button', { class: 'link-btn', on: { click: () => void chooseAgain(f) } }, 'Choose again')
                : h(
                    'button',
                    {
                      class: 'link-btn',
                      on: {
                        click: async () => {
                          report(await call<SyncReport>('chat_sync_library', { id: lib.id }).catch(() => null));
                          await this.load();
                        },
                      },
                    },
                    'Sync now'
                  ),
              h(
                'button',
                {
                  class: 'icon-btn small',
                  title: 'Stop mirroring (its documents leave the library)',
                  on: {
                    click: async () => {
                      report(await invoke<SyncReport>('chat_delete_library_folder', { id: lib.id, folder: f }));
                      await this.load();
                    },
                  },
                },
                icon('close', 15)
              )
            )
          )
        )
      : null;
    // Who may read it, as for an artifact: a confidential library stays on this computer.
    const classify = h('button', { class: 'btn btn-secondary', title: 'Who may read this library' }, icon('shield', 15), 'Classification', classificationBadge(lib.classification, true));
    classify.addEventListener('click', () => {
      const close = popover(
        classify,
        h(
          'div',
          { class: 'menu' },
          classificationItems(
            lib.classification ?? 'internal',
            () => close(),
            async (c) => {
              await call('chat_set_library_classification', { id: lib.id, classification: c }).catch(shown);
              await this.load();
            }
          )
        )
      );
    });
    const remove = h('button', { class: 'btn btn-danger' }, 'Delete library');
    remove.addEventListener('click', async () => {
      if (!(await confirmDialog('Delete library?', `“${lib.name}” and its ${lib.documents.length} documents will be removed from this device.`))) return;
      await api.remove(lib.id);
      this.open = null;
      await this.load();
    });
    // Select documents to remove several at once.
    const selected = new Set<string>();
    const removeSelected = h('button', { class: 'btn btn-danger btn-sm', hidden: true });
    const moveSelected = h('button', { class: 'btn btn-secondary btn-sm', hidden: true }, 'Move to…');
    moveSelected.addEventListener('click', () => void this.moveDocs(moveSelected, lib.id, [...selected]));
    const syncSelection = () => {
      moveSelected.hidden = selected.size === 0 || this.libraries.length < 2;
      removeSelected.hidden = selected.size === 0;
      removeSelected.textContent = `Remove ${selected.size} selected`;
    };
    removeSelected.addEventListener('click', async () => {
      if (
        !(await confirmDialog(plural(selected.size, { one: 'Remove {0} document?', other: 'Remove {0} documents?' }), `They leave “${lib.name}”. Files in mirrored folders come back on the next sync unless the folder stops being mirrored.`))
      )
        return;
      for (const id of selected) await reported(api.removeDoc(lib.id, id)).catch(shown);
      toast(plural(selected.size, { one: '{0} document removed.', other: '{0} documents removed.' }));
      await this.load();
    });
    const selectAll = h('input', { type: 'checkbox', title: 'Select all' });
    selectAll.addEventListener('change', () => {
      for (const box of docsEl.querySelectorAll<HTMLInputElement>('.doc-select')) {
        box.checked = selectAll.checked;
        box.dispatchEvent(new Event('change'));
      }
    });
    const docsEl: HTMLElement = lib.documents.length
      ? h(
          'div',
          { class: 'doc-list' },
          h('div', { class: 'doc-row doc-head' }, selectAll, h('span', { class: 'doc-name muted' }, `${lib.documents.length} documents`), h('span', { class: 'spacer' }), moveSelected, removeSelected),
          (() => {
            const filter = h('input', { class: 'input doc-filter', placeholder: 'Filter documents', value: this.docFilter, 'aria-label': 'Filter documents' });
            filter.addEventListener('change', () => {
              this.docFilter = filter.value.trim();
              this.render();
            });
            const sort = h(
              'select',
              { class: 'input doc-sort', 'aria-label': 'Sort documents' },
              ...(
                [
                  ['favourites', 'Favourites first'],
                  ['newest', 'Newest'],
                  ['name', 'Name'],
                  ['largest', 'Largest'],
                ] as const
              ).map(([v, label]) => h('option', { value: v, selected: docSort() === v }, label))
            );
            sort.addEventListener('change', () => {
              docSortPref.set(sort.value as DocSort);
              this.render();
            });
            const libFav = h(
              'button',
              {
                class: 'btn btn-secondary btn-sm',
                title: 'Favourite libraries come first',
                on: {
                  click: () => {
                    toggleFavourite(lib.id);
                    this.render();
                  },
                },
              },
              favourites().has(lib.id) ? '★ Favourite' : '☆ Favourite'
            );
            return h('div', { class: 'doc-row doc-tools' }, filter, sort, h('span', { class: 'spacer' }), libFav);
          })(),
          sortDocs(lib.documents, docSort(), favourites(), this.docFilter).map((d) => {
            const box = h('input', { type: 'checkbox', class: 'doc-select' });
            box.addEventListener('change', () => {
              if (box.checked) selected.add(d.id);
              else selected.delete(d.id);
              syncSelection();
            });
            return h(
              'div',
              { class: 'doc-row' },
              box,
              h(
                'button',
                {
                  class: `icon-btn small fav-star${favourites().has(d.id) ? ' on' : ''}`,
                  title: favourites().has(d.id) ? 'Remove from favourites' : 'Add to favourites',
                  on: {
                    click: () => {
                      toggleFavourite(d.id);
                      this.render();
                    },
                  },
                },
                favourites().has(d.id) ? '★' : '☆'
              ),
              icon('file', 16),
              h('button', { class: 'doc-name link-like', title: 'Preview its text', on: { click: () => previewDocument(lib.id, d.id, d.name) } }, d.name),
              h('span', { class: 'muted' }, characterCount(d.chars)),
              h('span', { class: 'muted' }, shortDate(d.addedAt)),
              h('button', { class: 'icon-btn small', title: 'Move to another library', on: { click: (e: MouseEvent) => void this.moveDocs(e.currentTarget as HTMLElement, lib.id, [d.id]) } }, icon('forward', 15)),
              h(
                'button',
                {
                  class: 'icon-btn small',
                  title: 'Remove',
                  on: {
                    click: async () => {
                      await api.removeDoc(lib.id, d.id);
                      await this.load();
                    },
                  },
                },
                icon('trash', 15)
              )
            );
          })
        )
      : h('p', { class: 'muted empty-line' }, 'Add documents to search this library.');
    const docs = docsEl;
    const query = h('input', { class: 'input', placeholder: `Try a search in ${lib.name}` });
    const results = h('div', { class: 'passage-list' });
    query.addEventListener('keydown', async (e) => {
      if (e.key !== 'Enter' || !query.value.trim()) return;
      const hits = await api.search(query.value, lib.id);
      clear(
        results,
        hits.length
          ? hits.map((p) =>
              h(
                'div',
                { class: 'passage' },
                h('div', { class: 'passage-head' }, icon('file', 14), h('strong', {}, p.document), h('span', { class: 'muted' }, `passage ${p.passage + 1} · score ${p.score}`)),
                h('p', {}, p.text.length > 420 ? `${p.text.slice(0, 420)}…` : p.text)
              )
            )
          : h('p', { class: 'muted' }, 'No matching passages.')
      );
    });
    clear(
      this.body,
      tabs,
      h('div', { class: 'library-actions' }, add, addFolder, addConnector, addPage, importZip, h('span', { class: 'spacer' }), classifies(lib.classification) ? classify : null, remove),
      folders,
      leftOut(lib.leftLinks),
      connectors,
      docs,
      h('div', { class: 'section-title' }, 'Test a search'),
      h('div', { class: 'search-wrap' }, icon('search', 16), query),
      results,
      showAdvanced.get() ? advancedDetails(lib.id) : null
    );
  }

  /** Moves documents to a library chosen from a menu. */
  private async moveDocs(anchor: HTMLElement, from: string, ids: string[]) {
    const others = this.libraries.filter((l) => l.id !== from);
    if (!others.length) return void toast('Make another library first.');
    const close = popover(
      anchor,
      h(
        'div',
        { class: 'menu' },
        h('div', { class: 'menu-heading' }, plural(ids.length, { one: 'Move to', other: 'Move {0} documents to' })),
        others.map((l) =>
          h(
            'button',
            {
              class: 'menu-item',
              on: {
                click: async () => {
                  close();
                  for (const id of ids) await call('chat_move_document', { libraryId: from, documentId: id, to: l.id }).catch(shown);
                  toast(`Moved to ${l.name}.`);
                  await this.load();
                },
              },
            },
            icon('library', 15),
            h('span', {}, l.name)
          )
        )
      )
    );
  }

  update() {}
}
