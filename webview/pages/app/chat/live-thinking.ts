/** The wait and the first shared thought occupy the same disclosure, even if opened before a word arrives. */
import { activityLine } from '../ui/activity';
import { h } from '../ui/h';

/** Reasoning events append to a single part. Keep the text node, selection and the reader's scroll position. */
export function updateThinkingText(body: HTMLElement, received: string) {
  const text = received.trim();
  const node = body.childNodes[0] as Text | undefined;
  if (node?.length === text.length) return;
  const follow = body.clientHeight > 0 && body.scrollHeight - body.scrollTop - body.clientHeight <= 2 && document.getSelection()?.isCollapsed !== false;
  if (node) node.appendData(text.slice(node.length));
  else body.append(document.createTextNode(text));
  if (follow) body.scrollTop = body.scrollHeight;
}

export class LiveThinking {
  private readonly line = h('span', { class: 'activity-label status-line' });
  private readonly body = h('div', { class: 'step-content reasoning-text', dir: 'auto' });
  private readonly timeline = h('div', { class: 'timeline' });
  readonly el: HTMLDetailsElement;
  private readonly waiting: HTMLElement;
  private phase: 'waiting' | 'thinking' | 'finished' = 'waiting';

  constructor(startedAt: number) {
    this.waiting = activityLine('waiting', ['Thinking…'], startedAt);
    this.line.append(this.waiting);
    this.timeline.append(h('div', {}, 'Waiting for the first words…'), h('div', { class: 'muted' }, 'If the model shares its reasoning, you’ll see it here as it arrives.'));
    this.el = h('details', { class: 'activity' }, h('summary', {}, this.line), this.timeline);
  }

  /** While nothing has arrived, `notice` takes the place of "Thinking…"; null gives it back. */
  interrupt(notice: HTMLElement | null) {
    const shown = notice ?? this.waiting;
    if (this.phase === 'waiting' && this.line.childNodes[0] !== shown) this.line.replaceChildren(shown);
  }

  /** The final duration starts with the first reasoning event, independently of the initial wait. */
  update(text: string, since: number, finishedTitle?: string) {
    if (this.phase === 'finished') return;
    if (this.phase === 'waiting') {
      this.line.classList.remove('status-line');
      this.timeline.replaceChildren(this.body);
    }
    if (this.phase === 'waiting' || finishedTitle) {
      this.line.replaceChildren(finishedTitle ?? activityLine('thinking', ['Thinking'], since));
      this.phase = finishedTitle ? 'finished' : 'thinking';
    }
    updateThinkingText(this.body, text);
  }
}
