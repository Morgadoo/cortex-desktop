/** The message box: its state, its setup and sending what was typed. Its menus, attachments, dictation, suggestions and + menu are added from the other files here (see index.ts). */
import { attachmentBlock, plainName } from '../attachment-block';
import { type Source, carriedBy } from '../carried';
import { MODELS_LOADING, modelName, reloadModels } from '../../core/models';
import { actionCards } from './action-cards';
import { needsFolder } from '../workdir';
import { pickWorkdir } from '../pick-workdir';
import { api } from '../../core/api';
import { searchInstead } from '../uploads';
import { fillVariables } from '../variables';
import { attachVim } from '../../ui/vim';
import { actionFor } from '../../core/shortcuts';
import { h } from '../../ui/h';
import { KeptBar, pressed } from '../../ui/kept-row';
import { ImageCheck } from '../image-request';
import { actionToast, popover, toast } from '../../ui/overlay';
import { approvalNow, chatApproval, codeApproval, changed, composerDestination, currentModel, modeOf, setMode } from '../../core/state';
import { openSettings } from '../../settings/index';
import { speechButton } from '../../voice/warm';
import type { phrases } from '../../voice/phrases';
import type { dictatedText } from './dictated-text';
import type { Recording } from '../../voice/dictation';
import { workflowPrompt } from '../../pages/workflows';
import type { ApprovalMode, Part, Speed, Workflow } from '../../core/api';
import { externalModel, harnessButton } from '../task-agent';
import { trigger } from '../../ui/ui';
import { callQuiet, invoke, reported } from '../../core/call';
import { PROFILE_LABEL, profileOf } from '../../core/profiles';
import { draftAttachments, draftKey, drafts, isGiven, prepareFiles, recoverDraft, rememberTyped, saveDraft, saveDraftSoon, temporaryChats, wasTyped } from '../drafts';
import { countSkillUse, rememberPrompt } from '../history';
import { queued, setQueue } from '../queue';
import { steer } from '../steer';
import { attachmentRecipient, imageDirective, send, setCompareModels, wrote } from '../send';
import { icon } from '../../ui/icons';
import { state } from '../../core/state';
import { openModelPicker } from './pickers';
import { agentModel, composerModel } from './answering';
import { readableName } from '../../core/model-list';
import { escStopsReply } from '../esc-order';
import { sentence, translate } from '../../core/i18n';
import { setAiWorking } from '../../ui/glass-light';
/** The message box and what it offers: menus, attachments, dictation and suggestions. */
export { MODE_ORDER, MODES } from './modes';
import { sayMode } from './mode-said';
import { cyclesMode, MODES, modeOrder, modePillShown, THINKING, THINKING_ORDER } from './modes';
import { showAdvanced } from '../../core/prefs';
import { pillarOf } from '../../core/pillars';
import { plural } from '../../core/plural';
import { privateBadge, privateKnown, privateView, readProfiles, watchPrivate } from './private-badge';
import { privateAnswer } from './private-answer';
import { privateModelButton } from './private-model';
import { imageIssue, type ImageDraft } from './fit-image';
import { IMAGE_TYPES } from './image-header';

// ---------------------------------------------------------------------------------------------
// Composer

export interface Attachment extends ImageDraft {
  name: string;
  text: string;
  pending?: File;
  partial?: boolean;
  missing?: boolean;
  document?: { libraryId: string; documentId: string };
  /** A file from disk (not a chat, page or canvas), kept in the recent files once sent. */
  file?: boolean;
  /**
   * An artifact or a chat mentioned with `#` (R5.10, design D4): the message carries a reference,
   * never the text, which the backend fills in for each request as the classification allows.
   */
  ref?: { tag: RefTag; id: string; title: string };
  /** Where text that the app's own buttons attached comes from. */
  from?: Source;
}

/** What a sent message may refer to by id (read by `turn/engine/mentions.rs`). */
export enum RefTag {
  Artifact = 'artifact',
  Chat = 'chat',
}

/** The reference to `id` that a sent message carries: `<artifact id="…" title="…"/>`. */
export function reference(tag: RefTag, id: string, title: string): string {
  return `<${tag} id="${id}" title="${plainName(title)}"/>`;
}

export function userParts(text: string, images: { mediaType: string; data: string }[]): Part[] {
  return [...images.map((i) => ({ kind: 'image' as const, mediaType: i.mediaType, data: i.data })), { kind: 'text' as const, text }];
}

function blockedImages(files: ImageDraft[]) {
  const issue = imageIssue(files);
  if (!issue) return false;
  if (issue === 'count') toast('Attach up to six images per message.', 'error');
  else if (issue === 'preparing') toast('Preparing images…');
  else toast('Remove the unreadable image or try a smaller copy.', 'error');
  return true;
}

export class Composer {
  readonly el: HTMLElement;
  textarea: HTMLTextAreaElement;
  attachments: Attachment[] = [];
  /** The folders this chat may read (`folder-chips.ts`). */
  granted: string[] = [];
  /** Those it may also change, with the grant to take back. */
  changeable = new Map<string, string>();
  /** Text the user selected and asked about. */
  quote: string | null = null;
  /** Ask for the answer in a canvas. */
  useCanvas = false;
  /** Image mode (the image generation tool, explicitly): its shape, how many, and a template. */
  image: { shape: 'square' | 'landscape' | 'portrait'; count: number; template: string | null } | null = null;
  chips: HTMLElement;
  bar: HTMLElement;
  /** The bar's buttons, which stay while it is drawn again. */
  private readonly kept = new KeptBar(h('div', { class: 'composer-bar' }), ['bar-left', 'bar-right'], () => this.focus());
  conversationId: string | null = null;
  draftKey = 'home';
  private imageCheck = new ImageCheck();
  private preparing = false;
  placeholder = 'Type / for quick access';

  private readonly actions: ReturnType<typeof actionCards>;

  constructor() {
    this.textarea = h('textarea', { class: 'composer-input', rows: 1, placeholder: this.placeholder });
    watchPrivate(() => this.renderBar());
    // Vim keys (Settings → Shortcuts and keyboard), ahead of the box's own keys; menus keep theirs.
    attachVim(
      this.textarea,
      () => !!this.slashMenu || !!document.querySelector('.popover:not(.leaving)'),
      (mode) => {
        this.el.dataset.vim = mode;
      }
    );
    this.actions = actionCards(this.textarea);
    this.textarea.addEventListener('scroll', () => this.dictated?.draw());
    this.textarea.addEventListener('input', () => {
      if (this.dictated) {
        this.dictated.edited();
        this.autosize();
        return;
      }
      this.scheduleSuggestion();
      this.autosize();
      this.renderBar();
      this.updateSlashMenu();
      wrote(this.conversationId, this.textarea.value);
    });
    this.textarea.addEventListener('keydown', (e) => {
      if (e.defaultPrevented) return;
      if (this.dictated && !e.isComposing && (e.key === 'Escape' || (e.key === 'Enter' && !e.shiftKey))) {
        e.preventDefault();
        e.stopPropagation();
        if (e.key === 'Escape') this.cancelDictation();
        else void this.finishDictation(true);
        return;
      }
      if (this.slashMenu && (e.key === 'ArrowDown' || e.key === 'ArrowUp' || e.key === 'Enter' || e.key === 'Tab' || e.key === 'Escape')) {
        e.preventDefault();
        this.slashKey(e.key);
        return;
      }
      // Autocomplete: Tab takes the suggestion, Esc dismisses it.
      if (this.suggestion && e.key === 'Tab' && !e.shiftKey) {
        e.preventDefault();
        this.acceptSuggestion();
        return;
      }
      if (this.suggestion && e.key === 'Escape') {
        e.preventDefault();
        this.clearSuggestion();
        return;
      }
      // Shift+Tab cycles the modes, as in Claude, where the pill shows. GTK names it
      // ISO_Left_Tab, so match the code too.
      if (actionFor(e) === 'cycleMode' && this.showsModePill() && cyclesMode(e, this.textarea.value, codeApproval(this.conversationId))) {
        e.preventDefault();
        const order = this.modeChoices();
        const next = order[(order.indexOf(approvalNow(this.conversationId)) + 1) % order.length]!;
        this.chooseMode(next);
        this.renderBar();
        sayMode(this.bar, MODES[next].label);
        return;
      }
      // Prompt history, as in Vibe: Up and Down walk earlier prompts; Ctrl+R searches them.
      if ((e.key === 'ArrowUp' || e.key === 'ArrowDown') && !e.shiftKey && this.walkHistory(e.key === 'ArrowUp' ? 1 : -1)) {
        e.preventDefault();
        return;
      }
      if (actionFor(e) === 'promptHistory') {
        e.preventDefault();
        this.searchHistory();
        return;
      }
      if (e.key === 'e' && (e.ctrlKey || e.metaKey) && !e.shiftKey) {
        e.preventDefault();
        void this.extendPrompt();
        return;
      }
      // Ctrl+Z right after Improve prompt puts the prompt as it was typed back.
      if (e.key === 'z' && (e.ctrlKey || e.metaKey) && this.beforeExtend && this.textarea.value === this.beforeExtend.after) {
        e.preventDefault();
        this.setText(this.beforeExtend.before);
        this.beforeExtend = null;
        return;
      }
      if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) {
        e.preventDefault();
        void this.submit(e.altKey);
      }
    });
    this.textarea.addEventListener('paste', (e) => {
      // A long paste goes in as an attachment, keeping the message readable (LibreChat).
      const pasted = e.clipboardData?.getData('text/plain') ?? '';
      if (pasted.length > 2500) {
        e.preventDefault();
        const lines = pasted.split('\n').length;
        this.attachments.push({ name: plural(lines, { one: 'Pasted text ({0} line)', other: 'Pasted text ({0} lines)' }), text: pasted });
        this.renderChips();
        this.renderBar();
        toast('Long paste added as an attachment.');
        return;
      }
      // WebKitGTK exposes pasted images through `items` only; other engines through `files` too.
      const fromItems = Array.from(e.clipboardData?.items ?? [])
        .filter((i) => i.kind === 'file' && IMAGE_TYPES.includes(i.type))
        .map((i) => i.getAsFile())
        .filter((f): f is File => f !== null);
      const files = fromItems.length ? fromItems : Array.from(e.clipboardData?.files ?? []).filter((f) => IMAGE_TYPES.includes(f.type));
      const others = Array.from(e.clipboardData?.files ?? []).filter((f) => !IMAGE_TYPES.includes(f.type));
      if (!files.length && others.length) {
        e.preventDefault();
        void this.addFiles(others);
        return;
      }
      if (!files.length) return;
      e.preventDefault();
      void this.addFiles(files, undefined, undefined, true);
    });
    this.chips = h('div', { class: 'chips' });
    this.bar = this.kept.el;
    this.hint.addEventListener('mousedown', (e) => {
      e.preventDefault();
      this.acceptSuggestion();
    });
    // The glow while the AI works (glass only, static/styles/glass.css): a ring of light that
    // travels round the box and a soft bloom behind it. Drawn nowhere else, and never read aloud.
    const glow = h('div', { class: 'composer-glow', 'aria-hidden': 'true' }, h('div', { class: 'composer-glow-ring' }, h('div', { class: 'composer-glow-spin' })), h('div', { class: 'composer-glow-bloom' }));
    this.el = h('div', { class: 'composer' }, h('div', { class: 'composer-box' }, this.chips, this.actions.button, this.hint, this.liveEl, this.textarea, this.bar, glow));
    // Files dropped on the composer are attached like picked ones.
    let depth = 0;
    const hasFiles = (e: DragEvent) => Array.from(e.dataTransfer?.types ?? []).includes('Files');
    this.el.addEventListener('dragenter', (e) => {
      if (!hasFiles(e)) return;
      e.preventDefault();
      depth++;
      this.el.classList.add('drop-target');
    });
    this.el.addEventListener('dragover', (e) => {
      if (!hasFiles(e)) return;
      e.preventDefault();
      if (e.dataTransfer) e.dataTransfer.dropEffect = 'copy';
    });
    this.el.addEventListener('dragleave', () => {
      depth = Math.max(0, depth - 1);
      if (!depth) this.el.classList.remove('drop-target');
    });
    this.el.addEventListener('drop', (e) => {
      if (!hasFiles(e)) return;
      e.preventDefault();
      depth = 0;
      this.el.classList.remove('drop-target');
      void this.addFiles(Array.from(e.dataTransfer?.files ?? []));
    });
    this.textarea.value = drafts()[this.draftKey] ?? '';
    this.renderBar();
  }

  slashMenu: { close: () => void; items: string[]; index: number; list: HTMLElement } | null = null;
  /** Where Up/Down is in the prompt history: -1 is the draft being typed. */
  historyIndex = -1;
  draft = '';

  /** The prompt before Improve prompt rewrote it, for Ctrl+Z. */
  beforeExtend: { before: string; after: string } | null = null;
  extending = false;

  /** The suggested continuation of what is typed, shown above the composer (Open WebUI's autocomplete). */
  suggestion = '';
  suggestionTimer = 0;
  suggestionSeq = 0;
  readonly hint = h('button', { class: 'autocomplete-hint', type: 'button', hidden: true, title: 'Tab to add it, Esc to dismiss' });

  /** What the `#` menu offers besides chats, loaded each time it opens. */
  hashSources: { libraries: string[]; pages: { id: string; title: string }[]; canvases: { id: string; title: string; kind: string }[] } | null = null;

  folderFiles: { dir: string; files: string[] } | null = null;

  attach(conversationId: string | null, placeholder: string, agentId?: string | null) {
    // Privado's mark (`private-badge.ts`) as the backend has it now.
    void readProfiles();
    // Unsent text stays with its conversation (and the home composer), across restarts.
    const home = state.view.kind === 'home' ? state.view : null;
    const key = draftKey(conversationId, agentId, home?.projectId, home?.code);
    const moved = key !== this.draftKey;
    if (moved) {
      this.imageCheck = new ImageCheck();
      this.actions.dismiss();
      this.recorder?.cancel();
      this.recorder = null;
      this.endLive();
      saveDraft(this.draftKey, this.textarea.value);
      this.textarea.value = drafts()[key] ?? '';
      // Attachments stay with their conversation too (in memory: images can be large).
      draftAttachments.set(this.draftKey, this.attachments);
      this.attachments = draftAttachments.get(key) ?? [];
      draftAttachments.delete(key);
      if (agentId || this.draftKey.startsWith('agent:')) {
        this.quote = this.folder = this.library = this.workflow = this.image = null;
        this.useCanvas = false;
        this.historyIndex = -1;
        this.draft = '';
        this.clearSuggestion();
        setCompareModels([]);
      }
      this.draftKey = key;
    }
    if (!conversationId && !codeApproval(null) && externalModel(state.model)) state.model = state.defaultModel;
    this.conversationId = conversationId;
    void this.loadGrants();
    // Each chat answers with its own model, not the one picked last in another task; a new chat
    // (or a task that never ran) starts with the default.
    if (moved) {
      state.model = composerModel(conversationId, state.conversations, state.models, state.defaultModel, state.model);
      state.approval = modeOf(conversationId);
    }
    this.placeholder = placeholder;
    this.textarea.placeholder = placeholder;
    this.renderChips();
    this.renderBar();
    // Measured while detached the box collapses; size it once it is on screen again.
    requestAnimationFrame(() => this.autosize());
  }

  focus() {
    this.textarea.focus();
  }

  setText(text: string) {
    this.actions.dismiss();
    this.textarea.value = text;
    this.autosize();
    this.renderBar();
  }

  /** Puts `text` back in the box of chat `id`, before what is typed there, and keeps it as its draft. */
  putBack(id: string, text: string) {
    const here = this.draftKey === id;
    const all = [text, here ? this.textarea.value : drafts()[id]].filter(Boolean).join('\n');
    if (here) this.setText(all);
    saveDraft(id, all, !wasTyped(text));
  }

  expanded = false;

  /** Runs after each change of the text, typed or dictated. */
  autosize() {
    saveDraftSoon(this);
    this.textarea.style.height = 'auto';
    this.textarea.style.height = this.expanded ? '60vh' : `${Math.min(this.textarea.scrollHeight, 260)}px`;
    this.dictated?.draw();
  }

  running(): boolean {
    return this.conversationId !== null && state.live.has(this.conversationId) && !state.live.get(this.conversationId)?.error;
  }

  async submit(queue = false) {
    this.actions.dismiss();
    if (this.recorder) return void this.finishDictation(true);
    if (this.transcribing || this.startingDictation || this.preparing) return;
    const visit = this.imageCheck;
    const image = this.image;
    const draft = this.textarea.value;
    const model = state.model;
    const visitView = state.view;
    const chips = image ? this.attachments.slice() : null;
    if (image && this.running()) return;
    const destination = composerDestination(this.conversationId);
    const key = this.draftKey;
    const original = this.attachments;
    if (blockedImages(original)) return;
    const staged = original.slice();
    const recipient = staged.length ? attachmentRecipient(destination) : null;
    const view = state.view;
    if (destination !== this.conversationId) return;
    if (view.kind === 'home' && key !== draftKey(null, view.agentId, view.projectId, view.code)) return;
    const current = () => {
      const agentId = state.view.kind === 'home' ? state.view.agentId : null;
      if (
        chips &&
        (state.view !== visitView ||
          chips.length !== original.length ||
          chips.some((item, i) => original[i] !== item) ||
          visit !== this.imageCheck ||
          image !== this.image ||
          draft !== this.textarea.value ||
          model !== state.model ||
          this.running())
      )
        return false;
      if (original !== this.attachments || destination !== composerDestination(this.conversationId)) return false;
      if (view !== state.view || (recipient !== null && recipient !== attachmentRecipient(destination))) return false;
      if (original.length !== staged.length || staged.some((item, i) => original[i] !== item)) return false;
      if (!agentId && !key.startsWith('agent:')) return true;
      return !!agentId && key === draftKey(destination, agentId) && !destination && state.agents.some((a) => a.id === agentId);
    };
    if (destination === this.conversationId && this.running()) {
      if (original.some((a) => a.image || a.pending?.type.startsWith('image/'))) {
        toast('Wait for the reply to finish before sending images.');
        return;
      }
      // What the user types while a task runs joins it at its next step. Queued messages wait
      // instead, and go one by one once the task ends. Both are kept until then (`queue.ts`).
      const text = this.textarea.value.trim();
      if (!text || !this.conversationId) return;
      if (!isGiven(key)) rememberTyped(text);
      if (queue) {
        setQueue(this.conversationId, [...(queued.get(this.conversationId) ?? []), text]);
        this.textarea.value = '';
        this.autosize();
        this.renderChips();
        this.renderBar();
        return;
      }
      const id = this.conversationId;
      const joined = steer(id, text, wasTyped(text));
      this.textarea.value = '';
      this.autosize();
      this.renderBar();
      if (!(await joined)) {
        this.putBack(id, text);
        toast('The task finished before your message arrived; send it as a new message.');
      }
      return;
    }
    let text = this.textarea.value.trim();
    if (!text && this.attachments.length === 0 && !this.quote && !this.workflow) return;
    if (needsFolder(destination, state.view.kind === 'home' && state.view.code, state.workdir)) {
      this.preparing = true;
      try {
        await reported(pickWorkdir()).catch(() => undefined);
      } finally {
        this.preparing = false;
      }
      return;
    }
    if (
      image &&
      !(await visit.allow(
        true,
        () => invoke<{ imageModel: string | null }>('chat_media_models'),
        current,
        () => {
          actionToast('Choose an image model or connect a local image server.', 'Image model', () => void openSettings('model', 'images-and-voice'), 10000);
        }
      ))
    )
      return;
    if (this.quote) {
      const quoted = this.quote
        .split('\n')
        .map((l) => `> ${l}`)
        .join('\n');
      text = `${quoted}\n\n${text || (translate('Tell me more about this.') ?? 'Tell me more about this.')}`;
    }
    if (this.useCanvas) text = `Use a canvas for this.\n\n${text}`;
    if (this.image) text = imageDirective(this.image, text);
    if (this.folder) text = `Work with the files in the folder \`${this.folder}\`.\n\n${text}`;
    if (this.library) text = `Search the "${this.library}" library (search_library) for this, and cite what you use.\n\n${text}`;
    if (this.workflow) text = workflowPrompt(this.workflow, text);
    // `/skill-name rest` asks for that skill explicitly.
    const typed = this.textarea.value.trim();
    const slash = text.match(/^[/@]([a-z0-9-]+)\s*([\s\S]*)$/);
    if (slash && state.skills.some((s) => s.name === slash[1])) {
      countSkillUse(slash[1]!);
      text = `Use the "${slash[1]}" skill.${slash[2] ? `\n\n${slash[2]}` : ''}`;
    }
    // `{{current_date}}` fills in; other `{{blanks}}` ask for a value first.
    const filled = await fillVariables(text);
    if (filled === null || !current() || this.preparing) return;
    if (staged.some((a) => a.pending || a.document) && !state.model) {
      toast(state.modelsLoaded || state.models.length ? 'Add a provider and choose a model first.' : MODELS_LOADING, 'error');
      return;
    }
    text = filled;
    let files = original;
    if (original.some((a) => a.pending)) {
      this.preparing = true;
      try {
        const ready = await prepareFiles(
          original,
          async (file) => {
            const parts: Attachment[] = [];
            await reported(this.addFiles([file], parts, current));
            return parts;
          },
          current
        );
        if (!ready || this.textarea.value.trim() !== typed) return;
        files = ready;
      } catch {
        return; // Already reported; leave the draft editable.
      } finally {
        this.preparing = false;
      }
    }
    if (blockedImages(files)) return;
    // Large files go to the Uploads library to be searched (Settings → Privacy & permissions → Uploaded files).
    const searched: string[] = [];
    let blocks = '';
    for (const file of files.filter((a) => !a.image)) {
      if (!current()) return;
      if (file.document) {
        text += `\n\n<document library="${file.document.libraryId}" id="${file.document.documentId}" title="${plainName(file.name)}"/>`;
        continue;
      }
      if (file.ref) {
        text += `\n\n${reference(file.ref.tag, file.ref.id, file.ref.title)}`;
        continue;
      }
      if (searchInstead(file.text.length)) {
        try {
          const id = await invoke<string>('chat_upload_to_library', { name: file.name, text: file.text });
          searched.push(`"${plainName(file.name)}" [${id}]`);
          continue;
        } catch (e) {
          toast(`${file.name} goes in full: ${String(e)}`, 'error');
        }
      }
      blocks += `\n\n${attachmentBlock(file.name, file.text)}`;
    }
    // After every reference: the engine reads none behind a file (`turn/engine/mentions.rs`).
    text += blocks;
    const missing = files.some((f) => (f.partial || f.missing) && searchInstead(f.text.length)) ? ' Parts are missing, as its text says.' : '';
    // i18n-ok: a note to the model in the sent message, in English whatever the interface language.
    if (searched.length) text += `\n\n(Attached and kept in the "Uploads" library: ${searched.join(', ')}. Search it with search_library for what the request needs, or read a file whole with read_document.${missing})`;
    if (!current() || this.textarea.value.trim() !== typed) return;
    const images = files.flatMap((a) => (a.image ? [a.image] : []));
    // Sent text is no longer a draft (sending from home moves to the new chat right away).
    this.clearSuggestion();
    window.clearTimeout(this.suggestionTimer);
    const unsent = this.textarea.value;
    const unsentFiles = this.attachments;
    const own = !!typed && !this.workflow && !isGiven(key);
    this.textarea.value = '';
    this.attachments = [];
    saveDraft(key, '');
    this.renderChips();
    this.renderBar();
    let provisional: string | undefined;
    const ok = await send(text.trim(), destination, images, undefined, (id) => (provisional = id), carriedBy(files), own);
    if (!ok) {
      recoverDraft(key, unsent, unsentFiles, this, provisional, !own);
      if (this.draftKey !== key) return;
      this.autosize();
      this.renderChips();
      this.renderBar();
    }
    if (ok) {
      // Nothing of a temporary chat goes to the prompt history or the recent files.
      const temporary = temporaryChats.has(destination ?? provisional ?? '');
      // Nor what several models are asked at once: those chats are temporary, and have no id here.
      if (typed && typeof ok === 'string' && !temporaryChats.has(ok)) void rememberPrompt(typed, ok);
      const recent = files.filter((a) => a.file && !temporary).map((a) => ({ name: a.name, text: a.text, image: a.image, usedAt: new Date().toISOString() }));
      if (recent.length) void callQuiet('chat_remember_files', { files: recent });
      if (this.attachments.length || this.textarea.value) return;
      if (this.draftKey !== key && (this.draftKey !== provisional || destination || key.startsWith('agent:') || this.draftKey.startsWith('agent:'))) return;
      this.historyIndex = -1;
      this.draft = '';
      this.textarea.value = '';
      this.attachments = [];
      this.quote = null;
      this.useCanvas = false;
      this.setImage(null);
      this.folder = null;
      this.library = null;
      this.workflow = null;
      this.autosize();
      this.renderChips();
      this.renderBar();
    }
  }

  /** Whether the queue's controls were drawn for a running reply. */
  chipsDrawnRunning = false;

  private modeChoices(): ApprovalMode[] {
    return codeApproval(this.conversationId) ? modeOrder(showAdvanced.get(), approvalNow(this.conversationId)) : ['ask', 'auto'];
  }

  private chooseMode(value: ApprovalMode) {
    if (codeApproval(this.conversationId)) setMode(value, this.conversationId);
    else if (value === 'ask' || value === 'auto') chatApproval.set(value);
  }

  showsModePill(): boolean {
    const view = this.conversationId ? { kind: 'chat' as const, id: this.conversationId } : state.view;
    return modePillShown(pillarOf(view, state.conversations));
  }

  renderBar() {
    this.refreshRecipients();
    const running = this.running();
    setAiWorking(running);
    if (this.conversationId && queued.has(this.conversationId) && running !== this.chipsDrawnRunning) this.renderChips();
    this.textarea.placeholder = running ? 'Enter adds this to the task, Alt+Enter sends it when the task ends' : this.image ? 'Describe the image you want…' : this.placeholder;
    const plus = h('button', { class: 'icon-btn', title: 'Add', onclick: (e: Event) => this.openPlusMenu(pressed(e)) }, icon('plus', 18));

    this.bar.querySelector('.mic-level')?.remove();
    if (this.recorder && this.waveform) {
      const stop = h('button', { class: 'send-btn dictate-stop', title: 'Stop and keep text (Esc to cancel)', onclick: () => void this.finishDictation(false) }, icon('stop', 16));
      const send = h('button', { class: 'send-btn dictate-send', title: 'Stop and send (Enter)', onclick: () => void this.finishDictation(true) }, icon('send', 18));
      this.kept.update({ plus }, { keep: stop, finish: send });
      return this.bar.firstElementChild!.after(this.waveform);
    }
    if (this.transcribing) return this.kept.update({ plus }, { transcribing: h('button', { class: 'send-btn speech-finishing', disabled: true, 'aria-busy': 'true' }, 'Transcribing…') });

    const mode = approvalNow(this.conversationId);
    const approval = h('button', { class: `mode-pill mode-${mode}`, title: codeApproval(this.conversationId) ? 'Mode (Shift+Tab to switch)' : 'Mode (Shift+Tab to switch while writing)' }, MODES[mode].label);
    approval.onclick = (e) => {
      const pill = pressed(e);
      const order = this.modeChoices();
      const choose = (value: ApprovalMode) => {
        this.chooseMode(value);
        close();
        document.removeEventListener('keydown', onKey, true);
        this.renderBar();
        this.focus();
      };
      const onKey = (e: KeyboardEvent) => {
        // However the menu closed, its number keys are text again.
        if (pill.getAttribute('aria-expanded') !== 'true') return document.removeEventListener('keydown', onKey, true);
        const n = Number(e.key);
        if (n >= 1 && n <= order.length) {
          e.preventDefault();
          e.stopPropagation();
          choose(order[n - 1]!);
        }
      };
      document.addEventListener('keydown', onKey, true);
      const close = popover(
        pill,
        h(
          'div',
          { class: 'menu mode-menu' },
          h('div', { class: 'menu-heading' }, 'Mode'),
          order.map((value, i) =>
            h(
              'button',
              { class: `menu-item rich mode-item${mode === value ? ' selected' : ''}`, on: { click: () => choose(value) } },
              h('span', { class: 'mode-text' }, h('strong', {}, MODES[value].label), h('small', {}, MODES[value].desc)),
              mode === value ? h('span', { class: 'mode-check' }, icon('check', 16)) : h('span', { class: 'mode-check' }),
              h('span', { class: 'mode-key' }, String(i + 1))
            )
          )
        ),
        'above'
      );
    };

    const model = currentModel();
    // The thinking level is offered only where it does something: not for a model that does not
    // reason (the catalogue's `reasoning`). With no model chosen yet it stays, as before.
    // A profile carries its own level (the backend applies it), so the control is for pinned models.
    // Its names are never a profile's (THINKING in modes.ts): "Fast" is the profile.
    const profile = profileOf(state.model);
    const loading = !state.modelsLoaded && !state.models.length;
    const canThink = !loading && !profile && (!model || model.reasoning);
    const speed = trigger({ label: THINKING[state.speed]?.label ?? THINKING.fast.label, title: 'Thinking level', popup: 'menu' });
    speed.onclick = (e) => {
      const option = (value: Speed) =>
        h(
          'button',
          {
            class: `menu-item rich${state.speed === value ? ' selected' : ''}`,
            on: {
              click: () => {
                state.speed = value;
                close();
                this.renderBar();
              },
            },
          },
          icon(THINKING[value].icon, 18),
          h('span', {}, h('strong', {}, THINKING[value].label), h('small', {}, THINKING[value].desc))
        );
      const close = popover(pressed(e), h('div', { class: 'menu' }, THINKING_ORDER.map(option)), 'above');
    };

    // An agent with a model of its own answers with it: the button names that model (U2-03).
    const fixed = agentModel({ conversationId: this.conversationId, agentId: state.view.kind === 'home' ? state.view.agentId : null }, state.conversations, state.agents);
    // With Privado on, the button names the model here that answers, or says there is none (C9).
    const view = privateView();
    const privateBtn = !fixed && privateKnown() && view ? privateModelButton(privateAnswer(view, state.model), (anchor) => openModelPicker(anchor, () => this.renderBar())) : null;
    // As Cortex starts, the chat's saved model is all that is known: its name, or nothing.
    const saved = loading ? state.conversations.find((c) => c.id === this.conversationId)?.model : undefined;
    const label = loading ? saved && modelName(saved) : profile ? PROFILE_LABEL[profile] : model ? readableName(model) : state.models.length ? 'Choose model' : 'Add a provider';
    const modelBtn =
      privateBtn ??
      (fixed
        ? trigger({ label: modelName(fixed.model), title: `${fixed.agent.name} always answers with this model; change it in the agent’s settings.`, class: 'model-btn' })
        : label
          ? trigger({ label, title: model && !profile && showAdvanced.get() ? `Model: ${model.id}` : 'Model', popup: state.models.length ? 'menu' : undefined, class: 'model-btn' })
          : null);
    if (modelBtn && !privateBtn)
      modelBtn.onclick = (e) =>
        fixed
          ? toast(`${fixed.agent.name} always answers with its own model. Change it in the agent’s settings.`)
          : loading
            ? void reported(reloadModels())
            : void (state.models.length
                ? reported(
                    openModelPicker(pressed(e), () => {
                      // A task's header names its model too: draw it again.
                      if (this.conversationId) changed();
                      this.renderBar();
                    })
                  )
                : openSettings('model', 'providers-and-api-keys'));

    const hasText = this.textarea.value.trim().length > 0 || this.attachments.length > 0 || Boolean(this.workflow);
    const action =
      running && hasText
        ? h('button', { class: 'send-btn', title: 'Send guidance to the running task', onclick: () => void this.submit() }, icon('send', 18))
        : running
          ? h(
              'button',
              { class: 'send-btn stop', title: escStopsReply.get() ? 'Stop (Esc)' : 'Stop', 'aria-keyshortcuts': escStopsReply.get() ? 'Escape' : null, onclick: () => this.conversationId && void api.cancel(this.conversationId) },
              icon('stop', 16)
            )
          : hasText
            ? h('button', { class: 'send-btn', title: 'Send', disabled: !hasText, onclick: () => void this.submit() }, icon('send', 18))
            : h('button', { class: 'send-btn mic', title: 'Dictate', onclick: () => void this.toggleDictation() }, icon('mic', 18));
    // Send becoming Stop (and back) turns its icon in, once: a redraw that keeps the kind does not.
    if (action.classList.contains('mic')) speechButton(action);
    const kind = action.classList.contains('stop') ? 'stop' : action.classList.contains('mic') ? 'mic' : 'send';
    if (this.actionKind && this.actionKind !== kind) action.classList.add('morph');
    this.actionKind = kind;

    const dictation = hasText && !running ? h('button', { class: 'icon-btn', title: 'Dictate', onclick: () => void this.toggleDictation() }, icon('mic', 17)) : null;
    if (dictation) speechButton(dictation);
    // Hands-free: talk, it answers aloud, and listens again.
    const voice = !running && !hasText ? h('button', { class: 'icon-btn', title: 'Voice chat: talk hands-free', onclick: () => this.startVoice() }, icon('wave', 17)) : null;
    // A taller editor for long prompts (Open WebUI's expand).
    const expand = h('button', { class: `icon-btn${this.expanded ? ' active' : ''}`, title: this.expanded ? 'Shrink the editor' : 'Expand the editor' }, icon('expand', 16));
    expand.onclick = () => {
      this.expanded = !this.expanded;
      this.el.classList.toggle('expanded', this.expanded);
      this.autosize();
      this.renderBar();
      this.focus();
    };
    this.kept.update(
      { plus, approval: this.showsModePill() ? approval : null },
      {
        speed: canThink ? speed : null,
        private: privateBadge(() => void openSettings('privacy')),
        harness: codeApproval(this.conversationId) ? harnessButton(this.conversationId, running, () => this.renderBar()) : null,
        model: modelBtn,
        expand,
        dictation,
        voice,
        // Esc stops the reply too (`stop-on-esc.ts`): said once, beside the button.
        hint: running && !hasText && escStopsReply.get() ? h('span', { class: 'stop-hint', 'aria-hidden': 'true' }, ...sentence('{0} to stop', h('kbd', {}, 'Esc'))) : null,
        // Another button for each kind and chat: a press that began on Send neither stops a reply nor sends in the next chat.
        [`${kind} ${this.draftKey}`]: action,
      }
    );
  }

  recorder: Recording | null = null;
  phrases: ReturnType<typeof phrases> | null = null;
  transcribing = false;
  /** What the send button was last drawn as, to turn its icon in only when that changes. */
  private actionKind: 'send' | 'stop' | 'mic' | null = null;
  startingDictation = false;
  localDictation = false;
  liveEl: HTMLElement = h('div', { class: 'dictation-status', 'aria-live': 'polite' });
  waveform: HTMLElement | null = null;
  dictated: ReturnType<typeof dictatedText> | null = null;
  stopLive: (() => void) | null = null;

  folder: string | null = null;
  library: string | null = null;
  workflow: Workflow | null = null;
}
