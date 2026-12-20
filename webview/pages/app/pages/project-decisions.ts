/**
 * The project page's Decisions tab (roadmap R4.4, design D7 of `decision-log`): record a decision;
 * review what Cortex proposed in the "Para rever" box (nothing proposed counts until accepted);
 * the decisions in force with who decided, when and the chat they came from (a click opens the
 * message); Replace and Withdraw; the earlier ones; and the lines of the chats' cards that can be
 * marked as decisions. Decision text is shown as plain text.
 */
import { api, type Decision, type DecisionsView } from '../core/api';
import { openProjectTask } from '../core/project-page';
import { reported, shown } from '../core/call';
import { activeCount, byline, groups, replacement } from '../core/decision-log';
import { hasDecision } from '../core/project-citations';
import { state } from '../core/state';
import { openChatAt } from '../chat/turn-actions';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { confirmDialog, modal, promptText, toast } from '../ui/overlay';
import { reviewBox } from '../ui/review-box';
import { button, emptyState } from '../ui/ui';
import type { PanelContext, ProjectPanel } from './project-panels';
import { scrollBehavior } from '../ui/motion';

/** A date as the person reads dates. */
function day(at: string): string {
  return new Date(at).toLocaleDateString(undefined, { dateStyle: 'medium' });
}

/** The chat a decision came from, as a button that opens the message. */
function sourceButton(source: Decision['source']): HTMLElement | null {
  if (!source?.chat) return null;
  const known = state.conversations.some((c) => c.id === source.chat);
  const title = source.title || 'Chat';
  return h(
    'button',
    {
      type: 'button',
      class: 'cite cite-doc cite-chat',
      title: known ? `Open this message in the chat ${title}` : 'This chat is no longer available.',
      disabled: known ? undefined : 'true',
      on: { click: () => openChatAt(source.chat, source.message ?? 0, title) },
    },
    icon('chat', 12),
    title.length > 40 ? `${title.slice(0, 40).trim()}…` : title
  );
}

export async function decisionsCount(ctx: PanelContext): Promise<number> {
  return activeCount((await api.projectDecisions(ctx.projectId)).decisions);
}

export function decisionsPanel(ctx: PanelContext): ProjectPanel {
  const el = h('div', { class: 'project-decisions' });
  const findings = h('div', { 'aria-live': 'polite' });
  let revision = 0;
  const check = async () => {
    const request = ++revision;
    clear(findings, 'Loading…');
    try {
      const rows = await api.checkRules(ctx.projectId);
      if (request !== revision) return;
      clear(
        findings,
        rows.length
          ? h(
              'ul',
              {},
              rows.map((r) => h('li', {}, h('strong', {}, r.note), ` · ${r.rule} — `, h('span', {}, r.explanation)))
            )
          : 'No violations found.'
      );
    } catch {
      if (request === revision) clear(findings, 'Could not check rules.');
    }
  };
  const folder = async (detach: boolean) => {
    if (!(await api.ruleFolder(ctx.projectId, detach))) return;
    revision++;
    clear(findings);
    if (!detach) await check();
  };
  const rules = h(
    'section',
    { class: 'decision-section' },
    h('h3', {}, 'Rules'),
    h('p', { class: 'muted' }, 'Project agents can read matching glossary entries and rule findings from the vault you choose.'),
    h(
      'div',
      { class: 'memory-add' },
      button({ label: 'Choose project vault', onClick: () => void folder(false).catch(shown) }),
      button({ label: 'Detach', onClick: () => void folder(true).catch(shown) }),
      button({ label: 'Check rules', onClick: () => void check() })
    ),
    findings
  );
  const convert = (d: Decision) =>
    modal((close) => {
      const draft = h('textarea', { class: 'input', rows: 9, 'aria-label': 'Rule' });
      draft.value = `---\nkind: required\non: Module\nproperty: owner\n---\n${d.text}`;
      const destination = h('p', { class: 'muted' });
      const choice = h('select', { class: 'input', 'aria-label': 'Create note' }, h('option', { value: 'vision' }, 'Vision note'), h('option', { value: 'rule' }, 'Rule'));
      const update = () => {
        draft.hidden = choice.value !== 'rule';
        destination.textContent = `${draft.hidden ? 'Visão' : 'Regras'}/${d.id}.md`;
      };
      choice.addEventListener('change', update);
      update();
      const save = button({
        label: 'Save',
        variant: 'primary',
        onClick: () => {
          save.disabled = true;
          void api
            .decisionNote(ctx.projectId, d.id, draft.hidden ? null : draft.value)
            .then((path) => {
              close();
              toast(path);
              void check();
            })
            .catch(shown)
            .finally(() => {
              save.disabled = false;
            });
        },
      });
      return h('div', { class: 'dialog-small' }, h('h2', {}, 'Create note'), h('p', {}, d.text), choice, destination, draft, h('div', { class: 'dialog-actions' }, button({ label: 'Cancel', onClick: close }), save));
    });
  const page = state.view;
  let citation = page.kind === 'project' && page.id === ctx.projectId && page.citation?.tab === 'decisions' ? page.citation : null;
  let view: DecisionsView | null = null;
  let seen = state.decisions.get(ctx.projectId) ?? 0;

  const set = (next: DecisionsView) => {
    view = next;
    render();
  };
  const run = async (work: Promise<DecisionsView>) => {
    try {
      set(await reported(work));
    } catch {
      /* Already shown. */
    }
  };
  const load = () => run(api.projectDecisions(ctx.projectId));

  const input = h('input', { class: 'input', placeholder: 'Record a decision, e.g. “We stay in Alfama”', 'aria-label': 'A decision for this project' });
  const add = async () => {
    if (!input.value.trim()) return;
    await run(api.addDecision(ctx.projectId, input.value));
    input.value = '';
    input.focus();
  };
  input.addEventListener('keydown', (e) => {
    if (e.key === 'Enter') void add();
  });
  const adder = h('div', { class: 'memory-add' }, input, button({ variant: 'primary', label: 'Add', onClick: () => void add() }));

  const replace = async (d: Decision) => {
    const text = await promptText('Replace this decision with', d.text);
    if (text?.trim() && text.trim() !== d.text) await run(api.replaceDecision(ctx.projectId, d.id, text));
  };
  const withdraw = async (d: Decision) => {
    if (!(await confirmDialog('Withdraw this decision?', 'The project’s chats stop using it, and what came from it leaves the notebook and the search.', 'Withdraw'))) return;
    await run(api.withdrawDecision(ctx.projectId, d.id));
  };

  const row = (d: Decision, all: readonly Decision[]): HTMLElement => {
    const newer = d.status === 'superseded' ? replacement(d, all) : undefined;
    const status = d.status === 'superseded' ? h('span', { class: 'decision-status' }, 'Replaced') : d.status === 'withdrawn' ? h('span', { class: 'decision-status' }, 'Withdrawn') : null;
    const actions =
      d.status === 'active'
        ? h(
            'div',
            { class: 'decision-actions' },
            button({ variant: 'subtle', size: 'sm', label: 'Create note', onClick: () => void convert(d) }),
            button({ variant: 'subtle', size: 'sm', icon: 'edit', label: 'Replace…', onClick: () => void replace(d) }),
            button({ variant: 'subtle', size: 'sm', label: 'Withdraw', onClick: () => void withdraw(d) })
          )
        : null;
    return h(
      'li',
      { class: `decision-row decision-${d.status}`, 'data-decision-id': d.id },
      h('span', { class: 'decision-icon' }, icon(d.status === 'active' ? 'check' : 'close', 16)),
      h(
        'div',
        { class: 'decision-main' },
        h('div', { class: 'decision-text' }, d.text, status),
        h('div', { class: 'decision-meta muted' }, metaLine(d, d.decidedAt), sourceButton(d.source)),
        d.status === 'active'
          ? button({
              label: 'Create task',
              size: 'sm',
              onClick: () =>
                void api
                  .addTask(ctx.projectId, d.text, null, null, d.id)
                  .then((list) => openProjectTask(ctx.projectId, list.tasks[list.tasks.length - 1]!.id))
                  .catch(shown),
            })
          : null,
        newer ? h('button', { type: 'button', class: 'link decision-newer', on: { click: () => focus(newer.id) } }, `Replaced by: ${newer.text}`) : null
      ),
      actions
    );
  };

  /** Scrolls to a decision and flashes it. */
  const focus = (id: string) => {
    const target = el.querySelector<HTMLElement>(`[data-decision-id="${CSS.escape(id)}"]`);
    if (!target) return toast('This project source is no longer available.');
    target.scrollIntoView({ behavior: scrollBehavior(), block: 'center' });
    target.classList.remove('flash');
    void target.offsetWidth;
    target.classList.add('flash');
  };

  function render() {
    if (!view) {
      clear(el, h('p', { class: 'muted' }, 'Loading…'));
      return;
    }
    const all = view.decisions;
    const g = groups(all);
    ctx.setCount('decisions', g.active.length);
    const review = reviewBox({
      title: 'To review',
      intro: 'Cortex suggested these from the project’s chats. They count as decided only once you accept them.',
      items: g.proposed.map((d) => ({ id: d.id, text: d.text, meta: metaLine(d, d.changedAt), source: sourceButton(d.source) })),
      onAccept: (item, text) => void run(api.acceptDecision(ctx.projectId, item.id, text ?? null)),
      onDecline: (item) => void run(api.declineDecision(ctx.projectId, item.id)),
    });
    const candidates = view.candidates.length
      ? h(
          'section',
          { class: 'decision-candidates' },
          h('h3', {}, 'From the chats'),
          h('p', { class: 'muted' }, 'What the project’s chats settled, from their summaries. Mark what the project must keep to.'),
          h(
            'ul',
            { class: 'decision-list' },
            view.candidates.map((c) =>
              h(
                'li',
                { class: 'decision-row' },
                h('div', { class: 'decision-main' }, h('div', { class: 'decision-text' }, c.text), h('div', { class: 'decision-meta muted' }, sourceButton({ chat: c.chat, title: c.title, message: c.message }))),
                button({ variant: 'secondary', size: 'sm', icon: 'check', label: 'Mark as decision', onClick: () => void run(api.addDecision(ctx.projectId, c.text, { chat: c.chat, message: c.message })) })
              )
            )
          )
        )
      : null;
    const empty = !g.active.length && !g.proposed.length && !g.earlier.length;
    clear(
      el,
      rules,
      h('h3', {}, 'Decisions'),
      h('p', { class: 'muted project-intro' }, 'What this project decided. Every chat in the project follows the decisions in force.'),
      adder,
      review,
      empty
        ? emptyState('check', 'No decisions yet', 'Type one above, mark an answer in a chat with “Mark as decision”, or accept what Cortex suggests from the chats.')
        : g.active.length
          ? h(
              'section',
              { class: 'decision-section' },
              h('h3', {}, 'In force'),
              h(
                'ul',
                { class: 'decision-list' },
                g.active.map((d) => row(d, all))
              )
            )
          : null,
      g.earlier.length
        ? h(
            'section',
            { class: 'decision-section decision-earlier' },
            h('h3', {}, 'Earlier'),
            h(
              'ul',
              { class: 'decision-list' },
              g.earlier.map((d) => row(d, all))
            )
          )
        : null,
      candidates
    );
    if (citation && el.isConnected) {
      const { key } = citation;
      citation = null;
      if (hasDecision(all, key)) focus(key);
      else toast('This project source is no longer available.');
    }
  }

  render();
  void load();
  return {
    el,
    dirty: () => !!input.value.trim(),
    update() {
      const stamp = state.decisions.get(ctx.projectId) ?? 0;
      if (stamp !== seen) {
        seen = stamp;
        void load();
      }
    },
  };
}

/**
 * Who decided, then when, as separate pieces: the interface translates "Suggested by Cortex" on its
 * own, and a sentence glued to a date would never match the catalogue.
 */
function metaLine(d: Decision, at: string): HTMLElement {
  return h('span', {}, h('span', {}, byline(d)), ' · ', h('span', {}, day(at)));
}
