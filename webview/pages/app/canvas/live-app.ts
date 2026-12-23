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
import { type Card, cardKey, type Choice, choose, earlierVersions } from './live-app-choice';

interface Running {
  key: string;
  id: string;
  host: HTMLElement;
  /** The person has been inside it: there may be something to lose. */
  used: boolean;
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
  /** The app's last answer for each app about a window of its own, and the askings on their way. */
  private readonly answers = new Map<string, boolean>();
  private readonly asking = new Map<string, Promise<void>>();
  private readonly elsewhere = new MutationObserver(() => this.schedule());
  private readonly onBlur = () => this.noteUse();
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
      if (!this.running) this.schedule();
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
    this.choice = choose(this.choice, cards);
    return { slots, cards, at: cards.findIndex((card) => cardKey(card) === this.choice.chosen) };
  }

  /**
   * Gives the chosen card its height and takes it from the others, and folds an app's earlier
   * versions to one row each (`.earlier`), without moving what the person looks at: the end of the chat when they are there, the card they pressed, else the first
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
    const anchor = pressed?.closest('.canvas-card') ?? blocks.find((b) => b.getBoundingClientRect().top >= from) ?? blocks.find((b) => b.getBoundingClientRect().bottom > from);
    const before = anchor?.getBoundingClientRect().top ?? 0;
    slots.forEach((slot, i) => {
      slot.classList.toggle('chosen', i === tall);
      card(slot)?.toggle('earlier', earlier.has(i));
      const hint = slot.previousElementSibling;
      if (hint?.classList.contains('app-mouse-hint')) (hint as HTMLElement).hidden = i !== tall;
    });
    if (atEnd) view.scrollTop = view.scrollHeight;
    else if (anchor) view.scrollTop += anchor.getBoundingClientRect().top - before;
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
