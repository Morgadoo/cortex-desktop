/** Sending a message: one model, a comparison, or a regeneration, with the options the composer set. */
import { composerModel } from './composer/answering';
import { translate } from '../core/i18n';
import { MODELS_LOADING, modelName, reloadModels } from '../core/models';
import { api, newId, type Speed } from '../core/api';
import { clear, h } from '../ui/h';
import { modal, toast } from '../ui/overlay';
import { approvalNow, changed, navigate, state, subscribe, temporaryByDefault } from '../core/state';
import { choice, showAdvanced } from '../core/prefs';
import { openSettings } from '../settings/index';
import { modalHeader } from '../ui/ui';
import type { Carried } from './carried';
import { submissions } from './submissions';
import { sent, writing } from './read-ahead';
import { setTemporaryNext, temporaryChats, temporaryNext } from './drafts';
import { followUps } from './queue';
import { readyModel } from './ready-model';
import { viewCache } from './views';
import { call, reported, attempted, invoke } from '../core/call';
import { CODE_FAILURES } from './code-failures';
import { toolOffered } from '../core/features';
import type { CodeTask, Repo } from '../core/generated/ipc';
import { externalModel } from './task-agent';
import { answeringModel, keepChatModel } from './composer/answering';
import { privateSendModel } from './composer/private-answer';
import { privateKnown, privateView } from './composer/private-badge';
import { resolveExecution } from './project-execution';
import { addPending, dropPending, withPending } from './pending-chats';

/** The model chosen in the composer, or with Privado on the model here that the composer names (C9). */
function chosenModel(): string | null {
  return state.model && privateSendModel(privateView(), privateKnown() === true, state.model);
}

/** Use the same selection for the attachment receipt and the actual send. */
function sendModel(conversationId: string | null, selected: string | null) {
  const home = !conversationId && state.view.kind === 'home' ? state.view : null;
  const agentId = home?.agentId;
  const agent = agentId && state.agents.find((a) => a.id === agentId);
  if (agent && home?.projectId) {
    const profiles = privateView();
    return profiles && resolveExecution('', agent.model, state.defaultModel, profiles, state.models, '');
  }
  return answeringModel({ conversationId, agentId }, selected, state.conversations, state.agents) ?? state.model;
}

/** Whether the next message goes to several models at once. */
const comparing = (conversationId: string | null) => !conversationId && compareModels.length > 1 && !(state.view.kind === 'home' && state.view.code);

/** The message being written, for the engine to read ahead: a task's chat does not exist before it is sent. */
export function wrote(conversationId: string | null, text: string): void {
  const turn = nextTurn(conversationId);
  writing(text, comparing(conversationId) || (turn.workdir && worktreeNext(turn.workdir)) ? null : { conversationId, ...turn });
}

/** What a message sent from here now goes with: who answers it, where it belongs and the options the composer set. */
export function nextTurn(conversationId: string | null) {
  const home = !conversationId && state.view.kind === 'home' ? state.view : null;
  const agentId = home?.agentId ?? null;
  const agent = agentId ? state.agents.find((a) => a.id === agentId) : undefined;
  const speed: Speed = agent?.think ? 'think' : state.speed;
  return {
    // The agent's own model, in a new chat with it and in its chats (U2-03).
    model: sendModel(conversationId, chosenModel()),
    speed,
    approval: approvalNow(conversationId),
    projectId: home?.projectId ?? null,
    workdir: home?.code ? state.workdir : null,
    agentId,
    temporary: !conversationId && temporaryNext,
    connectors: connectorChoice(),
    toolsOff: [...toolsOff],
    folders: conversationId ? [] : [...newChatFolders()],
  };
}

export function attachmentRecipient(conversationId: string | null): string {
  if (!conversationId && compareModels.length > 1) return compareModels.join(' · ');
  const ref = sendModel(conversationId, chosenModel());
  const view = privateView();
  if (view && ref?.startsWith('profile/')) {
    const options = privateKnown() ? view.local : view.cloud;
    return options.find((c) => `profile/${c.profile}` === ref)?.reference ?? ref;
  }
  return ref ?? '';
}

export async function regenerate(conversationId: string) {
  if (!(await readyModel(conversationId))) return;
  const model = answeringModel({ conversationId }, chosenModel(), state.conversations, state.agents);
  if (!model) return void toast('Choose a model first.', 'error');
  try {
    await reported(api.send({ conversationId, text: '', model, speed: state.speed, approval: approvalNow(conversationId) }));
  } catch {
    // Already shown.
  }
}

/** Folders added from the composer before a new chat's first message: that chat's only. */
const pendingFolders = new Map<string, string[]>();
export function newChatFolders(): string[] {
  const key = state.view.kind === 'home' ? (state.view.agentId ?? '') : '';
  const folders = pendingFolders.get(key) ?? [];
  pendingFolders.set(key, folders);
  return folders;
}

export async function send(text: string, conversationId: string | null, images: { mediaType: string; data: string }[] = [], onSending?: (id: string) => void, onProvisional?: (id: string) => void, carried: Carried[] = [], own = false) {
  const origin = state.view;
  const approval = approvalNow(conversationId);
  if (!state.model && !state.modelsLoaded && !state.models.length) {
    // Enter can come before the list of models does: the message, already off the box, waits.
    await reloadModels().catch(() => undefined);
    if (state.view !== origin) return false;
    if (conversationId) state.model = composerModel(conversationId, state.conversations, state.models, state.defaultModel, state.model);
    if (!state.modelsLoaded) {
      toast(MODELS_LOADING, 'error');
      return false;
    }
  }
  const model = state.model;
  if (!model) {
    toast('Add a provider and choose a model first.', 'error');
    void openSettings('model', 'providers-and-api-keys');
    return false;
  }
  const code = !conversationId && state.view.kind === 'home' && state.view.code;
  if (code && !state.workdir) return false;
  if (comparing(conversationId)) return sendComparison(text, images, carried, own, onSending);
  const selected = chosenModel();
  const turn = { ...nextTurn(conversationId), approval };
  const { projectId, agentId, workdir, temporary, model: answer } = turn;
  const folders = conversationId ? [] : newChatFolders();
  if (!answer) {
    toast('This agent or model cannot limit access to this project.', 'error');
    return false;
  }
  // A new Code session can be a task: its own worktree and branch, made with its chat in one
  // backend call; the message then goes to that chat.
  let id = conversationId ?? newId();
  const createTask = workdir && worktreeNext(workdir);
  if (createTask) {
    try {
      const repo = await call<Repo>('chat_repo_add', { path: workdir });
      const task = await attempted(invoke<CodeTask>('chat_task_create', { repoId: repo.id, agent: externalModel(selected), title: text.split('\n')[0]!.slice(0, 60) }), CODE_FAILURES.createTask);
      id = task.conversations[0]!;
      toast(`Working in a separate folder on branch ${task.branch}.`);
    } catch {
      return false;
    }
  }
  if (state.view !== origin || submissions.has(id) || state.awaiting.has(id)) return false;
  // Before anything can be written in it.
  if (temporary) temporaryChats.add(id);
  if (conversationId) followUps.delete(conversationId);
  // Until the turn's `started` event, the message reads as being answered, not as unanswered.
  state.awaiting.add(id);
  // What a failed reply had done is in the saved chat, above the new message.
  if (state.live.get(id)?.ended) {
    state.live.delete(id);
    changed();
  }
  if (!conversationId) {
    if (!createTask) onProvisional?.(id);
    pendingUser.set(id, { text, images });
    // Listed from the start; a temporary chat never is, and a task's chat is already stored.
    if (!temporary && !createTask) {
      addPending({ id, text, projectId, workdir, agentId, model });
      state.conversations = withPending(state.conversations);
    }
    navigate({ kind: 'chat', id });
  } else {
    if (viewCache.chat?.key === `chat:${id}`) viewCache.chat.addOptimistic(text, images);
  }
  const visit = state.view;
  const submitted = submissions.begin(id);
  const rollback = () => {
    if (dropPending(id)) state.conversations = state.conversations.filter((c) => c.id !== id);
    // A chat that was never made stays marked: what was typed in it goes back to the new chat, not to disk.
    if (temporary && createTask) temporaryChats.delete(id);
    pendingUser.delete(id);
    state.awaiting.delete(id);
    if (viewCache.chat?.key === `chat:${id}`) viewCache.chat.removeOptimistic();
    // Only undo our own navigation. A later visit belongs to the user.
    if (!conversationId && state.view === visit && state.history[state.history.length - 1] === origin) {
      state.history.pop();
      navigate(origin, false);
    }
    if (!conversationId && !createTask) {
      state.history = state.history.filter((entry) => entry !== visit);
      state.future = state.future.filter((entry) => entry !== visit);
    }
    changed();
    return false;
  };
  try {
    onSending?.(id);
    await reported(
      api.send({
        conversationId: id,
        text,
        ...turn,
        carried,
        own,
        model: answer,
        images,
      })
    );
    sent();
    // IPC acceptance reserves the turn. Routing and user hooks can still reject it.
    if (!(await submitted)) return rollback();
    folders.length = 0;
    // The chat keeps the model it was sent with, before the list reloads (`composer/answering.ts`).
    keepChatModel(id, state.conversations, model);
    setTemporaryNext(temporaryByDefault());
    void refreshConversations();
  } catch {
    submissions.reject(id);
    return rollback();
  }
  return true;
}

/**
 * The assistant's built-in tools, each switchable for the chats you send from the + menu's
 * Tools (as Grok and Vibe show them): image generation is one tool among the others. Only the
 * tools this build has (`core/features.ts`).
 */
export const TOOL_GROUPS: { label: string; icon: string; names: string[]; hint: string }[] = [
  { label: 'Web search', icon: 'globe', names: ['web_search'], hint: 'Search the web and cite sources' },
  { label: 'Image generation', icon: 'image', names: ['generate_image'], hint: 'Create and edit images' },
  { label: 'Video generation', icon: 'video', names: ['generate_video'], hint: 'Short clips, or an image brought to life' },
  { label: 'Animations', icon: 'video', names: ['make_animation'], hint: 'Explainers, infographics and titles as code' },
  { label: 'Feeds', icon: 'globe', names: ['feeds_read'], hint: 'Read the RSS and Atom feeds you subscribed to' },
  { label: 'Browser', icon: 'globe', names: ['browser_view', 'browser_act', 'browser'], hint: 'Open, read and use web pages' },
  { label: 'Canvas', icon: 'file', names: ['canvas'], hint: 'Documents, apps and sheets beside the chat' },
  { label: 'Run code', icon: 'terminal', names: ['run_code'], hint: 'Python and JavaScript in a sandbox' },
  { label: 'Sub-agents', icon: 'workflow', names: ['delegate'], hint: 'Research in parallel' },
  { label: 'Message agents', icon: 'chat', names: ['message_agent'], hint: 'Ask your other agents' },
  { label: 'Tasks and reminders', icon: 'checklist', names: ['list_todos', 'add_todo', 'complete_todo', 'update_todo', 'propose_todos', 'delete_todo'], hint: 'Your task list, and reminders that only notify' },
  { label: 'Create routines', icon: 'clock', names: ['schedule_task'], hint: 'Runs at set times' },
  { label: 'Knowledge', icon: 'book', names: ['remember', 'forget', 'knowledge_write'], hint: 'Save what it learns about you' },
].filter((g) => g.names.some(toolOffered));
export const toolsOff = new Set<string>();

/** Image templates (Grok's "Modelo" cards): what to ask first and how to draw it. */
export const IMAGE_TEMPLATES: { id: string; label: string; icon: string; brief: string }[] = [
  {
    id: 'mascot',
    label: 'Mascot maker',
    icon: 'sparkle',
    brief:
      'This is a mascot or avatar. Unless I said, first ask me with ask_user for the style (options: Polished 2D game mascot, Chibi cute, Retro cartoon, Flat vector) and then the background (options: Plain white, Transparent look, In a scene). Then design one friendly, memorable character that fits the subject, centred, full body.',
  },
  {
    id: 'logo',
    label: 'Logo',
    icon: 'star',
    brief: 'This is a logo. Unless I said, first ask me with ask_user for the style (options: Minimal wordmark, Emblem or badge, Geometric icon, Hand-drawn) and the colours. Keep it simple, readable at small sizes, on a plain background.',
  },
  {
    id: 'sticker',
    label: 'Sticker',
    icon: 'image',
    brief: 'This is a die-cut sticker: bold outlines, a white border, plain background. Unless I said, ask me with ask_user for the style (options: Kawaii, Cartoon, Pixel art, Watercolour).',
  },
  { id: 'poster', label: 'Poster', icon: 'file', brief: 'This is a poster. Unless I said, ask me with ask_user for the mood (options: Bold and modern, Vintage, Minimal, Playful) and any text to show; keep text short and spelled exactly.' },
  {
    id: 'product',
    label: 'Product photo',
    icon: 'image',
    brief: 'This is a product photo. Unless I said, ask me with ask_user for the setting (options: White studio, Lifestyle scene, Flat lay, Dramatic dark). Realistic lighting, sharp focus on the product.',
  },
];

/** The message for image mode: use the image tool, with the chosen shape, count and template. */
export function imageDirective(img: { shape: string; count: number; template: string | null }, text: string): string {
  const t = IMAGE_TEMPLATES.find((x) => x.id === img.template);
  // i18n-ok: the message to the image model, in English whatever the interface language.
  const what = img.count > 1 ? `${img.count} images (variations)` : 'an image';
  // i18n-ok: the same message.
  return `Create ${what} with generate_image (shape: ${img.shape}${img.count > 1 ? `, count: ${img.count}` : ''}).${t ? ` ${t.brief}` : ''}\n\n${text || (translate('Surprise me.') ?? 'Surprise me.')}`;
}

/** Connectors switched off from the + menu; every ready one is on unless listed here. */
export const connectorsOff = new Set<string>();
export let knownConnectors: string[] = [];
export function setKnownConnectors(ids: string[]) {
  knownConnectors = ids;
}

/** The connectors a turn may use, or null for all of them. */
function connectorChoice(): string[] | null {
  return connectorsOff.size ? knownConnectors.filter((c) => !connectorsOff.has(c)) : null;
}

/** Models a new chat is sent to side by side; comparing when there are two or more. */
export let compareModels: string[] = [];
export function setCompareModels(models: string[]) {
  compareModels = models;
}

/** Sends one prompt to every compared model, each in a temporary conversation of its own. */
async function sendComparison(text: string, images: { mediaType: string; data: string }[], carried: Carried[], own: boolean, onSending?: (id: string) => void) {
  const projectId = state.view.kind === 'home' ? (state.view.projectId ?? null) : null;
  const columns = compareModels.map((model) => ({ id: newId(), model }));
  navigate({ kind: 'compare', prompt: text, columns });
  // Keep the comparison on screen, but read just the first column aloud.
  onSending?.(columns[0]!.id);
  const results = await Promise.allSettled(columns.map((c) => api.send({ conversationId: c.id, text, model: c.model, speed: state.speed, approval: approvalNow(null), projectId, temporary: true, images, carried, own })));
  const failed = results.find((r): r is PromiseRejectedResult => r.status === 'rejected');
  if (failed) toast(String(failed.reason), 'error');
  return onSending ? results[0]?.status === 'fulfilled' : results.some((r) => r.status === 'fulfilled');
}

/** A model's name under a reply. A chat opened with the window may come before the list of models: the name takes the id's place when it arrives. */
export function modelLabel(reference: string): HTMLElement {
  const label = h('span', { class: 'no-translate', title: showAdvanced.get() ? reference.slice(reference.indexOf('/') + 1) : undefined }, modelName(reference));
  if (!state.modelsLoaded) {
    const stop = subscribe(() => {
      if (!state.modelsLoaded) return;
      stop();
      label.textContent = modelName(reference);
    });
  }
  return label;
}

/** Picks the two or three models a new chat is compared across. */
export function openCompareDialog(onDone: () => void) {
  void modal((close) => {
    const chosen = new Set(compareModels.length ? compareModels : state.model ? [state.model] : []);
    const list = h('div', { class: 'compare-pick' });
    const render = () =>
      clear(
        list,
        state.models.map((m) => {
          const box = h('input', { type: 'checkbox', checked: chosen.has(m.reference), disabled: !chosen.has(m.reference) && chosen.size >= 3 });
          box.addEventListener('change', () => {
            if (box.checked) chosen.add(m.reference);
            else chosen.delete(m.reference);
            render();
          });
          return h('label', { class: 'compare-option' }, box, h('span', { class: 'model-name' }, m.name), h('span', { class: 'muted' }, m.providerLabel));
        })
      );
    render();
    const start = () => {
      if (chosen.size < 2) return void toast('Choose at least two models.', 'error');
      compareModels = [...chosen];
      close();
      onDone();
    };
    return h(
      'div',
      { class: 'dialog-small' },
      modalHeader('Compare models', close, { flush: true }),
      h('p', { class: 'muted' }, 'Your next message goes to each model side by side. Keep the answer you like best and carry on with that model.'),
      list,
      h('div', { class: 'dialog-actions' }, h('button', { class: 'btn btn-secondary', on: { click: close } }, 'Cancel'), h('button', { class: 'btn btn-primary', on: { click: start } }, 'Compare'))
    );
  });
}

export { setTemporaryNext, temporaryChats, temporaryNext };

/** Whether the next Code session starts in a new git worktree. */
export const worktree = choice('cortex.worktree', ['auto', 'on', 'off'] as const, 'auto');

/** Whether a new Code session in `folder` starts in its own worktree. */
export function worktreeNext(folder: string): boolean {
  const mode = worktree.get();
  return mode === 'auto' ? state.repos.some((repo) => repo.path === folder) : mode === 'on';
}

/** Messages typed on the home screen, shown before the new conversation is on disk. */
export const pendingUser = new Map<string, { text: string; images: { mediaType: string; data: string }[] }>();

export async function refreshConversations() {
  state.conversations = withPending(await api.conversations());
  changed();
}
