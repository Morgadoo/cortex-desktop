/**
 * A reply while it streams: its parts so far, the working indicator, and an error to copy. The
 * view is patched frame by frame, not rebuilt: a part keeps its element while what it shows is
 * unchanged, and streaming text is paced and converts again only its changed Markdown blocks
 * (stream-text.ts).
 */
import type { Part } from '../core/api';
import { api } from '../core/api';
import { h } from '../ui/h';
import { icon } from '../ui/icons';
import { button } from '../ui/ui';
import { activityLine } from '../ui/activity';
import { toast } from '../ui/overlay';
import { approvalNow, changed, state, type LiveTurn } from '../core/state';
import { plural } from '../core/plural';
import { asksNow, awaitsApproval, pendingLabel } from './tool-labels';
import { seconds, thoughtTitle } from './said-before';
import { renderGroup, renderStandalone, segmentParts } from './transcript';
import { hidesStep, lastShown } from './simple-mode';
import { showAdvanced } from '../core/prefs';
import { planKey } from './plan-state';
import { LiveThinking, updateThinkingText } from './live-thinking';
import { RetryNotice } from './retry-notice';
import { partKey } from './stream-blocks';
import { sourceSites } from './source-sites';
import { StreamText } from './stream-text';
import { keepRuns } from './snippet-runs';
import { stepTool } from '../canvas/canvas-state';
import { steersWaiting } from './queue';
import { renderOpening } from './trial-view';
import { invoke, reported, shown } from '../core/call';
import { isPrivateRefusal } from './route-reason';
import { privateCard } from './private-card';
import { failedCard } from './error-card';
import { anotherModelButton } from './another-model';
import { continuesFirst, offersAnotherModel } from './recovery-models';

/** One drawn segment of the reply: a text part, a standalone part or a group of steps. */
interface Slot {
  key: string;
  node: HTMLElement;
  text?: StreamText;
  thinking?: LiveThinking;
}

/** What the status line under the parts says, as data, so it is redrawn only when that changes. */
function statusOf(live: LiveTurn): { kind: 'compacting' | 'saving' | 'question' | 'retrying' | 'pending' | 'busy'; text: string; hint: string; pieces?: string[]; counted?: boolean } | null {
  if (live.ended) return null;
  if (live.compacting) return { kind: 'compacting', text: 'Summarizing earlier messages to make room', hint: '' };
  if (live.savingPoint && !live.error) return { kind: 'saving', text: 'Saving a restore point', hint: '' };
  // A sign-in that an agent program asks for has no step of its own.
  if (live.question) return asksNow(live.parts[live.parts.length - 1]) ? null : { kind: 'question', text: 'Waiting for your answer', hint: '' };
  // The words are the notice's own (retry-notice.ts), and so is what the person can do.
  if (live.retry && !live.error) return { kind: 'retrying', text: live.retry.since ? 'long' : 'short', hint: '' };
  // The model is writing a call, unless it is one the transcript leaves out.
  const preparing = !!live.pending && hidesStep(live.pending, showAdvanced.get());
  if (live.pending && !preparing) {
    const { connector, action, counted } = pendingLabel(live.pending, live.written);
    // In pieces, so the interface translates the action on its own ("Searching the web", then "…").
    const pieces = [...(connector ? [connector, ' · '] : []), action, '…'];
    return { kind: 'pending', text: pieces.join(''), hint: '', pieces, counted };
  }
  if (live.error) return null;
  // Only routing notes so far: the first words are still awaited, in their own disclosure.
  if (awaitingWords(live)) return null;
  const at = lastShown(live.parts, showAdvanced.get());
  const last = live.parts[at]!;
  // The first wait and an active step have their own title. Show the footer only between steps, and
  // while a step that is left out follows the words.
  if (last.kind === 'text' && !preparing && at === live.parts.length - 1) return null;
  if (last.kind === 'reasoning' || (last.kind === 'tool' && last.output === null)) return null;
  return { kind: 'busy', text: 'Working', hint: '' };
}

/** Nothing of the reply itself yet. A routing note says where it was sent, not that it began. */
function awaitingWords(live: LiveTurn): boolean {
  const at = lastShown(live.parts, showAdvanced.get());
  return at < 0 || live.parts.slice(0, at + 1).every((p) => p.kind === 'notice');
}

/** How much of a call is written. */
const WRITTEN = { one: '{0} line', other: '{0} lines' };

export class LiveTurnView {
  // Busy while it streams: a screen reader waits for the whole answer, not each word (D9).
  readonly el = h('div', { class: 'turn turn-assistant live', 'aria-busy': 'true' });
  private slots: Slot[] = [];
  /** How often the turn had taken words back when this last drew it. */
  private rewound = 0;
  /** How much of each part's text was on screen before this drew it. */
  private seen: number[];
  /** The turn has ended: the text drains, and `settle()` resolves once it has. */
  private ending: (() => void) | null = null;
  /** The steering notes, status line and error card after the parts, and what they showed. */
  private foot: Node[] = [];
  private footKey = '';
  /** The lines written of the call the model is writing: patched, so the line does not start its animation again. */
  private readonly written = h('span', {});
  /** The line about a model call being made again, while one is, and the timer of its count. */
  private retry: RetryNotice | null = null;
  private retryTick: ReturnType<typeof setTimeout> | null = null;

  constructor(
    private readonly conversationId: string,
    readonly turn: LiveTurn
  ) {
    // A chat returned to, or a window opened, in the middle of a reply.
    this.seen = lengths(turn.parts);
    this.rewound = turn.rewound ?? 0;
  }

  /** Brings the view up to the turn's current state, touching only what changed. */
  update() {
    const live = this.turn;
    const now = Date.now();
    const durations = live.starts.map((start, i) => (live.ends[i] ?? now) - start);
    const running = !live.error && !live.ended;
    const streaming = running && !this.ending;
    this.el.setAttribute('aria-busy', String(streaming));
    // The app's card says so where the person uses it (live-app.ts), far above the last step.
    this.el.classList.toggle('tests-app', running && live.parts.some((p) => p.kind === 'tool' && stepTool(p) === 'canvas_try'));
    let more = false;
    const key = `${this.conversationId}:live:${live.startedAt}`;
    const parts = live.parts;
    const newest = lastShown(parts, showAdvanced.get());
    const status = statusOf(live);
    const stepKey = (i: number) => {
      const p = parts[i]!;
      // The text of a thought after tool calls is patched inside its nested disclosure below.
      if (p.kind === 'reasoning' && running && i === newest) return 'reasoning';
      // Only a result can replace a pending widget. Elapsed seconds must not rebuild its controls.
      if (p.kind === 'tool' && p.name === 'show') return partKey(p, '', p.widget?.at);
      // An app being tried is shown live there, and goes on by itself (trial-view.ts).
      if (p.kind === 'tool' && running && p.output === null && stepTool(p) === 'canvas_try') return partKey(p, '');
      const name = p.kind === 'tool' ? p.name : '';
      const extra =
        name === 'delegate' && p.kind === 'tool'
          ? JSON.stringify(state.subagents.get(p.callId) ?? [])
          : name === 'update_plan'
            ? planKey(parts, i, running)
            : p.kind === 'tool' && running && p.output === null && awaitsApproval(p, state.approvals)
              ? 'asks'
              : '';
      return partKey(p, seconds(durations[i] ?? (p.kind === 'reasoning' ? p.ms : undefined)), extra);
    };
    let groups = 0;
    const segments = segmentParts(parts);
    // Reserve the next slot without inventing a part. A direct answer or tool replaces it.
    const waiting = running && (!status || status.kind === 'retrying') && awaitingWords(live);
    this.updateRetry(now);
    if (this.rewound !== (live.rewound ?? 0)) {
      // A call broke off and starts over: what is drawn only knows how to grow.
      this.rewound = live.rewound ?? 0;
      this.seen = lengths(parts);
      for (const slot of this.slots.splice(0)) slot.node.remove();
    }
    segments.forEach((segment, n) => {
      const previous = this.slots[n];
      if (segment.kind === 'part' && parts[segment.index]!.kind === 'text') {
        const id = ['text', segment.index].join(':');
        let slot = previous?.key === id ? previous : undefined;
        if (!slot) {
          const sources = () => sourceSites(live.parts);
          const text = new StreamText(() => changed({ live: this.conversationId }), this.seen[segment.index], sources);
          slot = { key: id, node: text.el, text };
          this.place(n, slot);
        }
        const part = parts[segment.index] as Extract<Part, { kind: 'text' }>;
        more = slot.text!.update(part.text, streaming && segment.index === parts.length - 1) || more;
        return;
      }
      if (segment.kind === 'group') {
        const index = groups++;
        const last = segment.indices[segment.indices.length - 1]!;
        const part = parts[last]!;
        const tail = running && last === newest;
        if (segment.indices.length === 1 && part.kind === 'reasoning') {
          this.thinkingAt(n).update(part.text, live.starts[last] ?? now, tail ? undefined : thoughtTitle(durations[last] ?? part.ms));
          return;
        }
        const id = ['group', index, running, tail, ...segment.indices.map(stepKey)].join(':');
        if (previous?.key !== id) this.place(n, { key: id, node: renderGroup(parts, segment.indices, running, key, index, durations) });
        else if (tail && part.kind === 'reasoning') {
          const body = previous.node.querySelector<HTMLElement>('.timeline > .step:last-child .reasoning-text');
          if (body) updateThinkingText(body, part.text);
        }
        return;
      }
      const id = ['part', segment.index, running, stepKey(segment.index)].join(':');
      if (previous?.key === id) return;
      const slot = { key: id, node: renderStandalone(parts[segment.index]!, running, this.conversationId) };
      // A routing note that arrives during the wait goes above it: the open disclosure stays put.
      if (previous?.thinking && parts[segment.index]!.kind === 'notice') {
        this.el.insertBefore(slot.node, previous.node);
        this.slots.splice(n, 0, slot);
      } else this.place(n, slot);
    });
    if (waiting) this.thinkingAt(segments.length).interrupt(this.retry?.el ?? null);
    for (const gone of this.slots.splice(segments.length + (waiting ? 1 : 0))) gone.node.remove();
    this.updateFoot(status, waiting);
    keepRuns(this.el, { chat: this.conversationId, id: key, from: live.from ?? -1 });
    // Text still to reveal: the next frame goes on with it (the pacer, stream-text.ts).
    if (more) changed({ live: this.conversationId });
    else if (this.ending) {
      this.ending();
      this.ending = null;
    }
  }

  /**
   * The turn ended: what the pacer holds back shows in about 120 ms, then this resolves, and the
   * saved answer takes the live one's place. At most half a second, whatever happens.
   */
  settle(): Promise<void> {
    return new Promise((resolve) => {
      const done = () => resolve();
      this.ending = done;
      setTimeout(done, 500);
      changed({ live: this.conversationId });
    });
  }

  /** Puts `slot` at position `n`, replacing what was there. */
  private place(n: number, slot: Slot) {
    const previous = this.slots[n];
    if (previous) previous.node.replaceWith(slot.node);
    else this.el.insertBefore(slot.node, this.foot[0] ?? null);
    this.slots[n] = slot;
  }

  /** Parts only append, so the thought at a position is always the same one. */
  private thinkingAt(n: number): LiveThinking {
    const previous = this.slots[n];
    if (previous?.thinking) return previous.thinking;
    const thinking = new LiveThinking(this.turn.startedAt);
    this.place(n, { key: 'thinking', node: thinking.el, thinking });
    return thinking;
  }

  /** The notice of a retry, kept while it lasts; its count is patched each second. */
  private updateRetry(now: number) {
    const { retry, startedAt } = this.turn;
    if (this.retryTick) clearTimeout(this.retryTick);
    this.retryTick = null;
    if (!retry) {
      this.retry = null;
      return;
    }
    const long = !!retry.since;
    if (this.retry?.long !== long) this.retry = new RetryNotice(long, startedAt, this.conversationId);
    const next = this.retry.update(retry, now);
    if (next) this.retryTick = setTimeout(() => changed({ live: this.conversationId }), next);
  }

  private updateFoot(status: ReturnType<typeof statusOf>, waiting: boolean) {
    const live = this.turn;
    const waitingSteers = steersWaiting(this.conversationId);
    if (status?.counted) {
      const lines = String(live.written);
      if (this.written.dataset.lines !== lines) {
        this.written.dataset.lines = lines;
        this.written.textContent = plural(live.written, WRITTEN);
      }
    }
    const footKey = JSON.stringify([live.steers.length, waitingSteers, status, waiting, live.error]);
    if (footKey === this.footKey) return;
    this.footKey = footKey;
    for (const node of this.foot) node.parentNode?.removeChild(node);
    this.foot = [
      ...live.steers.map((text) => h('div', { class: 'steer-note' }, icon('check', 14), h('span', {}, h('strong', {}, 'Delivered'), ' · ', text))),
      ...waitingSteers.map((text) => h('div', { class: 'steer-note', role: 'status' }, icon('wait', 14), h('span', {}, h('strong', {}, 'Joins at the next step'), ' · ', text))),
      ...renderStatus(live, status, this.retry, waiting, this.written),
      ...(status?.kind === 'pending' && live.pending === 'canvas_try' ? [renderOpening(this.conversationId)] : []),
      ...(status?.kind === 'saving' ? [goOnWithout(this.conversationId, live.savingPoint!)] : []),
      ...renderError(this.conversationId, live),
    ];
    this.el.append(...this.foot);
  }
}

/** The way out of a restore point that takes more than a few seconds. */
function goOnWithout(id: string, since: number): HTMLElement {
  const go = button({ variant: 'secondary', size: 'sm', label: 'Go on without it', title: 'What commands change in this request cannot be put back' });
  go.hidden = true;
  setTimeout(() => (go.hidden = false), Math.max(0, since + 3000 - Date.now()));
  go.addEventListener('click', () => {
    go.disabled = true;
    void reported(invoke('chat_folder_point_skip', { id })).catch(shown);
  });
  return go;
}

/** How long each part's text is; 0 for a part without any. */
const lengths = (parts: readonly Part[]) => parts.map((p) => (p.kind === 'text' ? p.text.length : 0));

/**
 * One line at a time: a call that is made again is no longer being written. `retry` is the notice
 * of a retry, whose line is not repeated here when "Thinking…" shows it.
 */
function renderStatus(live: LiveTurn, status: ReturnType<typeof statusOf>, retry: RetryNotice | null, inThinking: boolean, written: HTMLElement): HTMLElement[] {
  if (!status) return [];
  if (status.kind === 'retrying') return retry ? [...(inThinking ? [] : [h('div', { class: 'status-line' }, retry.el)]), retry.below] : [];
  // The loader, then one phrase: the line's gap only separates the two ("Plan updated…", D8).
  if (status.kind === 'question') return [h('div', { class: 'status-line' }, icon('wait', 16), h('span', {}, status.text))];
  // The words shimmer while it lasts; after ten seconds the count joins them ("· 12 s"), ticking on
  // its own (ui/loader.ts), so the line need not be redrawn each second.
  const words = status.pieces ? [...status.pieces.map((p) => h('span', {}, p)), ...(status.counted ? [' · ', written] : [])] : [status.text, status.hint ? h('span', { class: 'status-hint' }, ` · ${status.hint}`) : ''];
  return [h('div', { class: 'status-line' }, activityLine('thinking', words, status.kind === 'pending' ? undefined : live.startedAt))];
}

function renderError(conversationId: string, live: LiveTurn): HTMLElement[] {
  if (live.error?.startsWith('Not sent. ')) {
    // A filter of the user's refused the message: nothing failed, and nothing to continue.
    return [
      h(
        'div',
        { class: 'error-card notice' },
        icon('shield', 16),
        h('div', { class: 'grow' }, h('strong', {}, 'Not sent'), h('div', {}, live.error.slice('Not sent. '.length)), h('p', { class: 'hint' }, 'A hook under Settings → Developer → Hooks stopped this message. Change it and send again.'))
      ),
    ];
  }
  if (!live.error) return [];
  if (isPrivateRefusal(live.error)) return [privateCard(conversationId, live.error)];
  // A run started outside the window is only read here.
  const offers = offersAnotherModel(live.error) && !conversationId.startsWith('run:');
  // One main action: going on with the same model, unless it is the model that failed. One on
  // this computer can be started again.
  const again = !offers || continuesFirst(live.error);
  const another = offers ? [anotherModelButton(conversationId, live.failedModels ?? [], again ? 'secondary' : 'primary')] : [];
  const resume = button({ variant: again ? 'primary' : 'secondary', icon: 'retry', label: 'Continue' });
  resume.addEventListener('click', () => {
    if (!state.model) return void toast('Choose a model first.', 'error');
    void reported(api.send({ conversationId, text: '', model: state.model, speed: state.speed, approval: approvalNow(conversationId), resume: true })).catch(shown);
  });
  return [failedCard(live.error, again ? [resume, ...another] : [...another, resume], copyErrorButton(live.error, conversationId))];
}

/** Copies what a bug report needs: the error, the model, the app version and the platform. */
function copyErrorButton(error: string, conversationId: string): HTMLElement {
  const copy = h('button', { class: 'btn btn-ghost btn-sm', title: 'Copy the error with the model, app version and platform, for a bug report' }, icon('copy', 14), 'Copy details');
  copy.addEventListener('click', async () => {
    let version = '';
    try {
      version = await invoke<string>('plugin:app|version');
    } catch {
      version = 'unknown';
    }
    const details = [
      `Error: ${error}`,
      `Model: ${state.model ?? 'none'}`,
      `Mode: ${approvalNow(conversationId)}, speed: ${state.speed}`,
      `App: Cortex ${version}`,
      `Platform: ${navigator.platform} (${navigator.userAgent.match(/AppleWebKit\/[\d.]+/)?.[0] ?? 'webview'})`,
      `Chat: ${conversationId}`,
      `Time: ${new Date().toISOString()}`,
    ].join('\n');
    await navigator.clipboard.writeText(details);
    toast('Error details copied.');
  });
  return copy;
}
