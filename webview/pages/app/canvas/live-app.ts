/**
 * One running copy of an app in a chat. Cards draw a still slot; the chat's stage lays the single
 * running frame over the chosen one. The frame is never moved in the page, because moving an
 * iframe loads it again: redrawing the reply keeps the app as it was.
 */
import { h } from '../ui/h';
import { icon } from '../ui/icons';
import { button } from '../ui/ui';
import { APP_WINDOW_OPENED, appFrame } from './app-view';
import { type Card, cardKey, type Choice, choose } from './live-app-choice';

interface Running {
  key: string;
  id: string;
  host: HTMLElement;
  /** The person has been inside it: there may be something to lose. */
  used: boolean;
}

const stages = new WeakMap<Element, AppStage>();

/** The place of an app's version in a card: its name and a button, under the running frame. */
export function appSlot(app: { id: string; title: string; version: number }): HTMLElement {
  const run = button({ variant: 'primary', icon: 'play', label: 'Run this version', class: 'app-run' });
  const slot = h(
    'div',
    { class: 'app-slot', 'data-app': app.id, 'data-version': String(app.version) },
    h('div', { class: 'app-still' }, icon('react', 28), h('strong', { class: 'no-translate' }, app.title), app.version ? h('small', { class: 'muted' }, `Version ${app.version}`) : null, run)
  );
  run.addEventListener('click', () => {
    const column = slot.closest('.chat-column');
    const stage = column && stages.get(column);
    if (stage) stage.run(cardKey(cardOf(slot, 0)));
    // Outside a chat's own column (a comparison, a chat beside) there is no stage.
    else slot.replaceChildren(appFrame(app.id, app.version));
  });
  return slot;
}

function cardOf(slot: HTMLElement, at: number): Card {
  const turn = slot.closest<HTMLElement>('.turn[data-index]');
  // The reply being written has no index yet, and is after every saved one.
  const index = turn ? Number(turn.dataset.index) : 1e6;
  return { id: slot.dataset.app ?? '', version: Number(slot.dataset.version), order: index * 1000 + at };
}

const shown = (el: Element) => el.getClientRects().length > 0;

/** A chat's column, with the stage its app cards share: one of them runs at a time. */
export function chatColumn(scroller: HTMLElement, ...content: HTMLElement[]): HTMLElement {
  const column = h('div', { class: 'chat-column' }, content);
  new AppStage(column, scroller);
  return column;
}

class AppStage {
  private choice: Choice = { latest: null, chosen: null };
  private running: Running | null = null;
  private queued = false;
  private watching = false;
  private readonly changes = new MutationObserver(() => this.schedule());

  constructor(
    private readonly column: HTMLElement,
    private readonly scroller: HTMLElement
  ) {
    stages.set(column, this);
    new ResizeObserver(() => this.schedule()).observe(column);
    // A card far down starts when it is first scrolled to.
    scroller.addEventListener('scroll', () => {
      if (!this.running) this.schedule();
    });
    window.addEventListener('blur', () => this.noteUse());
    // An app opened in a window of its own: the card gives way, unless it was in use.
    window.addEventListener(APP_WINDOW_OPENED, (e) => this.hold((e as CustomEvent<string>).detail));
  }

  run(key: string) {
    this.choice = { ...this.choice, chosen: key };
    this.schedule();
  }

  private hold(id: string) {
    if (this.running?.id !== id || this.running.used) return;
    this.choice = { ...this.choice, chosen: null };
    this.schedule();
  }

  /** Focus going into the frame is all the page sees of a person using it. */
  private noteUse() {
    if (this.running?.host.contains(document.activeElement)) this.running.used = true;
  }

  private schedule() {
    if (this.queued) return;
    this.queued = true;
    requestAnimationFrame(() => {
      this.queued = false;
      this.place();
    });
  }

  private stop() {
    this.running?.host.remove();
    this.running = null;
  }

  private place() {
    if (!this.column.isConnected) {
      // The chat left the window: stop watching it until it is shown again.
      this.changes.disconnect();
      this.watching = false;
      this.stop();
      return;
    }
    // Panels and dialogs that show the same app are elsewhere in the window.
    if (!this.watching) {
      this.watching = true;
      this.changes.observe(document.body, { subtree: true, childList: true, attributes: true, attributeFilter: ['class', 'open'] });
    }
    const slots = [...this.column.querySelectorAll<HTMLElement>('.app-slot')];
    const cards = slots.map(cardOf);
    this.choice = choose(this.choice, cards);
    if (this.running && this.running.key !== this.choice.chosen) this.stop();
    const at = cards.findIndex((card) => cardKey(card) === this.choice.chosen);
    const slot = slots[at];
    const id = slot?.dataset.app ?? this.running?.id;
    const elsewhere = id !== undefined && [...document.querySelectorAll(`iframe.app-frame[data-app="${CSS.escape(id)}"]`)].some((frame) => !this.running?.host.contains(frame) && shown(frame));
    if (elsewhere && this.running && !this.running.used) this.stop();
    const visible = slot !== undefined && !elsewhere && shown(slot);
    if (!this.running && visible && this.inView(slot)) this.start(cards[at]!);
    const running = this.running;
    if (running) {
      // Hidden rather than removed: its state stays, and a hidden frame draws no animation.
      running.host.hidden = !visible;
      if (visible) {
        const from = this.column.getBoundingClientRect();
        const to = slot.getBoundingClientRect();
        Object.assign(running.host.style, { top: `${to.top - from.top}px`, left: `${to.left - from.left}px`, width: `${to.width}px`, height: `${to.height}px` });
      }
    }
    for (const other of slots) other.classList.toggle('running', visible && other === slot && this.running !== null);
  }

  private inView(slot: HTMLElement): boolean {
    const view = this.scroller.getBoundingClientRect();
    const rect = slot.getBoundingClientRect();
    return rect.bottom > view.top && rect.top < view.bottom;
  }

  private start(card: Card) {
    const host = h('div', { class: 'app-stage', 'data-running': cardKey(card) }, appFrame(card.id, card.version));
    this.column.append(host);
    this.running = { key: cardKey(card), id: card.id, host, used: false };
  }
}
