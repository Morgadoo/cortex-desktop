/**
 * Roles and names a screen reader needs that the page's markup does not carry by itself: the
 * ARIA roles of a menu drawn with the app's menu classes, and the name of a button that shows
 * only an icon. The decisions are pure (tested in Node); `menuRoles` applies them to the DOM.
 */

/** What the role decision looks at in one element. */
export interface MenuNode {
  tag: string;
  classes: string[];
  type?: string | null;
  role?: string | null;
}

/**
 * The ARIA role an element inside a popover menu should have, or null to leave it alone. A
 * switch in a menu becomes a checkable entry (its row, a label, steps aside); an entry that
 * opens a submenu stays an entry.
 */
export function menuRoleFor(node: MenuNode): string | null {
  const has = (c: string) => node.classes.includes(c);
  const tag = node.tag.toLowerCase();
  if (tag === 'input') return node.type === 'checkbox' && has('switch') ? 'menuitemcheckbox' : null;
  // An author's own role (a tab, an option) wins over the class.
  if (node.role && node.role !== 'switch') return null;
  if (has('menu') || has('flyout')) return 'menu';
  if (has('menu-sep')) return 'separator';
  if (has('menu-heading') || has('menu-note')) return 'presentation';
  if (has('menu-item')) return tag === 'label' ? 'none' : 'menuitem';
  return null;
}

const MENU_PARTS = '.menu, .flyout, .menu-item, .menu-sep, .menu-heading, .menu-note, input.switch';

/** Gives a popover's menu its roles; does nothing when `root` holds no `.menu`. */
export function menuRoles(root: Element): void {
  if (!root.matches('.menu') && !root.querySelector('.menu')) return;
  const parts = [...(root.matches(MENU_PARTS) ? [root] : []), ...root.querySelectorAll(MENU_PARTS)];
  for (const el of parts) {
    const role = menuRoleFor({ tag: el.tagName, classes: [...el.classList], type: el.getAttribute('type'), role: el.getAttribute('role') });
    if (role && el.getAttribute('role') !== role) el.setAttribute('role', role);
    if (el.classList.contains('has-sub') && !el.hasAttribute('aria-haspopup')) el.setAttribute('aria-haspopup', 'menu');
  }
}

/** What `h()` gets as a child. */
type ChildLike = { textContent: string | null } | string | null | undefined | false;

/**
 * The `aria-label` a button built by `h()` should get: its `title` when it has one, no label of
 * its own, and no text (only icons), so the tooltip is also its name. Null otherwise: a button
 * with visible text is named by that text.
 */
export function iconOnlyLabel(tag: string, attrs: Record<string, unknown>, children: (ChildLike | ChildLike[])[]): string | null {
  if (tag !== 'button') return null;
  const title = attrs.title;
  if (typeof title !== 'string' || !title.trim() || attrs['aria-label'] != null) return null;
  const hasText = children.flat().some((c) => (typeof c === 'string' ? c.trim() !== '' : c ? Boolean(c.textContent?.trim()) : false));
  return hasText ? null : title;
}

/** How long the region stays empty before new text, so the same sentence twice is read twice. */
const ANNOUNCE_DELAY_MS = 60;

/**
 * Says `text` (already in the interface's language) to a screen reader, politely and once: a
 * visually hidden status region, never the streamed words themselves ("Answer ready", D9).
 */
export function announce(text: string): void {
  let region = document.getElementById('cortex-announcer');
  if (!region) {
    region = document.createElement('div');
    region.id = 'cortex-announcer';
    region.className = 'sr-only no-translate';
    region.setAttribute('role', 'status');
    region.setAttribute('aria-live', 'polite');
    document.body.append(region);
  }
  region.textContent = '';
  const target = region;
  setTimeout(() => (target.textContent = text), ANNOUNCE_DELAY_MS);
}
