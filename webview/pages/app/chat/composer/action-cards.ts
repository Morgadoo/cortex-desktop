import { invoke, shown } from '../../core/call';
import { sentence, translate } from '../../core/i18n';
import { suggestActions } from '../../core/prefs';
import { openProject } from '../../core/project-page';
import { state } from '../../core/state';
import { hasCalendar } from '../../pages/connections/calendars';
import { editTask } from '../../pages/tasks';
import { clear, h } from '../../ui/h';
import { loadCodeTasks } from '../code-status';
import { newTask, pickRepository } from '../code-tasks';
import { codeFields, routineFields, matchName, noteTitle, queryOf, scheduleFields } from './action-fields';
import { calendarForm, searchLocal } from './action-forms';
import { privateKnown, setPrivate } from './private-badge';
import { draftNote } from '../../pages/notes';

interface Offer {
  label: string;
  detail: string;
  accept: () => void | Promise<void>;
}

// The field and action half of the registry, keyed by the Decisor's wire ids.
const cards = {
  routine(text: string) {
    const preset = routineFields(text);
    const { frequency, title } = preset;
    const day = frequency.kind === 'once' ? frequency.date : (translate('Daily') ?? 'Daily');
    return { label: 'New routine', detail: `${day} ${frequency.time} · ${title || text}`, accept: () => editTask(null, () => {}, preset) };
  },
  project(text: string) {
    const p = matchName(text, state.projects, (p) => p.name);
    return p && { label: 'Open project', detail: p.name, accept: () => openProject(p.id) };
  },
  note(text: string) {
    const title = noteTitle(text);
    return { label: 'New note', detail: title, accept: () => draftNote(title) };
  },
  private() {
    if (privateKnown()) return;
    return { label: 'Switch to Private mode', detail: '', accept: () => setPrivate(true) };
  },
  code(text: string) {
    const { folder, task } = codeFields(text);
    const target = folder ?? text.split(/:\s+/u)[0]!;
    const repo = matchName(target, state.repos, (r) => r.path) ?? matchName(target, state.repos, (r) => r.path.split(/[\\/]/).pop() ?? '');
    if (!repo && !folder) return;
    const start = (selected: (typeof state.repos)[number]) => newTask(selected, loadCodeTasks, task);
    return { label: 'New Code task', detail: repo?.path ?? folder!, accept: () => (repo ? start(repo) : pickRepository(start)) };
  },
  search(text: string) {
    const query = queryOf(text);
    if (!query) return;
    return { label: 'Search chats and notes', detail: query, accept: () => searchLocal(query) };
  },
  async calendar(text: string) {
    if (!(await hasCalendar())) return;
    const fields = scheduleFields(text);
    return { label: 'Calendar event', detail: `${fields.date} ${fields.time} · ${fields.title}`, accept: () => calendarForm(fields) };
  },
} satisfies Record<string, (text: string) => Offer | undefined | Promise<Offer | undefined>>;

type Choice = [keyof typeof cards, number];

export function actionCards(input: HTMLTextAreaElement) {
  const button = h('button', { class: 'autocomplete-hint action-card', type: 'button', hidden: true });
  let timer: number | undefined;
  let ticket = 0;
  const dismiss = () => {
    ++ticket;
    window.clearTimeout(timer);
    timer = undefined;
    if (document.activeElement === button) input.focus();
    button.hidden = true;
    button.onclick = null;
    clear(button);
  };
  async function preview(text: string, id: number) {
    const current = () => ticket === id && input.isConnected && input.value === text && suggestActions.get();
    if (!current()) return;
    const choice = await invoke<Choice | null>('chat_suggest_card', { text });
    if (!choice || !current()) return;
    const [key, confidence] = choice;
    const offer = await cards[key](text);
    if (!offer || !current()) return;
    button.title = sentence('{0} · {1}% confidence · Local centroids', translate(offer.label) ?? offer.label, String(Math.round(confidence * 100))).join('');
    clear(button, h('strong', {}, offer.label), h('span', { class: 'no-translate', style: { 'overflow-wrap': 'anywhere' } }, offer.detail.slice(0, 100)), h('kbd', {}, 'Tab'));
    button.onclick = () => {
      const valid = current();
      dismiss();
      if (valid) void Promise.resolve(offer.accept()).catch(shown);
    };
    button.hidden = false;
  }
  window.addEventListener('action-suggestions-changed', dismiss);
  input.addEventListener('input', (e) => {
    dismiss();
    const text = input.value.trim();
    if (!suggestActions.get() || (e instanceof InputEvent && e.isComposing) || text.startsWith('/') || text.length > 4096 || text.split(/\s+/u, 3).length < 3) return;
    const id = ticket;
    const draft = input.value;
    timer = window.setTimeout(
      () =>
        void preview(draft, id)
          .catch(shown)
          .finally(() => {
            if (ticket === id) timer = undefined;
          }),
      250
    );
  });
  function keydown(e: KeyboardEvent) {
    if (e.isComposing || e.defaultPrevented) return;
    if (e.key === 'Escape' && (!button.hidden || timer !== undefined)) {
      e.preventDefault();
      e.stopPropagation();
      dismiss();
    } else if (!button.hidden && !e.shiftKey && !e.altKey && !e.ctrlKey && !e.metaKey && (e.key === 'Tab' || (e.target === button && e.key === 'Enter'))) {
      e.preventDefault();
      e.stopPropagation();
      if (e.target === button) button.click();
      else button.focus();
    }
  }
  input.addEventListener('keydown', keydown);
  button.addEventListener('keydown', keydown);
  return { button, dismiss };
}
