/**
 * Following the end of a chat while an answer grows (openspec motion-and-streaming D9). The view
 * follows only while the person is at the bottom: a scroll up by wheel, key or the bar stops it
 * at once, even within a few pixels, and coming back near the bottom starts it again. It never
 * scrolls while text in the chat is selected, and it scrolls in the same frame as the drawing,
 * without gliding: the paced text already grows smoothly.
 */

/** Within this of the bottom, coming back down starts following again. */
const NEAR_PX = 80;

/** How long after a redraw what loads into it (a card, a picture) may still move the end. */
const SETTLE_MS = 1500;

export class FollowBottom {
  private following = true;
  private lastTop = 0;
  /** Until when the end is followed through what the last redraw still loads. */
  private settling = 0;

  /** `distance` hears how far from the bottom each move left it (the "scroll to bottom" button). */
  constructor(
    private readonly scroller: HTMLElement,
    distance: (px: number) => void
  ) {
    // Only when it can go up: a wheel on a short chat moves nothing and must not stop following.
    scroller.addEventListener('wheel', (e) => e.deltaY < 0 && scroller.scrollTop > 0 && this.stop(), { passive: true });
    scroller.addEventListener('keydown', (e) => (e.key === 'PageUp' || e.key === 'ArrowUp' || e.key === 'Home') && this.stop());
    scroller.addEventListener('scroll', () => {
      const px = this.distance();
      const moved = scroller.scrollTop - this.lastTop;
      const shorter = this.lastTop > scroller.scrollHeight - scroller.clientHeight + 1;
      this.lastTop = scroller.scrollTop;
      // Dragging the bar or a touchpad moves it up too; a page that got shorter (a group folding)
      // lowers scrollTop on its own, which is not the person. Only going down starts it again: a
      // smooth scroll up ends in steps of a pixel or less, still up.
      if (moved < 0 && px > 2 && !shorter) this.following = false;
      else if (moved > 0 && px < NEAR_PX) this.following = true;
      // `keep` already stands where this event says: the growth it caught up with is no distance.
      if (moved) distance(px);
    });
    // A press on the chat may open something there, which must stay under the pointer.
    scroller.addEventListener('pointerdown', () => (this.settling = 0), { passive: true });
    // The box shrinks when the pinned question shows above it or the message box grows below it:
    // the last lines stay in view. What grows inside it is followed only just after a redraw.
    const sizes = new ResizeObserver((changed) => {
      if (performance.now() < this.settling || changed.some((e) => e.target === scroller)) this.keep();
    });
    sizes.observe(scroller);
    if (scroller.firstElementChild) sizes.observe(scroller.firstElementChild);
  }

  /** Keeps the end in view after a redraw, unless the person moved away or is selecting text. */
  keep() {
    if (!this.following || this.selecting()) return;
    this.scroller.scrollTop = this.scroller.scrollHeight;
    this.lastTop = this.scroller.scrollTop;
  }

  /** The chat was redrawn: keeps the end in view now, and while what it holds still loads. */
  redrawn() {
    this.settling = performance.now() + SETTLE_MS;
    this.keep();
  }

  /** Whether the person is at the end, so something new there may be scrolled into view. */
  get atEnd(): boolean {
    return this.following;
  }

  /** Goes to the end and follows it again (the button, a sent message). */
  jump(behavior: ScrollBehavior) {
    this.following = true;
    this.settling = performance.now() + SETTLE_MS;
    this.scroller.scrollTo({ top: this.scroller.scrollHeight, behavior });
  }

  private stop() {
    this.following = false;
  }

  private distance(): number {
    return this.scroller.scrollHeight - this.scroller.scrollTop - this.scroller.clientHeight;
  }

  private selecting(): boolean {
    const selection = document.getSelection();
    return Boolean(selection && !selection.isCollapsed && selection.anchorNode && this.scroller.contains(selection.anchorNode));
  }
}
