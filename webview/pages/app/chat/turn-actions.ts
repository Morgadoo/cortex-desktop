/** What can be done with a finished turn: the buttons under it, its sources, versions and edits. */
import { api, type Conversation, type Part, type Turn } from '../core/api';
import type { VaultNote, VaultTree } from '../core/generated/ipc';
import { failureCard, limitCard, resumeCard } from './resume-card';
import { conversationPng } from './chatimage';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { pressed } from '../ui/kept-row';
import { markdown } from '../ui/markdown';
import { confirmDialog, modal, popover, promptText, toast } from '../ui/overlay';
import { sentLabel } from '../core/clock';
import { approvalNow, changed, navigate, state } from '../core/state';
import { lineDiff } from '../canvas/changes';
import { hostOf, pageOf, siteIcon } from '../ui/favicon';
import { bytesToBase64 } from '../core/format';
import { iconButton, modalHeader } from '../ui/ui';
import { showAdvanced } from '../core/prefs';
import { ANSWER_MENU, newestWork } from './simple-mode';
import { call, callQuiet, reported } from '../core/call';
import { numberLibraryCitations, openSourcesPanel } from './side-panels';
import { readyModel } from './ready-model';
import { viewCache } from './views';
import { asShown, CHAT_CHANGED, onDeleted, onShown } from './shown';
import { COST_UNKNOWN, replyCost } from './usage';
import { showContext } from './context-view';
import { refreshConversations, regenerate, modelLabel } from './send';
import { readAloudButton } from './speech';
import { openAnswerActions } from './answer-actions';
import { citedChats, resolveChat, type CitationTarget } from './chat-citations';
import { linkProjectCitations, markDecision } from './decision-actions';
import { closeEdit, editable, edits } from './open-edits';
import { drawActions, withActions } from './kept-actions';
import { keepRuns, savedReply } from './snippet-runs';
import { host, resultRows, stepDurations, textOf, renderParts } from './transcript';
import { routePill } from './route-pill';
import { failedSearches, nothingRead, onlyWikipedia, searchNotice } from './search-notice';
import { linkNotes } from './note-actions';
import { sourceSites } from './source-sites';
import { scrollBehavior, showCopied } from '../ui/motion';
import { dateTime } from '../core/locale';

/** Bookmarked turn indexes of the open conversations, kept in step with the saved ones. */
export const bookmarked = new Map<string, Set<number>>();

/** Long answers can be folded to a few lines, to scroll past them (LobeHub). */
const foldable = (turn: Turn) => textOf(turn.parts).length >= 2500;

/** Folds or unfolds the answer `from` is in; true when it is folded now. */
function foldAnswer(from: HTMLElement): boolean {
  const el = from.closest('.turn-assistant');
  if (!el) return false;
  const folded = el.classList.toggle('answer-folded');
  if (folded) el.scrollIntoView({ block: 'nearest' });
  return folded;
}

/** Marks a message to find again: listed in the chat's header and in search (Ctrl+K). */
export function bookmarkButton(turn: Turn, conversationId: string, size = 16): HTMLElement {
  const on = isBookmarked(turn, conversationId);
  const button = h('button', { class: `icon-btn small${on ? ' active' : ''}`, title: on ? 'Remove bookmark' : 'Bookmark' }, icon('bookmark', size));
  button.addEventListener('click', async () => {
    if ((await toggleBookmark(turn, conversationId)) !== null) drawActions(button);
  });
  return button;
}

const isBookmarked = (turn: Turn, conversationId: string) => bookmarked.get(conversationId)?.has(turn.index) ?? false;

/** Bookmarks the message or removes its bookmark; the new state, or null when it failed (already shown). */
async function toggleBookmark(turn: Turn, conversationId: string): Promise<boolean | null> {
  const next = !isBookmarked(turn, conversationId);
  try {
    await onShown(call('chat_bookmark', { id: conversationId, shown: asShown(turn), on: next }));
    const set = bookmarked.get(conversationId) ?? new Set<number>();
    if (next) set.add(turn.index);
    else set.delete(turn.index);
    bookmarked.set(conversationId, set);
    toast(next ? 'Bookmarked. Find it in the chat header or with Ctrl+K.' : 'Bookmark removed.');
    await reported(refreshConversations());
    return next;
  } catch {
    return null;
  }
}

/**
 * Prints the open conversation as it reads on screen (Markdown, code, math, diagrams), without the
 * app around it; the system print dialog can save it as a PDF.
 */
/** The conversation as one PNG (LobeHub's screenshot export). */
export async function exportImage(id: string) {
  try {
    const c = await reported(api.conversation(id));
    const messages = c.turns.map((t) => ({ role: t.role, text: textOf(t.parts) })).filter((m) => m.text.trim());
    const png = await reported(conversationPng(c.title, messages));
    const name = `${
      (c.title || 'conversation')
        .replace(/[\\/:*?"<>|]+/g, ' ')
        .trim()
        .slice(0, 60) || 'conversation'
    }.png`;
    if (await call<boolean>('chat_save_bytes', { name, data: bytesToBase64(png) })) toast('Image saved.');
  } catch {
    // Already shown.
  }
}

export async function printConversation(id: string, title: string) {
  if (viewCache.chat?.key !== `chat:${id}`) {
    navigate({ kind: 'chat', id });
    await new Promise((r) => setTimeout(r, 600));
  }
  // Let the menu that started this close first.
  await new Promise((r) => setTimeout(r, 120));
  const transcript = document.querySelector<HTMLElement>('.chat .transcript');
  if (!transcript) return void toast('Open the chat first.', 'error');
  const view = viewCache.chat;
  if (!view || !(await view.history.expandHistory())) return;
  // Long messages are shown whole on paper.
  const folded = [...transcript.querySelectorAll<HTMLElement>('.folded')];
  folded.forEach((el) => el.classList.remove('folded'));
  const head = h('div', {}, h('h1', { class: 'print-title' }, title || 'Chat'), h('p', { class: 'print-meta' }, `Cortex · ${dateTime(new Date())}`));
  transcript.before(head);
  try {
    window.print();
  } finally {
    // Printing returns once the dialog closes.
    setTimeout(() => {
      head.remove();
      folded.forEach((el) => el.classList.add('folded'));
      view.history.collapseHistory();
    }, 500);
  }
}

/** A new chat that keeps this one up to here, with or without the files attached on the way. */
function openBranchHere(anchor: HTMLElement, turn: Turn, conversationId: string) {
  const go = async (withoutFiles: boolean) => {
    close();
    try {
      const branch = await onShown(reported(api.forkConversation(conversationId, asShown(turn), withoutFiles)));
      await reported(refreshConversations());
      navigate({ kind: 'chat', id: branch });
      toast(withoutFiles ? 'Branched from that answer, without the attached files.' : 'Branched from that answer.');
    } catch {
      // Already shown.
    }
  };
  const close = popover(
    anchor,
    h(
      'div',
      { class: 'menu' },
      h('div', { class: 'menu-heading' }, 'New chat up to this answer'),
      h('button', { class: 'menu-item', on: { click: () => void go(false) } }, icon('branch', 15), h('span', {}, 'With attached files')),
      h('button', { class: 'menu-item', on: { click: () => void go(true) } }, icon('file', 15), h('span', {}, 'Without attached files'))
    ),
    'below',
    { focus: true }
  );
}

/** Scrolls to a turn by its index and flashes it. */
export function scrollToTurn(index: number) {
  viewCache.chat?.history.reveal(index);
  const target = document.querySelector<HTMLElement>(`.turn[data-index="${index}"]`);
  if (!target) return false;
  target.scrollIntoView({ behavior: (target.closest('.transcript')?.childElementCount ?? 0) > 30 ? 'instant' : scrollBehavior(), block: 'center' });
  target.classList.remove('flash');
  void target.offsetWidth;
  target.classList.add('flash');
  return true;
}

/** Navigation renders on the next frame. The view then waits for its own first page. */
export function openChatAt(id: string, index: number | string, _title = '') {
  navigate({ kind: 'chat', id });
  requestAnimationFrame(() => {
    const view = viewCache.chat;
    if (view?.key !== `chat:${id}`) return;
    if (typeof index === 'string') void view.history.find(index, true);
    else void view.history.jumpTo(index);
  });
}

/**
 * Makes the answer's project chat citations ([chat:<id>#<n>], drawn as pills by the Markdown
 * renderer) into buttons named after the chat, which open it at the cited message.
 */
export function linkChatCitations(el: HTMLElement, parts: Part[]) {
  const pills = [...el.querySelectorAll<HTMLElement>('.cite-chat[data-chat]')];
  if (!pills.length) return;
  const known = citedChats(parts);
  for (const pill of pills) {
    const target: CitationTarget | null = resolveChat(pill.dataset.chat ?? '', Number(pill.dataset.message), known, state.conversations);
    const name = target?.title || 'Chat';
    const button = h('button', { class: 'cite cite-doc cite-chat', title: target ? `Open this message in the chat ${name}` : 'This chat is no longer available.' }, icon('chat', 12), name.length > 40 ? `${name.slice(0, 40).trim()}…` : name);
    button.addEventListener('click', (e) => {
      e.preventDefault();
      e.stopPropagation();
      if (target) openChatAt(target.id, target.message, target.title);
      else toast('This chat is no longer available.');
    });
    pill.replaceWith(button);
  }
}

const TRANSLATE_TO = ['English', 'Português', 'Español', 'Français', 'Deutsch', 'Italiano', '日本語', '中文'];

/** Saves an edited message in place; no new reply is asked for. */
async function rewrite(conversationId: string, turn: Turn, text: string) {
  try {
    const edit = [...edits].find((e) => e.chat === conversationId && e.turn.index === turn.index);
    if (!edit || !(await editable(edit))) return;
    await onShown(call('chat_rewrite_message', { id: conversationId, shown: asShown(edit.turn), text }));
    await reported(closeEdit(edit));
    toast('Saved.');
  } catch {
    // Already shown.
  }
}

/** Turns the answer `from` is in into an editor of its final text, e.g. to correct it before it is built on (LibreChat, LobeHub). */
function editAnswer(from: HTMLElement, turn: Turn, conversationId: string) {
  const el = from.closest('.turn-assistant');
  const texts = turn.parts.filter((p): p is Extract<Part, { kind: 'text' }> => p.kind === 'text');
  if (!el || !texts.length) return;
  const area = h('textarea', { class: 'input textarea edit-area', rows: 8 });
  area.value = texts[texts.length - 1]!.text;
  const edit = { chat: conversationId, turn, el, area, was: area.value };
  edits.add(edit);
  area.addEventListener('keydown', (e) => {
    if (e.key === 'Escape') void closeEdit(edit);
    if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) void rewrite(conversationId, turn, area.value);
  });
  el.replaceChildren(
    h(
      'div',
      { class: 'edit-box' },
      area,
      h(
        'div',
        { class: 'dialog-actions' },
        h('small', { class: 'muted' }, 'The final text of this answer; tool steps stay as they were.'),
        h('span', { class: 'spacer' }),
        h('button', { class: 'btn btn-secondary', on: { click: () => void closeEdit(edit) } }, 'Cancel'),
        h('button', { class: 'btn btn-primary', on: { click: () => void rewrite(conversationId, turn, area.value) } }, 'Save')
      )
    )
  );
  // From a menu that outlived the drawing of its answer: into the present one.
  if (!el.isConnected) viewCache.chat?.renderTranscript();
  area.style.height = `${Math.min(520, Math.max(160, area.scrollHeight + 4))}px`;
  area.focus();
}

/**
 * Translates an answer below itself (LibreChat, LobeHub); the conversation keeps the original.
 * `conversationId` lets the backend keep a confidential chat's answer off cloud models (R5.10).
 */
function openTranslate(anchor: HTMLElement, turn: Turn, conversationId: string) {
  const show = async (language: string) => {
    const host = anchor.closest('.turn');
    if (!host || !state.model) return;
    host.querySelector('.translation')?.remove();
    const box = h('div', { class: 'translation' }, h('div', { class: 'translation-head' }, icon('globe', 14), `Translating into ${language}…`));
    host.querySelector('.turn-actions')?.before(box);
    try {
      const text = await call<string>('chat_translate', { model: state.model, text: textOf(turn.parts), language, conversationId });
      clear(
        box,
        h('div', { class: 'translation-head' }, icon('globe', 14), language, h('span', { class: 'spacer' }), h('button', { class: 'link-btn', on: { click: () => box.remove() } }, 'Hide')),
        h('div', { class: 'markdown' }, markdown(text, { sources: () => sourceSites(turn.parts) }))
      );
    } catch {
      box.remove();
    }
  };
  const close = popover(
    anchor,
    h(
      'div',
      { class: 'menu' },
      h('div', { class: 'menu-heading' }, 'Translate into'),
      TRANSLATE_TO.map((l) =>
        h(
          'button',
          {
            class: 'menu-item',
            on: {
              click: () => {
                close();
                void show(l);
              },
            },
          },
          l
        )
      ),
      h(
        'button',
        {
          class: 'menu-item',
          on: {
            click: async () => {
              close();
              const other = await promptText('Translate into', '', 'Any language', 'Translate');
              if (other) void show(other);
            },
          },
        },
        'Other…'
      )
    ),
    'below',
    { focus: true }
  );
}

/** Removes a sent message and the reply to it, to tidy a conversation. */
export function deleteExchangeButton(turn: Turn, conversationId: string): HTMLElement {
  return h(
    'button',
    {
      class: 'icon-btn small',
      title: 'Delete this message and its reply',
      on: {
        click: async () => {
          if (!(await confirmDialog('Delete this message?', 'The message and the reply to it are removed from the chat.'))) return;
          try {
            await onDeleted(call('chat_delete_exchange', { id: conversationId, shown: asShown(turn) }), conversationId);
            await reported(viewCache.chat?.refresh(false));
          } catch {
            // Already shown.
          }
        },
      },
    },
    icon('trash', 15)
  );
}

/** Edit a sent message: the conversation is answered again from that point. */
export function editButton(turn: Turn, conversationId: string, text: string): HTMLElement {
  const button = h('button', { class: 'icon-btn small edit-turn', title: 'Edit' }, icon('edit', 15));
  button.addEventListener('click', () => {
    const el = button.closest('.turn-user');
    if (!el) return;
    const area = h('textarea', { class: 'input textarea edit-area', rows: 3 });
    // Attached files stay attached; only the message itself is edited.
    const attachedPattern = /\n*(?:<attachment name="[^"]*">[\s\S]*?<\/attachment>|<(?:artifact|chat) id="[A-Za-z0-9_-]{1,80}"(?: title="[^"]*")?\s*\/>|<document library="[^"]*" id="[^"]*" title="[^"]*"\/>)/g;
    const attached = (text.match(attachedPattern) ?? []).join('');
    area.value = text.replace(attachedPattern, '').trim();
    const full = () => `${area.value.trim()}${attached}`;
    const edit = { chat: conversationId, turn, el, area, was: area.value };
    edits.add(edit);
    const save = async () => {
      const model = await readyModel(conversationId);
      if (!model || !(await editable(edit))) return;
      const view = viewCache.chat?.key === `chat:${conversationId}` ? viewCache.chat : undefined;
      const sent = full();
      edits.delete(edit);
      const putBack = view?.replaceFrom(turn.index, sent);
      state.awaiting.add(conversationId);
      // What a failed reply had done is in the saved chat, not under the new message.
      if (state.live.get(conversationId)?.ended) state.live.delete(conversationId);
      changed();
      try {
        await reported(api.send({ conversationId, text: sent, model, speed: state.speed, approval: approvalNow(conversationId), edited: asShown(turn) }));
      } catch (e) {
        // Already shown. The chat comes back as it was, with the editor and what was typed.
        state.awaiting.delete(conversationId);
        edits.add(edit);
        putBack?.();
        changed();
        // With the saved chat, the editor follows its message or gives back what was typed.
        if (e === CHAT_CHANGED) return void (await viewCache.chat?.refresh(false));
        area.focus();
      }
    };
    area.addEventListener('keydown', (e) => {
      if (e.key === 'Enter' && !e.shiftKey) {
        e.preventDefault();
        void save();
      }
      if (e.key === 'Escape') void closeEdit(edit);
    });
    el.replaceChildren(
      h(
        'div',
        { class: 'edit-box' },
        area,
        h(
          'div',
          { class: 'dialog-actions' },
          h('button', { class: 'btn btn-secondary', on: { click: () => void closeEdit(edit) } }, 'Cancel'),
          // Fix a typo or a detail for the record, keeping the answer that came back.
          h('button', { class: 'btn btn-secondary', title: 'Keep the answer below; the model reads the edited message from now on', on: { click: () => void rewrite(conversationId, turn, full()) } }, 'Save without reply'),
          h('button', { class: 'btn btn-primary', on: { click: () => void save() } }, 'Send')
        )
      )
    );
    area.focus();
  });
  return button;
}

/**
 * What ends a conversation that has no answer yet, when nothing is running: why the reply failed,
 * the answer the app closed in the middle of (what it had said, kept), or a message that was never
 * answered (stopped before any text, or the app closed first). Each offers to pick it up. While the
 * chat goes on, what had been said stays, as the engine keeps it, and only the card goes.
 */
export function renderUnanswered(conversation: Conversation, running: boolean): HTMLElement | null {
  const busy = running || state.live.has(conversation.id);
  const ended = conversation.unanswered;
  const failure = !busy && ended?.how === 'failed' ? failureCard(conversation.id, ended.message, ended.models) : null;
  if (conversation.interrupted) {
    return h(
      'div',
      { class: 'turn turn-assistant' },
      ...renderParts([{ kind: 'text', text: conversation.interrupted }], false, `${conversation.id}:interrupted`),
      busy ? null : (failure ?? resumeCard(conversation.id, 'Cortex closed before this answer finished', 'Continue keeps what it had written and goes on from there.', 'Continue', undefined, 'notice'))
    );
  }
  if (busy) return null;
  if (failure) return failure;
  const last = conversation.turns[conversation.turns.length - 1];
  if (last?.role !== 'user' && (!last || newestWork(last.parts))) return null;
  const why = ended?.how === 'stopped' ? 'You stopped it before the answer began.' : ended?.how === 'closed' ? 'Cortex closed before the answer began.' : 'It was stopped before the answer began, or Cortex closed first.';
  return resumeCard(conversation.id, 'No answer to this message', why, 'Answer now', undefined, 'notice');
}

export function renderAssistantTurn(conversation: Conversation, turn: Turn, isLast: boolean, running: boolean, branch: HTMLElement | null = null, last?: HTMLElement): HTMLElement {
  const durations = isLast ? stepDurations.get(conversation.id) : undefined;
  const el = h('div', { class: 'turn turn-assistant', 'data-index': String(turn.index), 'data-turn': `${turn.index} ${turn.time}` }, ...renderParts(turn.parts, false, `${conversation.id}:${turn.index}`, durations));
  keepRuns(el, savedReply(conversation, turn), turn.at);
  numberLibraryCitations(el, turn.parts);
  linkChatCitations(el, turn.parts);
  linkNotes(el, turn.parts, conversation.projectId);
  linkProjectCitations(el, conversation, turn);
  // Opening a link the answer gave says it pointed somewhere useful: a signal in the run trace.
  el.addEventListener(
    'click',
    (e) => {
      if ((e.target as HTMLElement | null)?.closest('a[href]')) void callQuiet('chat_signal', { id: conversation.id, index: turn.index, kind: 'opened_source' });
    },
    { capture: true }
  );
  // A reply that stopped after its tools ran, before answering, can pick up where it left off.
  // (An answer cut off after its tools says so itself, below the transcript: one notice, not two.)
  const stopped = isLast && !running && !conversation.interrupted && !state.live.has(conversation.id);
  if (stopped && conversation.limitStop?.at === turn.index) el.append(limitCard(conversation, conversation.limitStop.limit));
  // Nor when it failed: that card says why, and offers the same.
  else if (stopped && conversation.unanswered?.how !== 'failed' && newestWork(turn.parts)?.kind === 'tool')
    el.append(resumeCard(conversation.id, 'This reply stopped before it finished', 'Continue picks up from the work already done.', 'Continue', undefined, 'notice'));
  // A thought alone is no answer to copy or rate: the card under it offers one.
  const answered = (!isLast || !running) && newestWork(turn.parts);
  if (answered) {
    const notice = searchNotice(turn.parts);
    if (notice) el.append(notice);
    const sources = renderSources(sourcesOf(turn.parts), onlyWikipedia(turn.parts));
    if (sources) el.append(sources);
  }
  return withActions(last, el, turn, 'turn-actions', (row) => (answered ? answerControls(conversation, turn, isLast, branch, row) : null));
}

export interface Source {
  url: string;
  title: string;
  snippet: string;
  /** Linked in the answer or read; false for search results it did not use (Onyx's "found"). */
  cited: boolean;
  /** The reply got something from its site, and from this very page: what may be asked for the icon and the preview. */
  site: boolean;
  page: boolean;
}

/** What an answer drew on: the pages it links to that a tool gave it, then any it opened; search hits when it cites none. */
export function sourcesOf(parts: Part[]): Source[] {
  if (nothingRead(parts)) return [];
  const found = new Map<string, Source>();
  const sites = sourceSites(parts);
  // What the searches said about each page, for the Sources panel.
  const snippets = new Map<string, { title: string; snippet: string }>();
  for (const part of parts) {
    if (part.kind !== 'tool' || part.name !== 'web_search' || !part.output) continue;
    try {
      const value = JSON.parse(part.output) as { results?: { url?: string; title?: string; snippet?: string }[] };
      for (const r of value.results ?? []) if (r.url) snippets.set(r.url.replace(/\/$/, ''), { title: r.title ?? '', snippet: r.snippet ?? '' });
    } catch {
      // Not JSON: no snippets from this search.
    }
  }
  const add = (url: string, title: string, cited = true) => {
    if (!/^https?:/.test(url)) return;
    // A search engine's results page is how a source was found, not a source.
    if (/(^|\.)(duckduckgo\.com|bing\.com|search\.brave\.com)$/.test(hostOf(url)) || /google\.[a-z.]+\/search/.test(url)) return;
    const key = url.replace(/\/$/, '');
    const known = snippets.get(key);
    if (!found.has(key)) found.set(key, { url, title: known?.title || title || host(url), snippet: known?.snippet ?? '', cited, site: sites.has(hostOf(url)), page: sites.has(pageOf(url)) });
  };
  // A worker's report and a connector name pages too; those are listed, and not asked for anything.
  const given = (url: string) => sites.has(pageOf(url)) || parts.some((p) => p.kind === 'tool' && !p.isError && p.output?.includes(url));
  for (const part of parts) {
    if (part.kind === 'text') {
      for (const m of part.text.matchAll(/\[([^\]]{1,120})\]\((https?:[^)\s]+)\)/g)) if (given(m[2]!)) add(m[2]!, m[1]!);
    }
  }
  for (const part of parts) {
    if (part.kind === 'tool' && part.name.startsWith('browser__') && !part.isError && typeof part.arguments.url === 'string') {
      add(part.arguments.url, resultRows(part)?.rows[0]?.title ?? '');
    }
  }
  // Search results the answer did not use are listed apart; with nothing cited, the top ones
  // stand in as its sources. Not when a search failed: the answer then comes from elsewhere,
  // and whatever another search did find must not look like what it rests on.
  const nothingCited = !found.size && !failedSearches(parts);
  for (const part of parts) {
    if (part.kind === 'tool' && part.name === 'web_search') {
      for (const [i, row] of (resultRows(part)?.rows ?? []).slice(0, 10).entries()) if (row.href) add(row.href, row.title, nothingCited && i < 5);
    }
  }
  return [...found.values()];
}

function renderSources(all: Source[], wikipedia: boolean): HTMLElement | null {
  const sources = all.filter((s) => s.cited);
  if (!sources.length) return null;
  // The sites' icons, overlapping, as on Vibe's Sources chip.
  const distinct = [...new Map(sources.map((s) => [hostOf(s.url), s])).values()];
  const chip = h(
    'button',
    { class: 'sources-chip' },
    // Say where they are from when the web did not answer and every one is Wikipedia's.
    wikipedia && sources.every((s) => /(^|\.)wikipedia\.org$/.test(hostOf(s.url))) ? 'Sources from Wikipedia' : 'Sources',
    h(
      'span',
      { class: 'source-dots' },
      distinct.slice(0, 3).map((s) => siteIcon(s.url, s.site, 'source-dot'))
    )
  );
  chip.addEventListener('click', () => openSourcesPanel(all));
  return h('div', { class: 'sources-row' }, chip);
}

const fromVideo = (turn: Turn) => turn.parts.some((p) => p.kind === 'tool' && !p.isError && (p.name === 'video_evidence' || (p.name === 'use_skill' && p.arguments.name === 'video-analysis')));

async function saveVideoNote(turn: Turn) {
  const vault = await call<VaultTree | null>('chat_vault_tree', { query: '' });
  if (!vault) return toast('Open a vault in Library → Notes first.', 'error');
  const name = (await promptText('Save to vault', '', 'Note name'))?.trim();
  if (!name) return;
  const path = /\.md$/i.test(name) ? name : `${name}.md`;
  const id = vault.id;
  const base = await call<VaultNote>('chat_vault_read', { id, path, create: true });
  if (base.text) return toast('This note changed on disk.', 'error');
  const saved = await call<VaultNote | null>('chat_vault_patch', { id, path, base, start: 0, end: 0, text: textOf(turn.parts) });
  if (saved) toast('Saved.');
  else toast('This note changed on disk.', 'error');
}

function answerControls(conversation: Conversation, turn: Turn, isLast: boolean, branch: HTMLElement | null, row: HTMLElement) {
  const rate = (value: number) => async () => {
    const next = turn.rating === value ? 0 : value;
    turn.rating = next;
    await onShown(reported(api.updateConversation({ id: conversation.id, rating: [asShown(turn), next] })));
    changed();
    viewCache.chat?.refresh(false);
    // A thumbs down can say what went wrong; kept with the conversation for later review.
    if (next < 0) {
      const reason = await promptText('What was wrong with this reply? (optional)', '', 'Inaccurate, too long, missed the point…');
      if (reason) await onShown(call('chat_rate_reason', { id: conversation.id, shown: asShown(turn), reason }));
    }
  };
  const copy = h('button', { class: 'icon-btn small', title: 'Copy' }, icon('copy', 16));
  copy.onclick = (e) => {
    // Formatted for Office and mail apps, plain Markdown for editors (LibreChat's rich copy).
    const text = textOf(turn.parts);
    const html = h('div', {}, markdown(text)).innerHTML;
    const rich =
      typeof ClipboardItem !== 'undefined'
        ? navigator.clipboard.write([new ClipboardItem({ 'text/html': new Blob([html], { type: 'text/html' }), 'text/plain': new Blob([text], { type: 'text/plain' }) })])
        : Promise.reject(new Error('no rich clipboard'));
    void rich.catch(() => navigator.clipboard.writeText(text));
    // Copying an answer says it was useful; it goes into the run trace as a signal.
    void callQuiet('chat_signal', { id: conversation.id, index: turn.index, kind: 'copied' });
    showCopied(pressed(e), 16);
  };
  const model = turn.route?.model ?? turn.model ?? conversation.model;
  const cost = replyCost(conversation.usage, state.usageBeforeTurn.get(conversation.id));
  // A price nobody knows says nothing under every reply: simple mode leaves it to the details behind it.
  const priced = cost.price !== COST_UNKNOWN || showAdvanced.get();
  // Put in the row by ⋯: it stays, as it is what stops the reading.
  const speaker = row.querySelector<HTMLElement>('.read-aloud-promoted');
  return {
    branch,
    copy,
    again: isLast ? h('button', { class: 'icon-btn small', title: 'Regenerate', on: { click: () => void regenerate(conversation.id) } }, icon('retry', 16)) : null,
    good: h('button', { class: `icon-btn small${turn.rating > 0 ? ' active-good' : ''}`, title: 'Good reply', onclick: rate(1) }, icon('thumbUp', 16)),
    bad: h('button', { class: `icon-btn small${turn.rating < 0 ? ' active-bad' : ''}`, title: 'Bad reply', onclick: rate(-1) }, icon('thumbDown', 16)),
    more: moreActionsButton(conversation, turn, isLast),
    speaker: speaker && { fields: [speaker], make: () => speaker },
    // Why Automático chose this reply's model (R5.8): quiet in simple mode.
    route: routePill(conversation, turn, showAdvanced.get(), () => {
      changed();
      viewCache.chat?.refresh(false);
    }),
    spacer: h('span', { class: 'spacer' }),
    // By its model, as the label follows the name of the one it was made with.
    [['price', model].join()]: isLast
      ? h(
          'button',
          { class: 'link-btn reply-price', title: 'Usage and context', on: { click: () => void showContext(conversation.id) } },
          model ? modelLabel(model) : null,
          priced && cost.chatTotal ? h('span', {}, 'Chat total') : null,
          priced ? h('span', {}, cost.price) : null,
          icon('info', 14)
        )
      : null,
    time: h('span', { class: 'turn-time' }, sentLabel(turn.time)),
  };
}

/**
 * ⋯ under an answer: everything the row has no icon for, by name (`simple-mode.ts`). Those that
 * open a menu open it here; read aloud puts its button in the row, where it is stopped.
 */
function moreActionsButton(conversation: Conversation, turn: Turn, isLast: boolean): HTMLElement {
  const button = h('button', { class: 'icon-btn small', title: 'More actions', 'aria-haspopup': 'menu' }, icon('more', 16));
  button.onclick = (e) => {
    const more = pressed(e);
    const entry = (ic: string, label: string, run: () => void) =>
      h(
        'button',
        {
          class: 'menu-item',
          on: {
            click: () => {
              close();
              run();
            },
          },
        },
        icon(ic, 16),
        h('span', {}, label)
      );
    const folded = Boolean(more.closest('.answer-folded'));
    const rows: Record<(typeof ANSWER_MENU)[number], () => HTMLElement | null> = {
      fold: () => (foldable(turn) ? entry(folded ? 'chevron' : 'chevronUp', folded ? 'Unfold this answer' : 'Fold this answer', () => foldAnswer(more)) : null),
      bookmark: () => entry('bookmark', isBookmarked(turn, conversation.id) ? 'Remove bookmark' : 'Bookmark', () => void toggleBookmark(turn, conversation.id)),
      decision: () => (conversation.projectId ? entry('check', 'Mark as decision', () => void markDecision(conversation, turn)) : null),
      edit: () => entry('edit', 'Edit answer', () => editAnswer(more, turn, conversation.id)),
      branch: () => (isLast ? null : entry('branch', 'Branch from here…', () => openBranchHere(more, turn, conversation.id))),
      translate: () => entry('globe', 'Translate…', () => openTranslate(more, turn, conversation.id)),
      actions: () => entry('bolt', 'Ask about this answer…', () => openAnswerActions(more, turn, isLast)),
      'read-aloud': () =>
        entry('speaker', 'Read aloud', () => {
          const row = more.closest('.turn-actions');
          let speaker = row?.querySelector<HTMLElement>('.read-aloud-promoted') ?? null;
          if (!speaker) {
            speaker = readAloudButton(textOf(turn.parts), conversation.id);
            speaker.classList.add('read-aloud-promoted');
            more.after(speaker);
          }
          speaker.click();
        }),
      vault: () => (fromVideo(turn) ? entry('download', 'Save to vault', () => void saveVideoNote(turn)) : null),
    };
    const close = popover(
      more,
      h(
        'div',
        { class: 'menu' },
        ANSWER_MENU.map((id) => rows[id]())
      ),
      'below',
      { focus: true }
    );
  };
  return button;
}

/** ‹ 2 / 3 ›: earlier answers to the last prompt, kept when it was regenerated. */
export function versionSwitcher(conversationId: string, versions: { from: number; current: number; total: number; kind: string }): HTMLElement {
  const go = (index: number) => async () => {
    try {
      await reported(api.selectVersion(conversationId, versions.from, index));
      await reported(viewCache.chat?.refresh(false));
    } catch {
      // Already shown.
    }
  };
  const prev = iconButton({ icon: 'back', title: 'Previous answer', size: 'xs' });
  const next = iconButton({ icon: 'forward', title: 'Next answer', size: 'xs' });
  prev.onclick = go(versions.current - 1);
  next.onclick = go(versions.current + 1);
  prev.disabled = versions.current === 0;
  next.disabled = versions.current >= versions.total - 1;
  const compare = iconButton({ icon: 'columns', title: 'Compare two versions', size: 'xs' });
  compare.onclick = () => void compareVersions(conversationId, versions.from, versions.current);
  return h(
    'span',
    { class: 'versions', title: versions.kind === 'prompt' ? 'Versions of this message and what followed' : 'Answers to this message' },
    prev,
    h('span', { class: 'versions-label' }, `${versions.current + 1} / ${versions.total}`),
    next,
    compare
  );
}

/** Two versions of an answer side by side as one text, words removed and added marked (Open WebUI's Compare Text). */
async function compareVersions(conversationId: string, from: number, current: number) {
  let texts: string[];
  try {
    texts = await call<string[]>('chat_version_texts', { id: conversationId, from });
  } catch {
    return;
  }
  if (texts.length < 2) return;
  void modal((close) => {
    const pick = (value: number) =>
      h(
        'select',
        { class: 'input select-sm' },
        texts.map((_, i) => h('option', { value: String(i), selected: i === value }, `Version ${i + 1}`))
      );
    const left = pick(current > 0 ? current - 1 : 1);
    const right = pick(current);
    const out = h('div', { class: 'word-diff' });
    const render = () => {
      const a = texts[Number(left.value)] ?? '';
      const b = texts[Number(right.value)] ?? '';
      // Words, with line breaks kept as their own token; runs of one kind join into one mark.
      const NL = '\u2028';
      const tokens = (t: string) =>
        t
          .replace(/\n+/g, ` ${NL} `)
          .split(/[ \t]+/)
          .filter((x) => x !== '');
      const diff = lineDiff(tokens(a).join('\n'), tokens(b).join('\n'));
      let removed = 0;
      let added = 0;
      const runs: { kind: string; words: string[] }[] = [];
      for (const d of diff) {
        if (d.text !== NL) {
          if (d.kind === '-') removed++;
          if (d.kind === '+') added++;
        }
        const last = runs[runs.length - 1];
        if (last && last.kind === d.kind) last.words.push(d.text);
        else runs.push({ kind: d.kind, words: [d.text] });
      }
      const show = (words: string[]) =>
        words
          .join(' ')
          .split(NL)
          .flatMap((part, i) => (i ? [h('br'), part.trim()] : [part.trim()]));
      clear(
        out,
        runs.flatMap((r, i) => {
          const body = r.kind === ' ' ? show(r.words) : [h(r.kind === '-' ? 'del' : 'ins', {}, ...show(r.words))];
          return i ? [' ', ...body] : body;
        })
      );
      stats.textContent = `${removed} words removed, ${added} added`;
    };
    const stats = h('small', { class: 'muted' });
    left.addEventListener('change', render);
    right.addEventListener('change', render);
    render();
    return h('div', { class: 'dialog-small wide' }, modalHeader('Compare versions', close, { flush: true }), h('div', { class: 'freq-row' }, left, h('span', { class: 'muted' }, '\u2192'), right, h('span', { class: 'spacer' }), stats), out);
  });
}
