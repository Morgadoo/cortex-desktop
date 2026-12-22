/**
 * Following the end of a chat while an answer grows (openspec motion-and-streaming D9). The view
 * follows only while the person is at the bottom: a scroll up by wheel, key or the bar stops it
 * at once, even within a few pixels, and coming back near the bottom starts it again. It never
 * scrolls while text in the chat is selected, and it scrolls in the same frame as the drawing,
 * without gliding: the paced text already grows smoothly.
 */

/** Within this of the bottom, coming back down starts following again. */
const NEAR_PX = 80;

export class FollowBottom {
  private following = true;
  private lastTop = 0;

  /** `distance` hears every scroll's distance from the bottom (the "scroll to bottom" button). */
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
      this.lastTop = scroller.scrollTop;
      // Dragging the bar or a touchpad moves it up too; a page that got shorter (a group folding)
      // lowers scrollTop while still at the bottom, which is not the person. Only going down starts
      // it again: a smooth scroll up ends in steps of a pixel or less, still up.
      if (moved < 0 && px > 2) this.following = false;
      else if (moved > 0 && px < NEAR_PX) this.following = true;
      distance(px);
    });
  }

  /** Keeps the end in view after a redraw, unless the person moved away or is selecting text. */
  keep() {
    if (!this.following || this.selecting()) return;
    this.scroller.scrollTop = this.scroller.scrollHeight;
    this.lastTop = this.scroller.scrollTop;
  }

  /** Whether the person is at the end, so something new there may be scrolled into view. */
  get atEnd(): boolean {
    return this.following;
  }

  /** Goes to the end and follows it again (the button, a sent message). */
  jump(behavior: ScrollBehavior) {
    this.following = true;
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
