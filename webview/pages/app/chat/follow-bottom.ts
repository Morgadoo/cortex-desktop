/**
 * Following the end of a chat while an answer grows (openspec motion-and-streaming D9). The view
 * follows only while the person is at the bottom: a scroll up by wheel, key or the bar stops it
 * at once, even within a few pixels, and coming back near the bottom starts it again. It never
 * scrolls while text in the chat is selected, and it scrolls in the same frame as the drawing,
 * without gliding: the paced text already grows smoothly.
 *
 * When a reply ends, or a chat opens on one, the view rests on what that reply made (an app, a
 * document, a sheet, a picture) if the end would hide its top (openspec calm-long-runs D6). The
 * first move the person makes is theirs: nothing brings the view back there.
 */

/** Within this of the bottom, coming back down starts following again. */
const NEAR_PX = 80;

/** How long after a redraw what loads into it (a card, a picture) may still move the end. */
const SETTLE_MS = 1500;

/** The room left above what the view rests on. */
const REST_PX = 8;

export class FollowBottom {
  private following = true;
  private lastTop = 0;
  /** Until when the end is followed through what the last redraw still loads. */
  private settling = 0;
  /** The view rests on what the last reply made, until the person moves it or something is sent. */
  private resting = false;

  /**
   * `heard` is told how far from the bottom each move left the view (the "scroll to bottom"
   * button); `made` finds what the last reply made, if the chat ends with such a reply.
   */
  constructor(
    private readonly scroller: HTMLElement,
    private readonly heard: (px: number) => void,
    private readonly made: () => HTMLElement | null = () => null
  ) {
    // Only when it can go up: a wheel on a short chat moves nothing and must not stop following.
    scroller.addEventListener(
      'wheel',
      (e) => {
        if (this.resting) this.settling = 0;
        if (e.deltaY < 0 && scroller.scrollTop > 0) this.stop();
      },
      { passive: true }
    );
    scroller.addEventListener('keydown', (e) => {
      if (this.resting) this.settling = 0;
      if (e.key === 'PageUp' || e.key === 'ArrowUp' || e.key === 'Home') this.stop();
    });
    scroller.addEventListener('scroll', () => {
      const px = this.distance();
      const moved = scroller.scrollTop - this.lastTop;
      const shorter = this.lastTop > scroller.scrollHeight - scroller.clientHeight + 1;
      this.lastTop = scroller.scrollTop;
      if (moved && !shorter && this.resting && this.made()) {
        // The page's own doing: an app that was just drawn took its height and moved the view.
        if (performance.now() < this.settling) return this.keep();
        this.resting = false;
        this.following = px < NEAR_PX;
      }
      // Dragging the bar or a touchpad moves it up too; a page that got shorter (a group folding)
      // lowers scrollTop on its own, which is not the person. Only going down starts it again: a
      // smooth scroll up ends in steps of a pixel or less, still up.
      if (moved < 0 && px > 2 && !shorter) this.following = false;
      else if (moved > 0 && px < NEAR_PX) this.following = true;
      // `keep` already stands where this event says: the growth it caught up with is no distance.
      if (moved) heard(px);
    });
    // A press on the chat may open something there, which must stay under the pointer.
    scroller.addEventListener('pointerdown', () => (this.settling = 0), { passive: true });
    // The box shrinks when the pinned question shows above it or the message box grows below it:
    // the last lines stay in view. What grows inside it is followed only just after a redraw.
    const sizes = new ResizeObserver((changed) => {
      const box = changed.some((e) => e.target === scroller);
      // The panel beside the chat closed: the app comes back to its card, which takes its height.
      if (box && this.resting) this.redrawn();
      else if (box || performance.now() < this.settling) this.keep();
    });
    sizes.observe(scroller);
    if (scroller.firstElementChild) sizes.observe(scroller.firstElementChild);
  }

  /** Keeps the end in view after a redraw, unless the person moved away, is selecting text or is using an app here. */
  keep() {
    if (!this.following || this.selecting() || this.inApp()) return;
    const made = this.resting ? this.made() : null;
    const end = this.scroller.scrollHeight - this.scroller.clientHeight;
    const top = made ? this.scroller.scrollTop + made.getBoundingClientRect().top - this.scroller.getBoundingClientRect().top - REST_PX : end;
    this.scroller.scrollTop = Math.min(end, top);
    this.lastTop = this.scroller.scrollTop;
    if (this.resting) this.heard(this.distance());
  }

  /** The reply ended, or a chat opened on it: what it made stays in view, not only its last words. */
  rest() {
    if (!this.following) return;
    this.resting = true;
    this.redrawn();
  }

  /** The chat was redrawn: keeps the end in view now, and while what it holds still loads. */
  redrawn() {
    this.settling = performance.now() + SETTLE_MS;
    this.keep();
  }

  /** Whether the person is at the end, so something new there may be scrolled into view. */
  get atEnd(): boolean {
    return this.following && !(this.resting && this.made());
  }

  /** Goes to the end and follows it again (the button, a sent message, questions under a reply). */
  jump(behavior: ScrollBehavior, rest = false) {
    this.following = true;
    this.resting &&= rest;
    this.settling = performance.now() + SETTLE_MS;
    this.scroller.scrollTo({ top: this.scroller.scrollHeight, behavior });
  }

  private stop() {
    this.following = false;
  }

  private distance(): number {
    return this.scroller.scrollHeight - this.scroller.scrollTop - this.scroller.clientHeight;
  }

  /**
   * Whether the person is in the app that runs in the chat, with the keyboard or with the pointer.
   * What the assistant does under it, such as trying that app, must not take it away from them.
   */
  private inApp(): boolean {
    const app = this.scroller.querySelector('.app-stage.used');
    return Boolean(app && (app.matches(':hover') || app.contains(document.activeElement)));
  }

  private selecting(): boolean {
    const selection = document.getSelection();
    return Boolean(selection && !selection.isCollapsed && selection.anchorNode && this.scroller.contains(selection.anchorNode));
  }
}
