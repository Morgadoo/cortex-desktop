/**
 * The activity log in Settings → Privacy (R6.11): the card with its counts and whether the chain
 * verifies, the "Registo de atividade" dialog with filters, export, how long entries are kept, and
 * the "Always allow" grants of each chat with a way to revoke them. Everything shown comes from the
 * log; tool names, chat titles and arguments are the user's or the model's text, drawn as text
 * nodes and never translated.
 */
import { call, invoke, shown } from '../core/call';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { confirmDialog, modal, toast } from '../ui/overlay';
import { plural } from '../core/plural';
import { state } from '../core/state';
import { button, card, modalHeader } from '../ui/ui';
import { row } from './row';
import type { Cards } from './card';
import { composer } from '../chat/composer/current';
import { grantLabel } from '../chat/tool-labels';
import { fileSize } from '../core/format';
import { dateTime, shortDate } from '../core/locale';
import { showAdvanced } from '../core/prefs';
import { activityLines } from './activity-lines';
import { gapSentence, holeSentence, NOT_RECORDING, type NotRecording } from '../core/record';

type Kind = 'tool' | 'approval' | 'route' | 'egress' | 'grant' | 'revoke' | 'agent_run' | 'external_tool' | 'cleared' | 'retention' | 'rebuilt' | 'machine' | 'machine_network' | 'gap';
type Retention = '30' | '90' | '365' | 'forever';
type Problem = 'edited' | 'broken_link' | 'missing_segment' | 'missing_tail' | 'damaged' | 'no_head';

interface Verified {
  ok: boolean;
  entries: number;
  problem: Problem | null;
  at: number | null;
}

interface Summary {
  count: number;
  since: string | null;
  tools: number;
  errors: number;
  approvals: number;
  denied: number;
  netBlocked: number;
  timedOut: number;
  egress: number;
  verified: Verified;
  notRecording: NotRecording | null;
  unread: { from: string | null; to: string | null }[];
  retention: Retention;
}

/** One entry, as `chat/storage/audit` stores it. */
interface Entry {
  seq: number;
  at: string;
  kind: Kind;
  conversation: string;
  agent?: string;
  tool: string;
  arguments: string;
  outcome: string;
  detail: string;
  millis: number;
  decider?: 'user' | 'timeout';
  /** Where an approval was decided (R6.21), and which messenger chat decided it. */
  channel?: 'app' | 'telegram' | 'terminal';
  by?: string;
  model?: { model: string; provider: string; host?: string | null; local: boolean; profile?: string; reason?: string; decision?: string };
  messages?: number;
  bytes?: number;
  artifacts?: { id: string; sha256?: string }[];
  run?: string;
  report?: string;
  since?: string;
  until?: string;
  missed?: number;
}

interface GrantRow {
  id: string;
  conversation: string;
  title: string;
  tool: string;
  agent?: string | null;
  /** The folder that the chat may change. */
  folder?: string | null;
  at: string;
}

const KIND_ICON: Record<Kind, string> = {
  tool: 'tool',
  approval: 'shield',
  route: 'sparkle',
  egress: 'globe',
  grant: 'key',
  revoke: 'key',
  agent_run: 'workflow',
  external_tool: 'terminal',
  cleared: 'trash',
  retention: 'clock',
  rebuilt: 'reset',
  machine: 'monitor',
  machine_network: 'globe',
  gap: 'shield',
};

const KIND_LABEL: Record<Kind, string> = {
  tool: 'Tool call',
  approval: 'Approval',
  route: 'Model',
  egress: 'Sent to the cloud',
  grant: '“Always allow” given',
  revoke: '“Always allow” revoked',
  agent_run: 'Agent run',
  external_tool: 'External agent’s tool',
  cleared: 'Log cleared',
  retention: 'Old entries removed',
  rebuilt: 'Index rebuilt',
  machine: 'In the agent’s machine',
  machine_network: 'Agent machine’s network',
  gap: 'Not recorded',
};

const OUTCOME_LABEL: Record<string, string> = {
  ok: 'Done',
  error: 'Failed',
  approved: 'Approved',
  approved_always: 'Always allowed',
  denied: 'Declined',
  timed_out: 'No answer in time',
  sent: 'Sent',
  granted: 'Given',
  revoked: 'Revoked',
  started: 'Started',
  done: 'Finished',
  failed: 'Failed',
  cleared: 'Cleared',
  pruned: 'Removed',
  rebuilt: 'Rebuilt',
  missed: 'Missed',
};

const PROBLEM_TEXT: Record<Problem, string> = {
  edited: 'An entry was changed after it was written.',
  broken_link: 'An entry is missing or out of place.',
  missing_segment: 'A file of entries is missing.',
  missing_tail: 'The newest entries are missing.',
  damaged: 'Part of the log cannot be read.',
  no_head: 'The log’s index is missing.',
};

const warning = (text: string, ...rest: (Node | null)[]) => h('p', { class: 'activity-chain bad', role: 'alert' }, icon('shield', 14), h('span', {}, text), ...rest);

/**
 * What the log's state is: whether it records, what cannot be read and whether the chain verifies.
 * "Intact" speaks only of entries that are there, and only `always` asks for it.
 */
function stateLines(s: Summary, always: boolean): (HTMLElement | null)[] {
  const v = s.verified;
  // A part that cannot be read is already named by its days.
  const named = v.problem === 'damaged' && s.unread.length > 0;
  const chain = !v.ok
    ? named
      ? null
      : warning(PROBLEM_TEXT[v.problem ?? 'damaged'], v.at === null ? null : h('span', { class: 'no-translate' }, ` #${v.at}`))
    : always && v.entries > 0
      ? h(
          'p',
          { class: 'activity-chain ok' },
          icon('check', 14),
          s.notRecording
            ? plural(v.entries, { one: 'The {0} entry that is there is unchanged.', other: 'The {0} entries that are there are unchanged.' })
            : plural(v.entries, { one: 'Intact: {0} entry checked, none changed or missing.', other: 'Intact: {0} entries checked, none changed or missing.' })
        )
      : null;
  return [s.notRecording ? warning(NOT_RECORDING[s.notRecording]) : null, ...s.unread.map((u) => warning(holeSentence(u.from, u.to))), chain];
}

const clearLog = async () => {
  if (!(await confirmDialog('Clear the activity log?', 'Every recorded entry and page read is removed from this computer. One entry stays, saying the log was cleared and when.', 'Clear'))) return false;
  await call('chat_clear_audit').catch(shown);
  return true;
};

/** The state above a list; a damaged log can be cleared from here, then `again` redraws. */
function statusOf(status: HTMLElement, always: boolean, again: () => void): void {
  void invoke<Summary>('chat_audit_summary').then(
    (s) =>
      clear(
        status,
        ...stateLines(s, always),
        s.notRecording === 'damaged'
          ? button({
              variant: 'secondary',
              label: 'Clear',
              onClick: () =>
                void clearLog().then((done) => {
                  if (!done) return;
                  statusOf(status, always, again);
                  again();
                }),
            })
          : null
      ),
    (e) => clear(status, h('p', { class: 'error-text' }, String(e)))
  );
}

const exportLog = (format: 'jsonl' | 'csv') => async () => {
  await call<boolean>('chat_export_audit', { format, days: null }).then((ok) => {
    if (ok) toast('Activity log saved.');
  }, shown);
};

/** The card: what was recorded, whether it is intact, and the way in. */
export function activityLogCard(): HTMLElement {
  const advanced = showAdvanced.get();
  const summary = h('div', {}, h('p', { class: 'muted' }, 'Loading…'));
  const load = () =>
    void invoke<Summary>('chat_audit_summary')
      .then((s) => {
        clear(
          summary,
          !advanced
            ? null
            : s.count
              ? h(
                  'p',
                  { class: 'muted' },
                  `${s.count} entries since ${shortDate(s.since!)}: ${s.tools} tool calls (${s.errors} failed), ${s.approvals} approvals (${s.denied} declined, ${s.timedOut} unanswered) and ${s.egress} requests sent to the cloud.`
                )
              : s.notRecording
                ? null
                : h('p', { class: 'muted' }, 'Nothing yet. What the assistant does is recorded here as it happens.'),
          advanced && s.netBlocked ? h('p', { class: 'muted' }, `Agent machines’ network: ${s.netBlocked} requests blocked.`) : null,
          ...stateLines(s, advanced)
        );
      })
      .catch((e) => clear(summary, h('p', { class: 'error-text' }, String(e))));
  const clearBtn = button({
    variant: 'secondary',
    label: 'Clear',
    onClick: async () => {
      if (await clearLog()) load();
    },
  });
  load();
  return card(
    h('h3', {}, 'Activity log'),
    h(
      'p',
      { class: 'muted' },
      advanced
        ? 'What the assistant did: every tool it used, every approval, the model of each answer, what was sent to a model in the cloud (who received it and how much, never the content), agent runs and “Always allow” changes. Kept on this computer and always encrypted; secrets are masked, and after a chat reads something confidential only ids and fingerprints are kept. Each entry is linked to the one before it, so a change or a gap shows. Someone with your keychain could still rewrite it all.'
        : 'What was sent from this computer, who received it and when. Kept only on this computer, encrypted.'
    ),
    summary,
    h(
      'div',
      { class: 'card-actions' },
      button({ variant: 'primary', icon: 'list', label: 'View', onClick: () => void openActivityLog().then(load) }),
      advanced ? button({ variant: 'secondary', icon: 'download', label: 'Export JSON Lines', onClick: exportLog('jsonl') }) : null,
      advanced ? button({ variant: 'secondary', icon: 'download', label: 'Export CSV', onClick: exportLog('csv') }) : null,
      clearBtn
    )
  );
}

/** A chat's title, or its id when it is gone; mini apps and interfaces keep their scope. */
function chatName(id: string): string {
  if (!id) return '';
  return state.conversations.find((c) => c.id === id)?.title || id;
}

/** What one entry says, in a line of the user's or the model's text. */
function what(e: Entry): string {
  switch (e.kind) {
    case 'egress':
      return [e.model?.model, e.model?.host, e.tool, e.model ? '' : e.arguments, e.bytes !== undefined ? fileSize(e.bytes) : '', ...(e.artifacts ?? []).map((a) => a.id)].filter(Boolean).join(' · ');
    case 'route':
      return [e.model?.model, e.model?.profile, e.model?.reason].filter(Boolean).join(' · ');
    case 'machine_network':
      // The status and reason are the row's detail line.
      return [e.tool, e.arguments, e.bytes ? fileSize(e.bytes) : ''].filter(Boolean).join(' · ');
    case 'cleared':
    case 'retention':
    case 'rebuilt':
      return e.detail;
    default:
      return [e.tool, e.arguments].filter(Boolean).join(' — ');
  }
}

/** The translated part of a model entry: where it ran, and how many messages left. */
function note(e: Entry): HTMLElement | null {
  if (e.kind === 'gap') return h('div', { class: 'small' }, gapSentence(e.since, e.until ?? e.at, e.missed));
  if (e.kind === 'route') return h('div', { class: 'muted small' }, e.model?.local ? 'On this computer' : 'Outside this computer');
  if (e.kind === 'egress' && e.messages !== undefined) return h('div', { class: 'muted small' }, plural(e.messages, { one: '{0} message sent, no content kept', other: '{0} messages sent, no content kept' }));
  return null;
}

function entryRow(e: Entry): HTMLElement {
  const chat = chatName(e.conversation);
  return h(
    'div',
    { class: `activity-row kind-${e.kind}` },
    h('span', { class: 'activity-icon', title: KIND_LABEL[e.kind] }, icon(KIND_ICON[e.kind] ?? 'dot', 15)),
    h(
      'div',
      { class: 'grow activity-main' },
      h('div', { class: 'activity-head' }, h('strong', {}, KIND_LABEL[e.kind]), h('span', { class: `activity-outcome outcome-${e.outcome}` }, OUTCOME_LABEL[e.outcome] ?? e.outcome)),
      h('div', { class: 'activity-what mono small no-translate' }, what(e)),
      note(e),
      e.detail && !['cleared', 'retention', 'rebuilt'].includes(e.kind) ? h('div', { class: 'muted small no-translate activity-detail' }, e.detail) : null,
      h(
        'div',
        { class: 'muted small activity-meta' },
        h('span', {}, dateTime(e.at)),
        chat ? h('span', { class: 'no-translate' }, chat) : null,
        e.channel === 'telegram' ? h('span', { title: e.by ?? '' }, 'From Telegram') : null,
        e.channel === 'terminal' ? h('span', {}, 'In the terminal') : null,
        e.agent ? h('span', { class: 'no-translate' }, e.agent) : null,
        h('span', { class: 'no-translate' }, `#${e.seq}`)
      )
    )
  );
}

/** The "Registo de atividade" dialog: newest first, with filters and the chain's state. */
export function openActivityLog(): Promise<void> {
  return showAdvanced.get() ? openEveryEntry() : openLines();
}

/** What was sent and done, in everyday words. */
function openLines(): Promise<void> {
  return modal((close) => {
    const { list, more, reload } = activityLines();
    const status = h('div', {});
    statusOf(status, false, reload);
    return h(
      'div',
      { class: 'dialog-small wide activity-dialog' },
      modalHeader('Activity log', close, { flush: true }),
      status,
      list,
      h('p', { class: 'muted small' }, 'Programs and commands you allow can use the network on their own, and this list does not see what they send. “Show advanced options” in Settings shows every entry.'),
      h('div', { class: 'dialog-actions' }, more, button({ variant: 'primary', label: 'Done', onClick: close }))
    );
  }, true);
}

/** Every entry as recorded, with filters: advanced options. */
function openEveryEntry(): Promise<void> {
  return modal((close) => {
    const list = h('div', { class: 'activity-list' });
    const status = h('div', {});
    const kind = h(
      'select',
      { class: 'input select-sm', 'aria-label': 'Show' },
      h('option', { value: 'all' }, 'Everything'),
      h('option', { value: 'cloud' }, 'Sent to the cloud'),
      h('option', { value: 'approvals' }, 'Approvals'),
      h('option', { value: 'network' }, 'Agent machines’ network')
    ) as HTMLSelectElement;
    const chats = h(
      'select',
      { class: 'input select-sm', 'aria-label': 'Chat or agent' },
      h('option', { value: '' }, 'All chats and agents'),
      // Names people and models gave stay as written.
      ...state.agents.map((a) => h('option', { value: a.name, class: 'no-translate' }, a.name)),
      ...state.conversations.slice(0, 200).map((c) => h('option', { value: c.id, class: 'no-translate' }, c.title || c.id))
    ) as HTMLSelectElement;
    const tool = h('input', { class: 'input select-sm', type: 'search', placeholder: 'Tool', 'aria-label': 'Tool' }) as HTMLInputElement;
    let oldest: number | null = null;
    const more = button({ variant: 'secondary', label: 'Show more', onClick: () => void load(true) });
    const load = async (append = false) => {
      if (!append) oldest = null;
      try {
        const entries = await invoke<Entry[]>('chat_audit_view', {
          kind: kind.value,
          chat: chats.value || null,
          tool: tool.value.trim() || null,
          before: append ? oldest : null,
        });
        if (!append) clear(list);
        if (!append && !entries.length) list.append(h('p', { class: 'muted' }, 'No entries match.'));
        list.append(...entries.map(entryRow));
        oldest = entries[entries.length - 1]?.seq ?? oldest;
        more.hidden = entries.length < 500;
      } catch (e) {
        clear(list, h('p', { class: 'error-text' }, String(e)));
      }
    };
    for (const control of [kind, chats]) control.addEventListener('change', () => void load());
    let typing: number | undefined;
    tool.addEventListener('input', () => {
      window.clearTimeout(typing);
      typing = window.setTimeout(() => void load(), 250);
    });
    statusOf(status, true, () => void load());
    void load();
    return h(
      'div',
      { class: 'dialog-small wide activity-dialog' },
      modalHeader('Activity log', close, { flush: true }),
      status,
      h('div', { class: 'activity-filters' }, kind, chats, tool),
      list,
      h('div', { class: 'dialog-actions' }, more, button({ variant: 'secondary', icon: 'download', label: 'Export JSON Lines', onClick: exportLog('jsonl') }), button({ variant: 'primary', label: 'Done', onClick: close }))
    );
  }, true);
}

/** How long entries are kept (advanced): 90 days unless chosen otherwise. */
function retentionRow(): Promise<HTMLElement> {
  const pick = h(
    'select',
    { class: 'input select-sm', 'aria-label': 'Keep entries for' },
    h('option', { value: '30' }, '30 days'),
    h('option', { value: '90' }, '90 days'),
    h('option', { value: '365' }, 'A year'),
    h('option', { value: 'forever' }, 'Forever')
  ) as HTMLSelectElement;
  pick.addEventListener('change', () => {
    void call<Summary>('chat_audit_summary', { retention: pick.value }).then(() => toast('Saved.'), shown);
  });
  return invoke<Summary>('chat_audit_summary').then((s) => {
    pick.value = s.retention;
    return row('Keep activity for', 'Older entries are removed a day at a time, and the log says so. What is left still verifies.', pick);
  });
}

/** A grant's plain name (`grantLabel`), with its connection when it is not one of the app's own. */
function grantName(tool: string): HTMLElement {
  const label = grantLabel(tool);
  return h('strong', {}, label.name, label.connection ? h('span', { class: 'muted' }, ' · ', label.connection) : null);
}

/** "Always allow" in chats: each grant with its chat, and a way to take it back. */
function grantsCard(): HTMLElement {
  const list = h('div', { class: 'hook-list' });
  const render = (grants: GrantRow[]) =>
    clear(
      list,
      grants.length
        ? grants.map((g) =>
            h(
              'div',
              { class: 'hook-row' },
              icon('key', 16),
              h(
                'div',
                { class: 'grow' },
                grantName(g.tool),
                h('small', { class: 'muted no-translate activity-grant-line' }, [g.title || g.conversation, g.agent].filter(Boolean).join(' · ')),
                g.folder ? h('small', { class: 'muted no-translate activity-grant-line' }, g.folder) : null,
                h('small', { class: 'muted activity-grant-line' }, dateTime(g.at))
              ),
              button({
                variant: 'secondary',
                label: 'Revoke',
                onClick: async () => {
                  try {
                    render(await call<GrantRow[]>('chat_grants', { revoke: g.id }));
                    toast('It asks again in that chat.');
                    void composer.loadGrants();
                  } catch {
                    // Already shown.
                  }
                },
              })
            )
          )
        : h('p', { class: 'muted' }, 'None. When you choose “Always allow” on a card, it is listed here until you revoke it.')
    );
  void invoke<GrantRow[]>('chat_grants').then(render, (e) => clear(list, h('p', { class: 'error-text' }, String(e))));
  return card(
    h('h3', {}, 'Allowed in chats'),
    h('p', { class: 'muted' }, 'Tools you let run without asking in one chat, with “Always allow”. Each holds until you revoke it. A call that deletes, sends or pays still asks. Tools allowed everywhere are under Connections.'),
    list
  );
}

/** The cards of this module, by the schema's setting id (see `cards.ts`). */
export const activityLogCards = {
  'activity-log': async () => {
    const log = activityLogCard();
    log.querySelector('.card-actions')?.before(await retentionRow());
    return log;
  },
  'allowed-in-chats': grantsCard,
  'activity-log-retention': { within: 'activity-log' },
} satisfies Cards;
