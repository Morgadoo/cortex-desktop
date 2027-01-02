/**
 * The window "Usage and context": how full a chat is, what it cost, and what its next message
 * carries. It opens at once and fills in; what cannot be read can be tried again.
 */
import { api, type UsageTotals } from '../core/api';
import type { ContextBreakdown } from '../core/generated/ipc';
import { formatNumber, money, wholeShare } from '../core/locale';
import { plural } from '../core/plural';
import { showAdvanced } from '../core/prefs';
import { navigate, state } from '../core/state';
import { openSettings } from '../settings/index';
import { failureCard } from '../ui/failure';
import { clear, h } from '../ui/h';
import { skeleton } from '../ui/loader';
import { modal } from '../ui/overlay';
import { partsBar } from '../ui/parts-bar';
import { button, card, emptyState, modalHeader } from '../ui/ui';
import { externalModel, usageParts } from './task-agent';
import { chatUsage, contextGroups, fullness } from './usage';

const line = (text: string) => h('p', { class: 'muted' }, text);
/** The answer of a card, large: a number, or words where there is none. */
const figure = (text: string, number: boolean, action: HTMLElement | null = null) => h('div', { class: `context-value${number ? '' : ' words'}` }, h('span', { class: number ? 'no-translate' : '' }, text), action);

export function showContext(id: string): Promise<void> {
  return modal((close) => {
    const body = h('div', { class: 'context-body' });
    const head = modalHeader('Usage and context', close, { flush: true });
    const load = async () => {
      body.setAttribute('aria-busy', 'true');
      clear(body, skeleton({ lines: 6 }));
      try {
        const [view, usage] = await Promise.all([api.contextBreakdown(id), state.usage.get(id)?.usage ?? api.conversation(id).then((c) => c.usage)]);
        clear(body, drawn(id, view, usage, close));
      } catch (error) {
        // The button goes with its card; the keyboard stays in the window.
        const again = () => (head.querySelector('button')?.focus(), void load());
        // The engine's words name files: they go under Details.
        clear(body, failureCard({ what: 'The numbers of this chat could not be read', next: 'Nothing in the chat changed. Try again.' }, `\n[said:cortex]\n${error}`, again));
      }
      body.removeAttribute('aria-busy');
    };
    void load();
    return h('div', { class: 'dialog-small wide context-view' }, head, body);
  });
}

function drawn(id: string, view: ContextBreakdown, usage: UsageTotals, close: () => void): HTMLElement[] {
  const chat = state.conversations.find((c) => c.id === id);
  const outside = Boolean(externalModel(chat?.model ?? null));
  const { used } = fullness(view);
  if (!used && !outside) return [emptyState('chat', 'Nothing sent yet', 'After the first reply, this says how full the chat is and what it cost.')];
  const leave = (go: () => void) => () => (close(), go());
  const fresh = leave(() => navigate({ kind: 'home', projectId: chat?.projectId ?? null }));
  const prices = leave(() => void openSettings('model', 'model-prices'));
  const full = outside ? card(h('h3', {}, 'How full this chat is'), figure('Not known', false), line('Another program answers in this chat, and keeps its own count.')) : howFull(view, fresh);
  const answers = h('div', { class: 'context-answers' }, full, cost(id, usage, outside, prices));
  return outside ? [answers] : [answers, carries(view, used)];
}

function howFull(view: ContextBreakdown, fresh: () => void): HTMLElement {
  const { used, share, estimated, next } = fullness(view);
  const past = view.summarizesPast === null ? null : view.summarizesPast / view.window;
  const mark = wholeShare(past ?? 0);
  const room =
    past === null ? 'A model can only read so much at once. When a chat gets long, Cortex sums up its older part.' : `A model can only read so much at once. At ${mark}, the line on the bar, Cortex sums up the older part of the chat.`;
  const says = {
    room: view.windowKnown || past === null ? room : `At ${mark} of that, Cortex sums up the older part of the chat.`,
    summary: `This chat is past ${mark} of what the model can read at once, so Cortex sums up its older part before it answers your next message. The latest messages stay as they are.`,
    stuck: 'This chat is quite full, and your next message does not make Cortex sum up its older part. If a reply fails for lack of room, start a new chat.',
  }[next];
  const bar = h(
    'div',
    { class: `context-fill ${next}` },
    h('div', { role: 'meter', 'aria-label': 'How full this chat is', 'aria-valuemin': '0', 'aria-valuemax': '100', 'aria-valuenow': String(Math.round(share * 100)) }, h('span', { style: { width: `${share * 100}%` } })),
    past === null ? null : h('i', { role: 'img', title: `The older part is summed up from here: ${mark}`, 'aria-label': `The older part is summed up from here: ${mark}`, style: { 'inset-inline-start': `${past * 100}%` } })
  );
  return card(
    h('h3', {}, 'How full this chat is'),
    view.windowKnown ? figure(wholeShare(share), true) : figure(`${formatNumber(used)} tokens`, false),
    view.windowKnown ? bar : h('p', {}, `Cortex does not know how much this model can read at once, so it assumes ${formatNumber(view.window)} tokens.`),
    h('p', {}, says),
    view.windowKnown ? line(`${formatNumber(used)} of ${formatNumber(view.window)} tokens`) : null,
    estimated ? line('This is an estimate until the next reply.') : null,
    next === 'summary' ? line('For another subject, a new chat starts empty.') : null,
    next === 'room' ? null : button({ label: 'New chat', icon: 'plus', onClick: fresh })
  );
}

function cost(id: string, usage: UsageTotals, outside: boolean, prices: () => void): HTMLElement {
  const title = h('h3', {}, 'What this chat cost');
  const total = chatUsage(usage);
  if (outside && !total.tokens) {
    const reported = state.codeTasks.find((t) => t.conversations.includes(id))?.agentUsage;
    if (!reported?.runs) return card(title, figure('Not known', false), line('The program reported no cost.'));
    const [price, ...rest] = usageParts(reported);
    return card(title, reported.costs.length ? figure(price!, true) : figure('Not known', false), line('What the program reported for the whole task.'), ...rest.map(line));
  }
  return card(
    title,
    total.unknown ? figure('Price not known', false, button({ label: 'Set price', onClick: prices })) : figure(total.cost ?? money(0), true),
    total.unknown ? h('p', {}, 'Until you set one, a budget counts a high estimate.') : total.cost ? h('p', {}, 'Each message sends again what the chat holds, so in a long chat a message usually costs more.') : null,
    line(`${formatNumber(usage.inputTokens)} tokens read, ${formatNumber(usage.outputTokens)} written`),
    total.broken ? line('A reply broke off before its service said what it used, so its cost is an estimate.') : null
  );
}

function carries(view: ContextBreakdown, used: number): HTMLElement {
  const advanced = showAdvanced.get();
  const amount = (tokens: number) => `${formatNumber(tokens)} tokens`;
  const groups = contextGroups(view.slices, used).map((g) => ({
    label: g.label,
    tone: g.tone,
    size: g.tokens,
    value: amount(g.tokens),
    // A group that is one part of the same name has nothing to open.
    parts: g.parts.length === 1 && g.parts[0]!.label === g.label ? [] : g.parts.map((p) => ({ label: p.label, size: p.tokens, value: amount(p.tokens), name: advanced ? p.name : null })),
  }));
  return h(
    'section',
    { class: 'context-carries' },
    h('h3', {}, 'What the next message carries'),
    line('Sent with what you write, each time. The parts are estimates.'),
    partsBar(groups),
    view.summarizedMessages ? line(plural(view.summarizedMessages, { one: '{0} earlier message goes as a summary.', other: '{0} earlier messages go as a summary.' })) : null,
    view.clearedResults ? line(plural(view.clearedResults, { one: '{0} older result is shortened. Cortex looks again if it needs it.', other: '{0} older results are shortened. Cortex looks again if it needs them.' })) : null
  );
}
