/**
 * Decisions in a project chat (roadmap R4.4, design D3 and D6 of `decision-log`): "Mark as
 * decision" under an answer records it in the project's log, citing that answer, and an answer's
 * `[decision: <id>]` citations become buttons that open the decision on the project's Decisions
 * tab. Outside a project neither shows.
 */
import { api, type Conversation, type Turn } from '../core/api';
import { reported } from '../core/call';
import { firstSentence } from '../core/decision-log';
import { openProject } from '../core/project-page';
import { state } from '../core/state';
import { h } from '../ui/h';
import { icon } from '../ui/icons';
import { promptText, toast } from '../ui/overlay';
import { textOf } from './transcript';

/** Asks for the decision's text (the answer's first sentence to start from) and records it. */
export async function markDecision(conversation: Conversation, turn: Turn) {
  const project = conversation.projectId;
  if (!project) return;
  const text = await promptText('Mark as decision', firstSentence(textOf(turn.parts)), 'What was decided');
  if (!text?.trim()) return;
  try {
    await reported(api.addDecision(project, text, { chat: conversation.id, message: turn.index }));
    toast('Recorded on the project’s Decisions tab. Every chat in the project follows it.');
  } catch {
    /* Already shown. */
  }
}

/** The action-row button, in a project chat only. */
export function decisionButton(conversation: Conversation, turn: Turn): HTMLElement | null {
  if (!conversation.projectId) return null;
  return h('button', { class: 'icon-btn small', title: 'Mark as decision', on: { click: () => void markDecision(conversation, turn) } }, icon('check', 16));
}

/** Makes the answer's decision citations (drawn as pills by the Markdown renderer) open the decision. */
export function linkDecisionCitations(el: HTMLElement, conversation: Conversation) {
  const project = conversation.projectId;
  for (const pill of el.querySelectorAll<HTMLElement>('.cite-decision[data-decision]')) {
    const id = pill.dataset.decision ?? '';
    const button = h('button', { class: 'cite cite-doc cite-decision', title: project ? 'Open this decision on the project’s Decisions tab' : 'A decision of a project' }, icon('check', 12), 'Decision');
    button.addEventListener('click', (e) => {
      e.preventDefault();
      e.stopPropagation();
      if (!project) return;
      state.focusDecision = id;
      openProject(project, 'decisions');
    });
    pill.replaceWith(button);
  }
}
