import { toolLabel } from '../chat/tool-labels';
import { invoke } from '../core/call';
import { compactCount } from '../core/format';
import { dateTime, formatNumber, formatWhen, money, shortDate } from '../core/locale';
import { modelName } from '../core/models';
import { activity } from '../ui/activity';
import { clear, h } from '../ui/h';
import { partsBar } from '../ui/parts-bar';
import { button, card, emptyState, pageHeader, segmented } from '../ui/ui';

type Amount = number | null;
type Step = { at: number; model: boolean; name: string; ms: Amount; first: Amount; wait: Amount; failure: string; status: string | null };
type Request = { at: number; ms: Amount; steps: Step[]; chat: { title?: string; private?: boolean }; external: boolean; failed: boolean; tokens: Amount; cost: Amount };
type Line = { name: string; chats: number; tokens: number; cost: number };
type Report = {
  requests: Request[];
  parts: number[];
  total: number;
  measured: number;
  cost: Amount;
  unknown: number;
  legacy: boolean;
  since: Amount;
  tools: [string, number, Amount, Amount, number, number][];
  models: { name: string; replies: number; first: Amount; timed: number; tokens: Amount; counted: number; cost: Amount; unknown: number }[];
  failures: [boolean, string, string, number][];
};
const unknown = 'Not known';
const heading = (s: string) => h('h2', {}, s);
const note = (s: string) => h('span', { class: 'muted' }, s);
const written = (s: string) => h('bdi', { class: 'no-translate', dir: 'auto' }, s);
const line = (...nodes: HTMLElement[]) => h('div', { class: 'measure-line' }, nodes);
const price = (n: Amount) => (n === null ? unknown : money(n));
const count = (n: Amount) => (n === null ? unknown : compactCount(n));
const label = (model: boolean, id: string) => (!id ? unknown : model ? written(modelName(id)) : toolLabel(id).action);
const reasons: Record<string, string> = { busy: 'The service was busy', timeout: 'Took too long', unreachable: 'Could not be reached', broke_off: 'The reply broke off', invalid: 'Invalid input', unavailable: 'Unavailable' };
const reason = (k: string) => reasons[k] ?? 'Did not work';

function duration(ms: Amount) {
  if (ms === null) return unknown;
  if (ms < 1000) return `${formatNumber(ms)} ms`;
  const s = Math.floor(ms / 1000);
  if (s < 60) return `${formatNumber(ms / 1000, 1)} s`;
  if (s < 3600) return `${Math.floor(s / 60)} min ${s % 60} s`;
  return `${Math.floor(s / 3600)} h ${Math.floor(s / 60) % 60} min`;
}

function table(name: string, cols: string[], rows: (string | HTMLElement)[][]) {
  const row = ([title, ...values]: (string | HTMLElement)[]) =>
    h(
      'tr',
      {},
      h('th', { scope: 'row' }, title),
      values.map((v, i) => h('td', {}, h('span', {}, cols[i]), v))
    );
  const headers = cols.map((c) => h('th', { scope: 'col' }, c));
  const head = h('thead', {}, h('tr', {}, h('th'), headers));
  return card(heading(name), rows.length ? h('table', { class: 'data-table' }, head, h('tbody', {}, rows.map(row))) : note('Nothing recorded.'));
}

function step(s: Step) {
  const extra = s.failure ? reason(s.failure) : s.status === 'stopped' ? 'Stopped' : s.status === 'not_run' ? 'Did not run' : '';
  const detail = s.model ? 'First output' : 'Waiting for you';
  return line(
    note(formatWhen(s.at, { timeStyle: 'medium' })),
    h('span', {}, label(s.model, s.name)),
    h('span', {}, duration(s.ms)),
    h('span', { class: 'muted' }, h('span', {}, extra), extra && ' · ', h('span', {}, detail), ': ', h('span', {}, duration(s.model ? s.first : s.wait)))
  );
}

function request(r: Request) {
  const title = r.chat.title ? written(r.chat.title) : r.chat.private ? 'A confidential chat' : 'Chat unavailable';
  const summary = h('summary', {}, note(dateTime(r.at)), h('strong', {}, title), r.failed && note('Failed'), h('span', {}, duration(r.ms)), r.steps.length ? note(`Steps: ${r.steps.length}`) : note(unknown));
  const body = h('div', { class: 'measure-steps' });
  const el = h('details', {}, summary, body);
  el.ontoggle = () => {
    if (!el.open || body.childElementCount) return;
    if (r.external) body.append(line(note('External agent'), note('Tokens'), note(count(r.tokens)), note('Cost'), note(price(r.cost))));
    else if (!r.steps.length) body.append(note('No steps recorded.'));
    else body.append(note('Completed at'), ...r.steps.map(step));
  };
  return el;
}

function requests(rows: Request[]) {
  const list = h('div', { class: 'measure-requests' });
  let start = 0;
  const more = button({ label: 'Show more', onClick: () => append(true) });
  function append(focus: boolean) {
    const batch = rows.slice(start, start + 40).map(request);
    list.append(...batch);
    start += batch.length;
    more.hidden = start >= rows.length;
    if (focus) batch[0]?.querySelector('summary')?.focus();
  }
  append(false);
  return card(heading('Requests'), list, more);
}

function show(r: Report) {
  if (!r.requests.length) return [emptyState('clock', 'No requests yet', 'Send a message to see its times here.')];
  const names = ['The model', 'Tools', 'Waiting for you', 'Waiting for the service', 'Other'];
  const bar = r.total ? partsBar(r.parts.map((size, i) => ({ size, label: names[i]!, value: duration(size), tone: [2, 1, 3, 4, 6][i]! })).filter((p) => p.size)) : null;
  const total = line(heading('Where the time went'), note(duration(r.measured ? r.total : null)), note(`Requests measured: ${r.measured}/${r.requests.length}`));
  const coverage = r.legacy && r.since ? `Separate times since ${shortDate(r.since)}.` : 'Separate times are missing for some requests.';
  const time = card(total, bar, r.measured < r.requests.length ? note(coverage) : null);
  const cost = card(line(heading('Cost'), h('strong', {}, price(r.cost)), note(`Replies without a known price: ${r.unknown}`)));
  const known = (value: string, n: number, total: number) => (n && n < total ? h('div', {}, h('span', {}, value), h('small', {}, ` (${n}/${total})`)) : value);
  const tools = table(
    'Tools',
    ['Used', 'Median', 'Slowest', 'Failed'],
    r.tools.map(([id, n, median, max, failed, timed]) => [label(false, id), formatNumber(n), known(duration(median), timed, n), known(duration(max), timed, n), formatNumber(failed)])
  );
  const models = table(
    'Models',
    ['Replies', 'Tokens', 'Cost', 'Median to first output'],
    r.models.map((m) => [label(true, m.name), formatNumber(m.replies), known(count(m.tokens), m.counted, m.replies), known(price(m.cost), m.replies - m.unknown, m.replies), known(duration(m.first), m.timed, m.replies)])
  );
  const failures = r.failures.map(([model, id, k, n]) => line(h('span', {}, label(model, id)), note(reason(k)), h('strong', {}, `× ${formatNumber(n)}`)));
  return [time, cost, h('div', { class: 'measure-pair' }, tools, models), card(heading('What failed'), ...(failures.length ? failures : [note('No failures recorded.')])), requests(r.requests)];
}

function monthly(month: Line[][]) {
  const tables = month.map((rows, i) =>
    table(
      i ? 'By agent' : 'By model',
      ['Chats', 'Tokens', 'Cost'],
      rows.map((l) => [l.name === 'Without an agent' ? l.name : written(l.name), formatNumber(l.chats), count(l.tokens), price(l.cost || null)])
    )
  );
  return h('details', { class: 'card' }, h('summary', {}, h('strong', {}, 'Chats active this month'), note('By model and by agent')), note('Includes earlier spending in these chats.'), h('div', { class: 'measure-pair' }, tables));
}

export function performancePage() {
  const body = h('div', { class: 'measure-body', 'aria-live': 'polite' });
  let revision = 0;
  async function load(value: string) {
    const current = ++revision;
    clear(body, activity('loading'));
    try {
      const { report, month } = await invoke<{ report: Report; month: Line[][] }>('chat_usage_breakdown', { days: Number(value) });
      if (current === revision) clear(body, ...show(report), monthly(month));
    } catch (e) {
      if (current === revision) clear(body, emptyState('clock', e === 'locked' ? 'Your data is locked' : 'Could not read the measurements', 'Nothing was deleted.', button({ label: 'Try again', onClick: () => void load(value) })));
    }
  }
  const period = segmented(
    [
      { value: '7', label: '7 days' },
      { value: '30', label: '30 days' },
    ],
    '7',
    (v) => void load(v),
    { label: 'Period' }
  );
  const el = h('div', { class: 'page performance' }, pageHeader('Performance', 'Measured on this computer. This page sends nothing.', period), body);
  void load('7');
  return { el, key: 'page:performance', update() {} };
}
