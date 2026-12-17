/**
 * A reply while it streams: its parts so far, the working indicator, and an error to copy. The
 * view is patched frame by frame, not rebuilt: a part keeps its element while what it shows is
 * unchanged, and streaming text converts again only its changed Markdown blocks (stream-blocks.ts).
 */
import type { Part } from '../core/api';
import { api } from '../core/api';
import { h } from '../ui/h';
import { icon } from '../ui/icons';
import { markdown } from '../ui/markdown';
import { toast } from '../ui/overlay';
import { state, type LiveTurn } from '../core/state';
import { toolLabel } from './tool-labels';
import { fadeInFresh, renderGroup, renderStandalone, seconds, segmentParts } from './transcript';
import { diffBlocks, extendBlocks, partKey } from './stream-blocks';
import { invoke, reported, shown } from '../core/call';
import { profileReference } from '../core/profiles';
import { PRIVATE_CHAT, PRIVATE_CHAT_BODY } from './route-reason';

/**
 * A streaming text part, one Markdown block after another. The blocks always end the element, so
 * redrawing from block `k` is: remove everything from block `k`'s first node on, append anew.
 */
class StreamText {
  readonly el = h('div', { class: 'markdown' });
  private text = '';
  private blocks: string[] = [];
  /** The first node each block drew, or null when it drew nothing. */
  private starts: (Node | null)[] = [];

  update(text: string, tail: boolean) {
    this.el.classList.toggle('streaming', tail);
    if (text === this.text) return;
    const grew = text.startsWith(this.text) ? text.length - this.text.length : 0;
    const next = extendBlocks(this.blocks, this.text, text);
    const { keep } = diffBlocks(this.blocks, next);
    const first = this.starts.slice(keep).find((n) => n !== null);
    if (first) {
      while (first.nextSibling) first.nextSibling.remove();
      first.parentNode?.removeChild(first);
    }
    this.starts.length = keep;
    const added: Node[] = [];
    for (const block of next.slice(keep)) {
      const nodes = [...markdown(block).childNodes];
      this.starts.push(nodes[0] ?? null);
      added.push(...nodes);
    }
    this.el.append(...added);
    if (tail) fadeInFresh(added, grew);
    this.text = text;
    this.blocks = next;
  }
}

/** One drawn segment of the reply: a text part, a standalone part or a group of steps. */
interface Slot {
  key: string;
  node: HTMLElement;
  text?: StreamText;
}

/** What the status line under the parts says, as data, so it is redrawn only when that changes. */
function statusOf(live: LiveTurn): { kind: 'compacting' | 'question' | 'pending' | 'busy'; text: string; hint: string } | null {
  if (live.compacting) return { kind: 'compacting', text: 'Summarizing earlier messages to make room', hint: '' };
  if (live.question) return { kind: 'question', text: 'Waiting for your answer', hint: '' };
  if (live.pending) {
    const label = toolLabel(live.pending);
    return { kind: 'pending', text: `${label.connector ? `${label.connector} · ` : ''}${label.action}…`, hint: '' };
  }
  const busy = !live.error;
  if (!busy || (live.parts.length > 0 && live.parts[live.parts.length - 1]?.kind === 'text')) return null;
  const last = live.parts[live.parts.length - 1];
  // While it reasons, the first words of the thought say what it is working out.
  const hint =
    last?.kind === 'reasoning'
      ? (last.text
          .trim()
          .split(/(?<=[.!?])\s/)[0]
          ?.slice(0, 90) ?? '')
      : '';
  return { kind: 'busy', text: last?.kind === 'reasoning' ? 'Thinking' : 'Working', hint };
}

export class LiveTurnView {
  readonly el = h('div', { class: 'turn turn-assistant live' });
  private slots: Slot[] = [];
  /** The steering notes, status line and error card after the parts, and what they showed. */
  private foot: Node[] = [];
  private footKey = '';

  constructor(
    private readonly conversationId: string,
    readonly turn: LiveTurn
  ) {}

  /** Brings the view up to the turn's current state, touching only what changed. */
  update() {
    const live = this.turn;
    const now = Date.now();
    const durations = live.starts.map((start, i) => (live.ends[i] ?? now) - start);
    const running = !live.error;
    const key = `${this.conversationId}:live:${live.startedAt}`;
    const parts = live.parts;
    const stepKey = (i: number) => {
      const p = parts[i]!;
      const extra = p.kind === 'tool' && p.name === 'delegate' ? JSON.stringify(state.subagents.get(p.callId) ?? []) : '';
      return partKey(p, seconds(durations[i] ?? (p.kind === 'reasoning' ? p.ms : undefined)), extra);
    };
    let groups = 0;
    const segments = segmentParts(parts);
    segments.forEach((segment, n) => {
      const previous = this.slots[n];
      if (segment.kind === 'part' && parts[segment.index]!.kind === 'text') {
        const id = ['text', segment.index].join(':');
        let slot = previous?.key === id ? previous : undefined;
        if (!slot) {
          const text = new StreamText();
          slot = { key: id, node: text.el, text };
          this.place(n, slot);
        }
        const part = parts[segment.index] as Extract<Part, { kind: 'text' }>;
        slot.text!.update(part.text, running && segment.index === parts.length - 1);
        return;
      }
      if (segment.kind === 'group') {
        const index = groups++;
        const tail = running && segment.indices[segment.indices.length - 1] === parts.length - 1;
        const id = ['group', index, running, tail, ...segment.indices.map(stepKey)].join(':');
        if (previous?.key !== id) this.place(n, { key: id, node: renderGroup(parts, segment.indices, running, key, index, durations) });
        return;
      }
      const id = ['part', segment.index, running, stepKey(segment.index)].join(':');
      if (previous?.key !== id) this.place(n, { key: id, node: renderStandalone(parts[segment.index]!, running, this.conversationId) });
    });
    for (const gone of this.slots.splice(segments.length)) gone.node.remove();
    this.updateFoot();
  }

  /** Puts `slot` at position `n`, replacing what was there. */
  private place(n: number, slot: Slot) {
    const previous = this.slots[n];
    if (previous) previous.node.replaceWith(slot.node);
    else this.el.insertBefore(slot.node, this.foot[0] ?? null);
    this.slots[n] = slot;
  }

  private updateFoot() {
    const live = this.turn;
    const status = statusOf(live);
    const footKey = JSON.stringify([live.steers.length, status, live.error]);
    if (footKey === this.footKey) return;
    this.footKey = footKey;
    for (const node of this.foot) node.parentNode?.removeChild(node);
    this.foot = [
      ...live.steers.map((text) => h('div', { class: 'steer-note' }, icon('forward', 14), h('span', {}, h('strong', {}, 'You, while it worked: '), text))),
      ...renderStatus(live, status),
      ...renderError(this.conversationId, live),
    ];
    this.el.append(...this.foot);
  }
}

function renderStatus(live: LiveTurn, status: ReturnType<typeof statusOf>): HTMLElement[] {
  if (!status) return [];
  if (status.kind === 'question') return [h('div', { class: 'status-line' }, icon('wait', 16), status.text)];
  if (status.kind !== 'busy') return [h('div', { class: 'status-line' }, h('span', { class: 'dots' }), status.text)];
  // The timer ticks on its own (transcript.ts), so the line need not be redrawn each second.
  return [
    h(
      'div',
      { class: 'status-line' },
      h('span', { class: 'dots' }),
      status.text,
      status.hint ? h('span', { class: 'status-hint' }, ` · ${status.hint}`) : null,
      h('span', { class: 'live-timer', 'data-start': String(live.startedAt) }, ` · ${Math.max(0, Math.round((Date.now() - live.startedAt) / 1000))}s`)
    ),
  ];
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
  if (live.error === PRIVATE_CHAT) return [privateCard(conversationId)];
  const resume = h('button', { class: 'btn btn-secondary' }, icon('retry', 15), 'Continue');
  resume.addEventListener('click', () => {
    if (!state.model) return void toast('Choose a model first.', 'error');
    void reported(api.send({ conversationId, text: '', model: state.model, speed: state.speed, approval: state.approval, resume: true })).catch(shown);
  });
  return [
    h(
      'div',
      { class: 'error-card' },
      icon('close', 16),
      h('div', { class: 'grow' }, h('strong', {}, 'The reply failed'), h('div', {}, live.error), h('p', { class: 'hint' }, 'Continue picks up from the work already done.')),
      h('div', { class: 'error-actions' }, copyErrorButton(live.error, conversationId), resume)
    ),
  ];
}

/**
 * Privado refused a model picked by name that is not on this computer (R5.8,
 * `connect::PRIVATE_CHAT`). Nothing was sent. The two ways on: the local model (Equilibrado,
 * which Privado keeps here) or turning Privado off; then the message is sent again.
 */
function privateCard(conversationId: string): HTMLElement {
  const again = () => void reported(api.send({ conversationId, text: '', model: state.model ?? profileReference('balanced'), speed: state.speed, approval: state.approval, resume: true })).catch(shown);
  const local = h('button', { class: 'btn btn-primary btn-sm' }, icon('shield', 14), 'Use the local model');
  local.addEventListener('click', () => {
    state.model = profileReference('balanced');
    state.speed = 'fast';
    void api.setDefaultModel(state.model);
    again();
  });
  const off = h('button', { class: 'btn btn-secondary btn-sm' }, 'Turn off Private');
  off.addEventListener('click', async () => {
    const view = await reported(api.modelProfiles());
    await reported(api.setModelProfiles({ ...view.settings, private: false }));
    again();
  });
  return h(
    'div',
    { class: 'error-card notice' },
    icon('shield', 16),
    h('div', { class: 'grow' }, h('strong', {}, 'Not sent'), h('div', {}, PRIVATE_CHAT_BODY)),
    h('div', { class: 'error-actions' }, local, off)
  );
}

/** Copies what a bug report needs: the error, the model, the app version and the platform. */
function copyErrorButton(error: string, conversationId: string): HTMLElement {
  const button = h('button', { class: 'btn btn-ghost btn-sm', title: 'Copy the error with the model, app version and platform, for a bug report' }, icon('copy', 14), 'Copy details');
  button.addEventListener('click', async () => {
    let version = '';
    try {
      version = await invoke<string>('plugin:app|version');
    } catch {
      version = 'unknown';
    }
    const details = [
      `Error: ${error}`,
      `Model: ${state.model ?? 'none'}`,
      `Mode: ${state.approval}, speed: ${state.speed}`,
      `App: Cortex ${version}`,
      `Platform: ${navigator.platform} (${navigator.userAgent.match(/AppleWebKit\/[\d.]+/)?.[0] ?? 'webview'})`,
      `Conversation: ${conversationId}`,
      `Time: ${new Date().toISOString()}`,
    ].join('\n');
    await navigator.clipboard.writeText(details);
    toast('Error details copied.');
  });
  return button;
}
