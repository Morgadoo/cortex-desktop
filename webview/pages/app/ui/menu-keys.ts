/**
 * What a key does in an open menu: close it, move to another entry, open or leave a submenu.
 * `overlay.ts → popover` applies the answer to the page; this part has no DOM, so it is tested.
 */

/** Where the focus is when the key is pressed. */
export interface MenuFocus {
  /** The focused entry among the entries of its list (the menu, or the open submenu); -1 if none. */
  index: number;
  /** How many entries that list has. */
  count: number;
  /** The focus is in a submenu (the + menu's flyout). */
  inSub: boolean;
  /** The focused entry opens a submenu. */
  onSub: boolean;
  /** The focus is in a text field, which keeps ← and → for its caret. */
  inText: boolean;
}

export type MenuAction = { kind: 'close' } | { kind: 'move'; index: number } | { kind: 'openSub' } | { kind: 'leaveSub' };

export function menuKey(key: string, f: MenuFocus): MenuAction | null {
  if (key === 'Escape') return { kind: 'close' };
  if (!f.count) return null;
  switch (key) {
    case 'ArrowDown':
      return { kind: 'move', index: f.index < 0 ? 0 : (f.index + 1) % f.count };
    case 'ArrowUp':
      return { kind: 'move', index: f.index < 0 ? f.count - 1 : (f.index - 1 + f.count) % f.count };
    case 'Home':
      return f.inText ? null : { kind: 'move', index: 0 };
    case 'End':
      return f.inText ? null : { kind: 'move', index: f.count - 1 };
    case 'ArrowRight':
      return !f.inText && f.onSub ? { kind: 'openSub' } : null;
    case 'ArrowLeft':
      return !f.inText && f.inSub ? { kind: 'leaveSub' } : null;
    default:
      return null;
  }
}
