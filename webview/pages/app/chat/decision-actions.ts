/**
 * Decisions in a project chat (roadmap R4.4, design D3 and D6 of `decision-log`): "Mark as
 * decision" under an answer records it in the project's log, citing that answer, and an answer's
 * `[decision: <id>]` citations become buttons that open the decision on the project's Decisions
 * tab. Outside a project neither shows.
 */
import { api, type Conversation, type Turn } from '../core/api';
import { reported } from '../core/call';
import { firstSentence } from '../core/decision-log';
import { citationFor, hasDecision, verifySection } from '../core/project-citations';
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

/** Check the current source before leaving the answer. The destination checks again after loading. */
export function linkProjectCitations(el: HTMLElement, conversation: Conversation, turn: Turn) {
  const project = conversation.projectId;
  for (const pill of el.querySelectorAll<HTMLElement>('span.cite-decision[data-decision], span.cite-notebook[data-notebook]')) {
    const key = pill.dataset.notebook ?? pill.dataset.decision ?? '';
    const tab = pill.dataset.notebook !== undefined ? 'notebook' : 'decisions';
    const title = tab === 'notebook' ? 'Notebook' : project ? 'Open this decision on the project’s Decisions tab' : 'A decision of a project';
    const button = h('button', { type: 'button', class: pill.className, title }, ...Array.from(pill.childNodes));
    button.addEventListener('click', async (e) => {
      e.preventDefault();
      e.stopPropagation();
      const unavailable = () => toast('This project source is no longer available.');
      if (!project || !state.projects.some((p) => p.id === project)) return unavailable();
      const citation = citationFor(project, tab, key, turn.parts);
      if (!citation) return unavailable();
      const view = state.view;
      try {
        const found = tab === 'decisions' ? hasDecision((await api.projectDecisions(project)).decisions, key) : await verifySection(await api.projectNotebook(project), citation, turn.time, (n) => api.projectNotebookVersion(project, n));
        if (view !== state.view || !button.isConnected) return;
        if (!found) return unavailable();
        openProject(project, tab, citation);
      } catch {
        if (button.isConnected) unavailable();
      }
    });
    pill.replaceWith(button);
  }
}
