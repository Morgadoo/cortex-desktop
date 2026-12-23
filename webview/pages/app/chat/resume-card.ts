/** Recovery actions for a reply that stopped before the work was done. */
import { api, type Conversation } from '../core/api';
import { reported, shown } from '../core/call';
import type { TurnLimit } from '../core/generated/ipc';
import { approvalNow, navigate, state } from '../core/state';
import { openSettings } from '../settings/index';
import { h } from '../ui/h';
import { icon } from '../ui/icons';
import { anotherModelButton } from './another-model';
import { chatModel } from './composer/answering';
import { failedCard } from './error-card';
import { privateCard } from './private-card';
import { continuesFirst, offersAnotherModel } from './recovery-models';
import { readyModel } from './ready-model';
import { isPrivateRefusal } from './route-reason';

/** Activity can go stale. Read the current stop before requesting a fresh turn. */
export async function continueStopped(id: string, button: HTMLButtonElement) {
  if (button.disabled) return;
  button.disabled = true;
  try {
    const chat = await reported(api.conversation(id));
    if (!chat.running && chat.stopKey && chat.limitStop && chat.limitStop.limit !== 'monthly' && chat.model) {
      await reported(api.send({ conversationId: id, text: '', model: chatModel(id, state.conversations, state.models) ?? chat.model, speed: state.speed, approval: approvalNow(id), resume: true, stopKey: chat.stopKey }));
    }
    navigate({ kind: 'chat', id });
  } catch {
    button.disabled = false;
  }
}

/** The button that picks a turn up where it stopped (`resume`: nothing added). */
function resumeButton(conversationId: string, label: string, stopKey?: string, variant: 'primary' | 'secondary' = 'primary'): HTMLButtonElement {
  const resume = h('button', { class: `btn btn-${variant}` }, icon('retry', 15), label);
  const again = () => {
    resume.textContent = label;
    resume.disabled = false;
  };
  resume.addEventListener('click', async () => {
    if (resume.disabled) return;
    resume.disabled = true;
    resume.textContent = 'Continuing…';
    const model = state.model ?? (await readyModel(conversationId));
    if (!model) return again();
    // `reported` has shown why; the button can be tried again.
    await reported(api.send({ conversationId, text: '', model, speed: state.speed, approval: approvalNow(conversationId), resume: true, stopKey })).catch(again);
  });
  return resume;
}

/** A notice with a button that picks the turn up where it stopped; `also` is a second, quieter way on. */
export function resumeCard(conversationId: string, title: string, hint: string, label: string, stopKey?: string, tone: 'error' | 'notice' = 'error', also: () => HTMLElement | null = () => null): HTMLElement {
  return h(
    'div',
    { class: tone === 'notice' ? 'error-card notice' : 'error-card' },
    icon('wait', 16),
    h('div', { class: 'grow' }, h('strong', {}, title), h('div', { class: 'hint' }, hint)),
    h('div', { class: 'error-actions' }, resumeButton(conversationId, label, stopKey), also())
  );
}

/** Why the last reply failed, as a chat opened again has it: the card the person saw then. */
export function failureCard(id: string, error: string, failedModels: readonly string[] = []): HTMLElement {
  if (isPrivateRefusal(error)) return privateCard(id, error);
  const another = offersAnotherModel(error);
  // One main action: with another model on offer, continuing with the same one comes second,
  // except with a model on this computer, which can be started again.
  const again = !another || continuesFirst(error);
  const resume = resumeButton(id, 'Continue', undefined, again ? 'primary' : 'secondary');
  if (!another) return failedCard(error, [resume]);
  const other = anotherModelButton(id, failedModels, again ? 'secondary' : 'primary');
  return failedCard(error, again ? [resume, other] : [other, resume]);
}

export function limitCard(conversation: Pick<Conversation, 'id' | 'agentId' | 'stopKey' | 'resumeLimits'>, limit: TurnLimit): HTMLElement {
  // The reply above already gives the reason, and no turn limit would fix it.
  if (limit === 'loop' || limit === 'storage') return resumeCard(conversation.id, 'This reply stopped before it finished', 'Continue picks up from the work already done.', 'Continue', conversation.stopKey);
  const agent = conversation.agentId;
  if (limit === 'monthly') return h('div', { class: 'error-card' }, h('button', { class: 'btn btn-link', on: { click: () => navigate(agent ? { kind: 'agent', id: agent } : { kind: 'page', page: 'agents' }) } }, 'Open agent budget'));
  const change = async () => {
    await openSettings('tools', 'task-turn-limits');
    const current = await api.conversation(conversation.id).catch(shown);
    const hint = card.querySelector('.hint');
    if (hint && current?.resumeLimits && current.stopKey === conversation.stopKey) hint.textContent = current.resumeLimits;
  };
  const limits = () => h('button', { class: 'btn btn-link small', on: { click: () => void change() } }, 'Change limits');
  const card = resumeCard(conversation.id, 'Turn limit reached', conversation.resumeLimits ?? 'Continue picks up from the work already done.', 'Continue', conversation.stopKey, 'error', limits);
  return card;
}
