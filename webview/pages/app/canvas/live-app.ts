/**
 * One running copy of an app in a chat. Cards keep a still slot, low until it is the chosen one;
 * the chat's stage lays the single running frame over that one. The frame is never moved in the
 * page, because moving an iframe loads it again: redrawing the reply keeps the app as it was.
 */
import { h } from '../ui/h';
import { icon } from '../ui/icons';
import { button } from '../ui/ui';
import { reloadApp } from './app-storage';
import { APP_WINDOW_OPENED, appFrame } from './app-view';
import { type Card, cardKey, type Choice, choose, earlierVersions, notice } from './live-app-choice';

interface Running {
  key: string;
  id: string;
  host: HTMLElement;
  /** The person has been inside it: there may be something to lose. */
  used: boolean;
  /** Where it was on the screen when it was last seen there; null out of view. */
  top: number | null;
}

const stages = new WeakMap<Element, AppStage>();

/** The place of an app's version in a card: its name and a button, under the running frame. */
export function appSlot(app: { id: string; title: string; version: number }): HTMLElement {
  const run = button({ variant: 'subtle', size: 'sm', icon: 'play', label: 'Run this version', class: 'app-run' });
  const slot = h(
    'div',
    { class: 'app-slot', 'data-app': app.id, 'data-version': String(app.version) },
    h('div', { class: 'app-still' }, icon('react', 20), h('strong', { class: 'no-translate' }, app.title), app.version ? h('small', { class: 'muted' }, `Version ${app.version}`) : null, run)
  );
  run.addEventListener('click', () => {
    const column = slot.closest('.chat-column');
    const stage = column && stages.get(column);
    if (stage) return stage.run(slot);
    // Outside a chat's own column (a comparison, a chat beside) there is no stage.
    slot.classList.add('chosen');
    slot.replaceChildren(appFrame(app.id, app.version));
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
  /** What the running card's heading says, and which of the two it is. */
  private note: { says: ReturnType<typeof notice>; el: HTMLElement } = { says: null, el: h('div', {}) };
  private readonly elsewhere = new MutationObserver(() => this.schedule());
  private readonly onBlur = () => this.noteUse();
  // An app opened in a window of its own: the card gives way, unless it was in use.
  private readonly onWindow = (e: Event) => this.hold((e as CustomEvent<string>).detail);

  constructor(
    private readonly column: HTMLElement,
    private readonly scroller: HTMLElement
  ) {
    stages.set(column, this);
    // Cards are sized as they are drawn, before the page is painted.
    new MutationObserver(() => {
      this.size();
      this.schedule();
    }).observe(column, { subtree: true, childList: true });
    new ResizeObserver(() => this.schedule()).observe(column);
    // A card far down starts when it is first scrolled to.
    scroller.addEventListener('scroll', () => {
      if (this.running) this.noteTop();
      else this.schedule();
    });
  }

  run(slot: HTMLElement) {
    this.choice = { ...this.choice, chosen: cardKey(cardOf(slot, 0)) };
    this.size(slot);
    this.schedule();
  }

  private hold(id: string) {
    if (this.running?.id !== id || this.running.used) return;
    this.choice = { ...this.choice, chosen: null };
    this.size();
    this.schedule();
  }

  /** Remembers where the running copy is on the screen, for when the reply around it is drawn again. */
  private noteTop() {
    const { running } = this;
    if (running) running.top = !running.host.hidden && this.inView(running.host) ? running.host.getBoundingClientRect().top : null;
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

  private slots() {
    const slots = [...this.column.querySelectorAll<HTMLElement>('.app-slot')];
    const cards = slots.map(cardOf);
    const undone = [...this.column.querySelectorAll<HTMLElement>('[data-undone]')].map((line) => line.dataset.undone ?? '');
    this.choice = choose(this.choice, cards, undone, this.playing(slots, cards));
    return { slots, cards, at: cards.findIndex((card) => cardKey(card) === this.choice.chosen) };
  }

  /**
   * The running card, when loading a later version in its place would end what the person does in
   * it: they are in it now, or were, and the assistant goes on improving it in the same reply.
   */
  private playing(slots: HTMLElement[], cards: Card[]): Card | null {
    this.noteUse();
    const { running } = this;
    if (!running?.used) return null;
    const at = cards.findIndex((card) => cardKey(card) === running.key);
    const turn = slots[at]?.closest('.turn');
    const inside = running.host.contains(document.activeElement);
    return at >= 0 && (inside || turn === slots[slots.length - 1]?.closest('.turn')) ? cards[at]! : null;
  }

  /**
   * Gives the chosen card its height and takes it from the others, and folds an app's earlier
   * versions to one row each (`.earlier`), without moving what the person looks at: the end of the
   * chat when they are there, the card they pressed, the app that runs in view, else the first
   * block in view.
   */
  private size(pressed?: HTMLElement) {
    const { slots, cards, at } = this.slots();
    const earlier = earlierVersions(cards, this.choice.latest);
    const card = (slot: HTMLElement) => slot.closest('.app-card')?.classList;
    if (slots.every((slot, i) => slot.classList.contains('chosen') === (i === at) && !!card(slot)?.contains('earlier') === earlier.has(i))) return;
    const view = this.scroller;
    const atEnd = !pressed && view.scrollHeight - view.scrollTop - view.clientHeight <= 2;
    const from = view.getBoundingClientRect().top;
    const blocks = [...this.column.querySelectorAll<HTMLElement>('.turn > *')];
    // A finished reply is drawn anew, with every card low: the app the person uses stays where it was.
    const { running } = this;
    const same = slots[at] && running?.key === cardKey(cardOf(slots[at], 0));
    const stays = !pressed && same && (running.used || !atEnd) ? running.top : null;
    const anchor = stays !== null ? slots[at] : (pressed?.closest('.canvas-card') ?? blocks.find((b) => b.getBoundingClientRect().top >= from) ?? blocks.find((b) => b.getBoundingClientRect().bottom > from));
    const before = stays ?? anchor?.getBoundingClientRect().top ?? 0;
    slots.forEach((slot, i) => {
      slot.classList.toggle('chosen', i === at);
      card(slot)?.toggle('earlier', earlier.has(i));
      const hint = slot.previousElementSibling;
      if (hint?.classList.contains('app-mouse-hint')) (hint as HTMLElement).hidden = i !== at;
    });
    if (atEnd && stays === null) view.scrollTop = view.scrollHeight;
    else if (anchor) view.scrollTop += anchor.getBoundingClientRect().top - before;
  }

  /** Says in the running card's heading, where it moves nothing, that the app is tested or that a newer version waits. */
  private tell(slots: HTMLElement[], cards: Card[], at: number) {
    const slot = slots[at];
    const says = notice(this.choice, cards[at], !!slot?.closest('.turn.tests-app'));
    const place = slot?.closest('.canvas-card')?.querySelector('.canvas-head > .spacer');
    if (says === this.note.says && (!says || this.note.el.nextElementSibling === place)) return;
    this.note.el.remove();
    this.note = { says, el: says ? this.line(says) : this.note.el };
    if (says) place?.before(this.note.el);
  }

  private line(says: 'newer' | 'testing'): HTMLElement {
    if (says === 'testing') return h('small', { class: 'app-note muted', role: 'status' }, 'Cortex is testing this app. You can use it already.');
    const show = button({ variant: 'subtle', size: 'sm', label: 'Show' });
    show.addEventListener('click', () => {
      const { slots, cards } = this.slots();
      const newest = slots[cards.findIndex((card) => this.choice.latest && cardKey(card) === cardKey(this.choice.latest))];
      if (!newest) return;
      this.run(newest);
      // Only the chat scrolls: `scrollIntoView` also moved the window around it.
      const view = this.scroller;
      view.scrollTop += (newest.closest('.canvas-card') ?? newest).getBoundingClientRect().top - view.getBoundingClientRect().top;
    });
    return h('small', { class: 'app-note muted', role: 'status' }, h('span', {}, 'There is a newer version.'), show);
  }

  /** Listens to the rest of the window only while the chat is in it, so a chat left is freed. */
  private watch(on: boolean) {
    if (this.watching === on) return;
    this.watching = on;
    // Panels and dialogs that show the same app are elsewhere in the window.
    if (on) {
      window.addEventListener('blur', this.onBlur);
      window.addEventListener(APP_WINDOW_OPENED, this.onWindow);
      this.elsewhere.observe(document.body, { subtree: true, childList: true, attributes: true, attributeFilter: ['class', 'open'] });
    } else {
      window.removeEventListener('blur', this.onBlur);
      window.removeEventListener(APP_WINDOW_OPENED, this.onWindow);
      this.elsewhere.disconnect();
    }
  }

  private place() {
    this.watch(this.column.isConnected);
    if (!this.column.isConnected) return this.stop();
    this.size();
    const { slots, cards, at } = this.slots();
    this.tell(slots, cards, at);
    if (this.running && this.running.key !== this.choice.chosen) this.stop();
    const slot = slots[at];
    const id = slot?.dataset.app ?? this.running?.id;
    const elsewhere = id !== undefined && [...document.querySelectorAll(`iframe.app-frame[data-app="${CSS.escape(id)}"]`)].some((frame) => !this.running?.host.contains(frame) && shown(frame));
    if (elsewhere && this.running && !this.running.used) this.stop();
    const visible = slot !== undefined && !elsewhere && shown(slot);
    if (!this.running && visible && this.inView(slot)) this.start(cards[at]!);
    // A copy kept out of sight that missed a save starts again with what is saved now.
    const copy = this.running?.host.querySelector('iframe');
    if (copy?.dataset.stale && visible) reloadApp(copy);
    const running = this.running;
    if (running) {
      // Hidden rather than removed: its state stays, and a hidden frame draws no animation.
      running.host.hidden = !visible;
      if (visible) {
        const from = this.column.getBoundingClientRect();
        const to = slot.getBoundingClientRect();
        Object.assign(running.host.style, { top: `${to.top - from.top}px`, left: `${to.left - from.left}px`, width: `${to.width}px`, height: `${to.height}px` });
      }
      this.noteTop();
    }
    for (const other of slots) other.classList.toggle('running', visible && other === slot && this.running !== null);
  }

  private inView(slot: Element): boolean {
    const view = this.scroller.getBoundingClientRect();
    const rect = slot.getBoundingClientRect();
    return rect.bottom > view.top && rect.top < view.bottom;
  }

  private start(card: Card) {
    const host = h('div', { class: 'app-stage', 'data-running': cardKey(card) }, appFrame(card.id, card.version));
    this.column.append(host);
    this.running = { key: cardKey(card), id: card.id, host, used: false, top: null };
  }
}
