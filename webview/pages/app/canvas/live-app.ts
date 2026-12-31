/**
 * One running copy of an app in a chat. Cards keep a still slot, low until it is the chosen one;
 * the chat's stage lays the single running frame over that one. The frame is never moved in the
 * page, because moving an iframe loads it again: redrawing the reply keeps the app as it was.
 */
import { invoke } from '../core/call';
import { h } from '../ui/h';
import { icon } from '../ui/icons';
import { button } from '../ui/ui';
import { reloadApp } from './app-storage';
import { APP_WINDOW_CHANGED, appFrame, openAppWindow } from './app-view';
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

/** Whether app `id` has a window of its own now. Only the app knows: it is asked each time. */
const inWindow = (id: string) => invoke<boolean>('chat_app_window_open', { id }).catch(() => false);

/** The place of an app's version in a card: its name and a button, under the running frame. */
export function appSlot(app: { id: string; title: string; version: number }): HTMLElement {
  const run = button({ variant: 'subtle', size: 'sm', icon: 'play', label: 'Run this version', class: 'app-run' });
  const slot = h(
    'div',
    { class: 'app-slot', 'data-app': app.id, 'data-version': String(app.version) },
    h('div', { class: 'app-still' }, icon('react', 20), h('strong', { class: 'no-translate' }, app.title), app.version ? h('small', { class: 'muted' }, `Version ${app.version}`) : null, run)
  );
  // An app in a window of its own runs there: the window comes forward instead.
  run.addEventListener('click', () => void inWindow(app.id).then((open) => (open ? openAppWindow(app.id) : runHere(slot, app))));
  return slot;
}

function runHere(slot: HTMLElement, app: { id: string; version: number }) {
  const column = slot.closest('.chat-column');
  const stage = column && stages.get(column);
  if (stage) return stage.run(slot);
  // Outside a chat's own column (a comparison, a chat beside) there is no stage. The side panel
  // or a dialog that shows the app has its copy already.
  if ([...framesOf(app.id)].some((frame) => !frame.closest('.app-slot, .app-stage') && shown(frame))) return;
  slot.classList.add('chosen');
  slot.replaceChildren(appFrame(app.id, app.version));
}

const framesOf = (id: string) => document.querySelectorAll<HTMLIFrameElement>(`iframe.app-frame[data-app="${CSS.escape(id)}"]`);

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
  /** The app's last answer for each app about a window of its own, and the askings on their way. */
  private readonly answers = new Map<string, boolean>();
  private readonly asking = new Map<string, Promise<void>>();
  private readonly elsewhere = new MutationObserver(() => this.schedule());
  private readonly onBlur = () => this.noteUse(true);
  // One opened or closed: what is on screen stays as it is until the new answers arrive.
  private readonly onWindow = () => {
    for (const id of new Set([...this.answers.keys(), ...this.asking.keys()])) this.ask(id);
  };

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

  private ask(id: string) {
    const asked: Promise<void> = inWindow(id).then((open) => {
      // Asked again meanwhile: this answer is of before.
      if (this.asking.get(id) !== asked) return;
      this.asking.delete(id);
      this.answers.set(id, open);
      this.schedule();
    });
    this.asking.set(id, asked);
  }

  /**
   * Whether app `id` is to stay in its own window: a copy the person used here is kept all the
   * same. Unknown until the app first answers.
   */
  private held(id: string): boolean | undefined {
    if (this.running?.id === id && this.running.used) return false;
    if (!this.answers.has(id) && !this.asking.has(id)) this.ask(id);
    return this.answers.get(id);
  }

  /** Remembers where the running copy is on the screen, for when the reply around it is drawn again. */
  private noteTop() {
    const { running } = this;
    if (running) running.top = !running.host.hidden && this.inView(running.host) ? running.host.getBoundingClientRect().top : null;
  }

  /**
   * Focus going into the frame is all the page sees of a person using it. A press on a part that takes
   * no keyboard, like a drawing, leaves the message box the active element: then only the page's
   * window loses the focus (`left`) while its document keeps it, with the pointer on the frame.
   */
  private noteUse(left = false) {
    const { running } = this;
    if (!running) return;
    if (running.host.contains(document.activeElement) || (left && document.hasFocus() && running.host.matches(':hover'))) running.used = true;
    // The chat does not move an app away from under the person (follow-bottom.ts).
    running.host.classList.toggle('used', running.used);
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
    // The card of an app that is in its own window takes one low row, like the others.
    const tall = at >= 0 && this.held(cards[at]!.id) !== true ? at : -1;
    const card = (slot: HTMLElement) => slot.closest('.app-card')?.classList;
    if (slots.every((slot, i) => slot.classList.contains('chosen') === (i === tall) && !!card(slot)?.contains('earlier') === earlier.has(i))) return;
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
      slot.classList.toggle('chosen', i === tall);
      card(slot)?.toggle('earlier', earlier.has(i));
      const hint = slot.previousElementSibling;
      if (hint?.classList.contains('app-mouse-hint')) (hint as HTMLElement).hidden = i !== tall;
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
      window.addEventListener(APP_WINDOW_CHANGED, this.onWindow);
      this.elsewhere.observe(document.body, { subtree: true, childList: true, attributes: true, attributeFilter: ['class', 'open'] });
    } else {
      window.removeEventListener('blur', this.onBlur);
      window.removeEventListener(APP_WINDOW_CHANGED, this.onWindow);
      this.elsewhere.disconnect();
      this.answers.clear();
      this.asking.clear();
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
    // Undefined while the app is asked: a card waits for the answer before it starts anything.
    const held = id === undefined ? false : this.held(id);
    const elsewhere = id !== undefined && (held === true || [...framesOf(id)].some((frame) => !this.running?.host.contains(frame) && shown(frame)));
    if (elsewhere && this.running && !this.running.used) this.stop();
    const visible = slot !== undefined && !elsewhere && shown(slot);
    if (!this.running && visible && held === false && !this.asking.has(id!) && this.inView(slot)) this.start(cards[at]!);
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
