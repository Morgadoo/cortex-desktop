/**
 * Gives the focus back to the control a page was left from, once the page has drawn it again.
 * A key or a click before that means the person has gone on, and the focus stays with them.
 */
export class ReturnFocus<T> {
  private timer: ReturnType<typeof setTimeout> | null = null;
  private readonly moved = () => {
    this.forgotten();
    this.stop();
  };

  /**
   * `restore` focuses the target, or answers `false` while what it needs is still loading; the
   * next `drawn()` tries again. `forgotten` hears when the target will not be used again.
   */
  constructor(
    private target: T | null,
    private restore: (target: T) => boolean,
    private forgotten: () => void
  ) {
    if (!target) return;
    document.addEventListener('keydown', this.moved, true);
    document.addEventListener('pointerdown', this.moved, true);
  }

  /** The page was drawn: try once the home screen has focused its message box, which it does in a task of its own. */
  drawn() {
    if (!this.target || this.timer !== null) return;
    this.timer = setTimeout(() => {
      this.timer = setTimeout(() => {
        this.timer = null;
        if (!this.target || !this.restore(this.target)) return;
        this.forgotten();
        this.stop();
      });
    });
  }

  stop() {
    this.target = null;
    if (this.timer !== null) clearTimeout(this.timer);
    this.timer = null;
    document.removeEventListener('keydown', this.moved, true);
    document.removeEventListener('pointerdown', this.moved, true);
  }
}
