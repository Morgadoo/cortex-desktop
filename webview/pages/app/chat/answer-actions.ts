/**
 * Actions on an answer (Open WebUI's message actions): prompts of your own about it, sent as the
 * next message, and the dialog that edits their list. The row under an answer shows them as ⚡,
 * simple mode's ⋯ as "Ask about this answer…".
 */
import type { Turn } from '../core/api';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { modal, popover, toast } from '../ui/overlay';
import { button, iconButton, modalHeader } from '../ui/ui';
import { json } from '../core/prefs';
import { composer } from './composer/current';
import { textOf } from './transcript';

interface AnswerAction {
  name: string;
  prompt: string;
}

const DEFAULT_ANSWER_ACTIONS: AnswerAction[] = [
  { name: 'Summarize', prompt: 'Summarize that answer in three short bullet points.' },
  { name: 'Explain more simply', prompt: 'Explain that answer again in plain words, as to someone new to the subject.' },
  { name: 'Make a checklist', prompt: 'Turn that answer into a checklist of concrete steps, as a Markdown task list.' },
  { name: 'Find the weak points', prompt: 'What in that answer is most likely wrong, missing or oversimplified? Be specific.' },
];

/** The actions under each answer: the built-in ones until the user changes the list. */
const answerActionsPref = json<AnswerAction[] | null>('cortex.answerActions', () => null);

function answerActions(): AnswerAction[] {
  const saved = answerActionsPref.get();
  if (Array.isArray(saved)) return saved.filter((a) => a && typeof a.name === 'string' && typeof a.prompt === 'string');
  return DEFAULT_ANSWER_ACTIONS;
}

function saveAnswerActions(actions: AnswerAction[]) {
  if (!answerActionsPref.set(actions)) toast('The actions could not be saved.', 'error');
}

/** Edits the list of answer actions: a name and the prompt each one sends. */
function editAnswerActions() {
  void modal((close) => {
    const rows = h('div', { class: 'action-rows' });
    const addRow = (a: AnswerAction) => {
      const name = h('input', { class: 'input', value: a.name, placeholder: 'Name' });
      const prompt = h('textarea', { class: 'input textarea', rows: 2, placeholder: 'What would you like to know about this answer?' });
      prompt.value = a.prompt;
      const row = h('div', { class: 'action-row' }, h('div', { class: 'action-fields' }, name, prompt), iconButton({ icon: 'trash', title: 'Remove', size: 'sm', onClick: () => row.remove() }));
      rows.append(row);
    };
    answerActions().forEach(addRow);
    const save = () => {
      const list = [...rows.querySelectorAll('.action-row')]
        .map((r) => ({ name: (r.querySelector('input') as HTMLInputElement).value.trim(), prompt: (r.querySelector('textarea') as HTMLTextAreaElement).value.trim() }))
        .filter((a) => a.name && a.prompt);
      saveAnswerActions(list);
      close();
      toast('Actions saved.');
    };
    return h(
      'div',
      { class: 'dialog-small wide' },
      modalHeader('Answer actions', close, { flush: true }),
      h('p', { class: 'muted small' }, 'Each action asks about the answer it is under, as a new message in the chat. Write {{answer}} to put the answer’s text in the prompt yourself.'),
      rows,
      h(
        'div',
        { class: 'dialog-actions' },
        button({
          variant: 'secondary',
          icon: 'plus',
          label: 'Add an action',
          onClick: () => {
            addRow({ name: '', prompt: '' });
            const last = rows.lastElementChild;
            last?.scrollIntoView({ block: 'nearest' });
            last?.querySelector('input')?.focus();
          },
        }),
        button({
          variant: 'subtle',
          label: 'Restore the built-in ones',
          onClick: () => {
            clear(rows);
            DEFAULT_ANSWER_ACTIONS.forEach(addRow);
          },
        }),
        h('span', { class: 'spacer' }),
        button({ variant: 'secondary', label: 'Cancel', onClick: close }),
        button({ variant: 'primary', label: 'Save', onClick: save })
      )
    );
  });
}

/**
 * Actions on an answer (Open WebUI's message actions): prompts of your own about it, sent as the
 * next message. An earlier answer is quoted so the model knows which one is meant.
 */
export function actionsButton(turn: Turn, isLast: boolean): HTMLElement {
  const b = h('button', { class: 'icon-btn small', title: 'Actions' }, icon('bolt', 16));
  b.addEventListener('click', () => openAnswerActions(b, turn, isLast));
  return b;
}

export function openAnswerActions(anchor: HTMLElement, turn: Turn, isLast: boolean) {
  const answer = textOf(turn.parts);
  const run = (a: AnswerAction) => {
    close();
    const withAnswer = a.prompt.includes('{{answer}}');
    const prompt = withAnswer ? a.prompt.split('{{answer}}').join(answer) : a.prompt;
    if (!isLast && !withAnswer) composer.setQuote(answer.length > 1500 ? `${answer.slice(0, 1500)}…` : answer);
    composer.setText(prompt);
    void composer.submit();
  };
  const close = popover(
    anchor,
    h(
      'div',
      { class: 'menu' },
      h('div', { class: 'menu-heading' }, 'Ask about this answer'),
      ...answerActions().map((a) => h('button', { class: 'menu-item', title: a.prompt, on: { click: () => run(a) } }, icon('bolt', 15), h('span', {}, a.name))),
      h('div', { class: 'menu-sep' }),
      h(
        'button',
        {
          class: 'menu-item',
          on: {
            click: () => {
              close();
              editAnswerActions();
            },
          },
        },
        icon('settings', 15),
        h('span', {}, 'Edit actions…')
      )
    ),
    'above',
    { focus: true }
  );
}
