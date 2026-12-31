/**
 * What a chat made: its Outputs panel (Onyx's Craft outputs), with its artifacts and the files
 * its code left in its workspace. Canvases, apps and sheets open in the side panel or as text;
 * images show as thumbnails; files can be saved anywhere. Every chat's artifacts together are the
 * Library's Artifacts gallery (`gallery.ts`); workspace files are listed only here.
 */
import { workspaceVideo } from '../chat/coderun';
import { appFrame, mouseHint } from './app-view';
import { diagramFrame } from './diagrams';
import { openArtifact } from './artifact-panel';
import { closePanel, openSidePanel } from './side-panel';
import { splitSheets } from './sheet';
import { showValues } from './sheet-values';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { markdown } from '../ui/markdown';
import { invoke, reportError } from '../core/call';
import { modal, toast } from '../ui/overlay';
import { timeLabel } from '../core/clock';
import { fileSize } from '../core/format';
import { navigate, state } from '../core/state';
import { iconButton, modalHeader } from '../ui/ui';
import { waitForImage } from '../ui/loader';

/** A sheet as plain tables with its values. */
function sheetTables(content: string): HTMLElement {
  const sheets = splitSheets(content);
  const cells = sheets.map((s) => s.rows.map((row, r) => row.map((cell) => h(r ? 'td' : 'th', {}, cell))));
  const tables = sheets.map((s, i) =>
    h(
      'div',
      {},
      s.name ? h('h4', {}, s.name) : null,
      h(
        'table',
        {},
        cells[i]!.map((row) => h('tr', {}, row))
      )
    )
  );
  return h('div', { class: 'markdown' }, tables, showValues(sheets, cells));
}

export interface Output {
  conversationId: string;
  kind: 'document' | 'slides' | 'app' | 'sheet' | 'diagram' | 'code' | 'image' | 'video' | 'file';
  title: string;
  id: string;
  bytes: number;
  at?: string | null;
}

const KINDS: [Output['kind'] | 'all', string, string][] = [
  ['all', 'All', 'grid'],
  ['document', 'Documents', 'file'],
  ['slides', 'Presentations', 'monitor'],
  ['app', 'Apps', 'apps'],
  ['sheet', 'Sheets', 'table'],
  ['image', 'Images', 'image'],
  ['video', 'Videos', 'video'],
  ['file', 'Files', 'files'],
];

function fileUrl(conversationId: string, path: string): string {
  const windows = navigator.userAgent.includes('Windows');
  return `${windows ? 'http://cortexapp.localhost' : 'cortexapp://localhost'}/sandbox/${conversationId}/${path.split('/').map(encodeURIComponent).join('/')}`;
}

/** Opens what an output is: a canvas in the panel (or as text), an image large, a file saved. */
async function openOutput(o: Output, inPanel: boolean) {
  try {
    // In a chat, files open as side-panel tabs (Open WebUI's files beside the chat).
    if (inPanel && (o.kind === 'image' || o.kind === 'file')) {
      const ext = o.id.split('.').pop()?.toLowerCase() ?? '';
      const save = iconButton({
        icon: 'download',
        title: 'Save a copy',
        size: 'sm',
        onClick: () => void invoke<boolean>('chat_save_output', { conversationId: o.conversationId, path: o.id }).then((saved) => saved && toast('File saved.')),
      });
      const head = h(
        'div',
        { class: 'panel-head' },
        icon(o.kind === 'image' ? 'image' : 'file', 15),
        h('strong', { class: 'panel-title no-translate' }, o.title),
        h('span', { class: 'spacer' }),
        save,
        iconButton({ icon: 'close', title: 'Close', size: 'sm', onClick: closePanel })
      );
      let body: HTMLElement;
      if (o.kind === 'image') body = h('img', { src: fileUrl(o.conversationId, o.id), alt: o.title });
      else {
        const text = await invoke<string>('chat_workspace_text', { conversationId: o.conversationId, path: o.id });
        body =
          ext === 'md' || ext === 'markdown'
            ? h('div', { class: 'markdown' }, markdown(text))
            : ext === 'csv' || ext === 'tsv'
              ? h(
                  'div',
                  { class: 'markdown' },
                  h(
                    'table',
                    {},
                    text
                      .trim()
                      .split(/\r?\n/)
                      .slice(0, 500)
                      .map((line, i) =>
                        h(
                          'tr',
                          {},
                          line.split(ext === 'tsv' ? '\t' : ',').map((cell) => h(i ? 'td' : 'th', {}, cell.replace(/^"|"$/g, '')))
                        )
                      )
                  )
                )
              : h('pre', { class: 'no-translate' }, text);
      }
      openSidePanel(`file:${o.conversationId}:${o.id}`, h('div', { class: 'panel-inner' }, head, h('div', { class: 'file-tab-body' }, body)), o.title);
      return;
    }
    if (o.kind === 'image') {
      void modal((close) =>
        h('div', { class: 'dialog-small wide' }, modalHeader(h('h2', { class: 'no-translate' }, o.title), close, { flush: true }), h('img', { class: 'output-image-large', src: fileUrl(o.conversationId, o.id), alt: o.title }))
      );
      return;
    }
    if (o.kind === 'video') {
      void modal((close) =>
        h(
          'div',
          { class: 'dialog-small wide' },
          modalHeader(h('h2', { class: 'no-translate' }, o.title), close, { flush: true }),
          workspaceVideo(fileUrl(o.conversationId, o.id), { class: 'output-image-large', controls: true, autoplay: true, loop: true }, { conversationId: o.conversationId, path: o.id })
        )
      );
      return;
    }
    if (o.kind === 'file') {
      if (await invoke<boolean>('chat_save_output', { conversationId: o.conversationId, path: o.id })) toast('File saved.');
      return;
    }
    // In a chat, an artifact opens in the artifact panel, with its header and history.
    if (inPanel && (await openArtifact(o.id))) return;
    const canvas = await invoke<{ id: string; title: string; kind: string; versions: { content: string }[] }>('chat_get_canvas', { id: o.id });
    const content = canvas.versions[canvas.versions.length - 1]?.content ?? '';
    const body = canvas.kind === 'sheet' ? sheetTables(content) : canvas.kind === 'slides' ? h('div', { class: 'markdown' }, diagramFrame(content, 'marp')) : h('div', { class: 'markdown' }, markdown(content));
    // Outside a chat there is no side panel: a dialog shows it, with a way to its chat.
    if (!inPanel) {
      const toChat = h('button', { class: 'btn btn-secondary btn-sm' }, icon('chat', 14), 'Open its chat');
      void modal((close) => {
        toChat.addEventListener('click', () => {
          close();
          navigate({ kind: 'chat', id: o.conversationId });
        });
        return h(
          'div',
          { class: 'dialog-small wide' },
          modalHeader(h('h2', { class: 'no-translate' }, canvas.title), close, { flush: true }),
          canvas.kind === 'app'
            ? h('div', { class: 'output-app' }, mouseHint(canvas.versions[canvas.versions.length - 1]?.content ?? ''), appFrame(canvas.id, canvas.versions.length))
            : h('div', { class: 'output-body output-dialog' }, body),
          h('div', { class: 'dialog-actions' }, h('span', { class: 'spacer' }), toChat)
        );
      });
      return;
    }
  } catch (e) {
    reportError(e);
  }
}

function card(o: Output, showChat: boolean): HTMLElement {
  const chat = state.conversations.find((c) => c.id === o.conversationId);
  const kind = KINDS.find(([k]) => k === o.kind);
  return h(
    'button',
    { class: `output-card kind-${o.kind}`, title: o.id, on: { click: () => void openOutput(o, !showChat) } },
    o.kind === 'image'
      ? waitForImage(h('img', { class: 'output-thumb', src: fileUrl(o.conversationId, o.id), alt: '', loading: 'lazy' }))
      : o.kind === 'video'
        ? workspaceVideo(fileUrl(o.conversationId, o.id), { class: 'output-thumb', muted: true, preload: 'metadata' }, { conversationId: o.conversationId, path: o.id })
        : h('div', { class: 'output-icon' }, icon(kind?.[2] ?? 'file', 22)),
    h(
      'div',
      { class: 'output-meta' },
      h('strong', { class: 'output-title' }, o.title || 'Untitled'),
      h('small', { class: 'muted' }, [kind?.[1].replace(/s$/, ''), fileSize(o.bytes), o.at ? timeLabel(o.at) : ''].filter(Boolean).join(' · '))
    ),
    showChat && chat
      ? h(
          'span',
          {
            class: 'output-chat',
            on: {
              click: (e: MouseEvent) => {
                e.stopPropagation();
                navigate({ kind: 'chat', id: chat.id });
              },
            },
          },
          icon('chat', 12),
          chat.title || 'Chat'
        )
      : null
  );
}

/** The chat's Outputs panel. */
export async function openOutputsPanel(conversationId: string) {
  const list = h('div', { class: 'output-grid compact' }, h('p', { class: 'muted small' }, 'Loading…'));
  openSidePanel(
    `outputs:${conversationId}`,
    h(
      'div',
      { class: 'panel-inner' },
      h('div', { class: 'panel-head' }, h('strong', { class: 'panel-title' }, 'Outputs'), h('span', { class: 'spacer' }), iconButton({ icon: 'close', title: 'Close', size: 'sm', onClick: closePanel })),
      h('div', { class: 'panel-body' }, list)
    ),
    'Outputs'
  );
  try {
    const outputs = await invoke<Output[]>('chat_outputs', { conversationId });
    clear(list, outputs.length ? outputs.map((o) => card(o, false)) : h('p', { class: 'muted small' }, 'Nothing yet. Canvases, apps, sheets, generated images and files this chat makes show up here.'));
  } catch (e) {
    clear(list, h('p', { class: 'error-text' }, String(e)));
  }
}
