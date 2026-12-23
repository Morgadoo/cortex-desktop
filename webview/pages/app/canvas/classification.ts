/**
 * An artifact's classification (R5.10): which models may read it. The four levels with their
 * names, the "Classification" entries the artifact panel's menu and the gallery card's menu show
 * (the current level checked), the badge a confidential or restricted artifact carries, and the
 * one call that changes it (`chat_set_artifact_classification`, no new version).
 */
import { call } from '../core/call';
import type { Classification } from '../core/generated/ipc';
import { showAdvanced } from '../core/prefs';
import { h } from '../ui/h';
import { icon } from '../ui/icons';

/** The levels, from the most open to the most closed. */
export const CLASSIFICATIONS: readonly Classification[] = ['public', 'internal', 'confidential', 'restricted'];

/** Each level's name as the interface shows it (translated on the page). */
export const CLASSIFICATION_LABEL: Record<Classification, string> = {
  public: 'Public',
  internal: 'Internal',
  confidential: 'Confidential',
  restricted: 'Restricted',
};

/** Whether the level keeps the artifact on this computer, so it carries a badge. */
export function staysHere(c: Classification | undefined): boolean {
  return c === 'confidential' || c === 'restricted';
}

/**
 * The small badge of a confidential or restricted artifact; nothing for the other levels. `compact`
 * shows the shield alone, named by its tooltip, for a crowded header.
 */
export function classificationBadge(c: Classification | undefined, compact = false): HTMLElement | null {
  if (!c || !staysHere(c)) return null;
  const label = CLASSIFICATION_LABEL[c];
  if (compact) return h('span', { class: `classification-badge compact level-${c}`, title: label, 'aria-label': label, role: 'img' }, icon('shield', 14));
  return h('span', { class: `classification-badge level-${c}`, title: 'Stays on this computer' }, icon('shield', 12), h('span', {}, label));
}

/**
 * Whether a menu has the classification: it is for those who asked for advanced options, and for whoever has
 * something already marked, who would otherwise have no way to change it.
 */
export function classifies(current: Classification | undefined): boolean {
  return showAdvanced.get() || (current !== undefined && current !== 'internal');
}

/** Sets artifact `id`'s classification; false when it failed (the error is already shown). */
export async function setClassification(id: string, c: Classification): Promise<boolean> {
  try {
    await call('chat_set_artifact_classification', { id, classification: c });
    return true;
  } catch {
    return false;
  }
}

/**
 * The menu's "Classification" heading and one entry per level, the current one checked.
 * `choose` runs after the menu is closed (`close`).
 */
export function classificationItems(current: Classification | undefined, close: () => void, choose: (c: Classification) => void): HTMLElement[] {
  return [
    h('div', { class: 'menu-heading' }, 'Classification'),
    ...CLASSIFICATIONS.map((c) => {
      const mark = icon('check', 15);
      if (c !== current) mark.style.visibility = 'hidden';
      return h(
        'button',
        {
          class: `menu-item${c === current ? ' selected' : ''}`,
          role: 'menuitemradio',
          'aria-checked': String(c === current),
          on: {
            click: () => {
              close();
              if (c !== current) choose(c);
            },
          },
        },
        mark,
        h('span', {}, CLASSIFICATION_LABEL[c])
      );
    }),
  ];
}
