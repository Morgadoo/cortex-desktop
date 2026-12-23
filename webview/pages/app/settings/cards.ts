/**
 * Which function draws each setting of the schema, and drawing a section's settings in schema
 * order. Keyed by the generated `SettingId`, so a setting added to the schema without a card, or
 * a card for an id the schema lacks, is a type error.
 */
import { h } from '../ui/h';
import { card } from '../ui/ui';
import { activityLogCards } from './activity-log';
import { appearanceCards } from './appearance';
import { audioCards } from './audio';
import type { Card, CardContext, Drawn } from './card';
import { generalCards } from './general';
import { homeCards } from './home';
import { permissionCards } from './permissions';
import { profileCards } from './profile';
import { providerCards } from './providers';
import type { SettingId } from './schema';
import { updateCards } from './updates';

export const CARDS: Record<SettingId, Card> = {
  ...profileCards,
  ...activityLogCards,
  ...appearanceCards,
  ...homeCards,
  ...providerCards,
  ...audioCards,
  ...permissionCards,
  ...generalCards,
  ...updateCards,
};

/** Whether a setting has a card or a row of its own, rather than a place in another's card. */
export const drawnApart = (id: SettingId): boolean => typeof CARDS[id] === 'function';

/** A context for one drawing: shared data is loaded once, `redraw` draws everything again. */
export function cardContext(redraw: () => void, close: () => void): CardContext {
  const loaded = new Map<string, Promise<unknown>>();
  return {
    once<T>(key: string, load: () => Promise<T>): Promise<T> {
      let pending = loaded.get(key);
      if (!pending) {
        pending = load();
        loaded.set(key, pending);
      }
      return pending as Promise<T>;
    },
    redraw,
    close,
  };
}

/** One setting's card; a card that fails says so in its place, and the others still draw. */
export async function drawCard(id: SettingId, ctx: CardContext): Promise<Drawn> {
  const entry = CARDS[id];
  // Drawn as a row of another setting's card.
  if (typeof entry !== 'function') return null;
  try {
    return await entry(ctx);
  } catch (e) {
    return card(h('p', { class: 'error-text' }, String(e)));
  }
}

/**
 * Appends the settings' cards in order, the first element of each marked with its id
 * (`data-setting`). Rows (`.setting-row`) that follow each other are put in one card, so switches
 * from different places sit together as they used to.
 */
export async function drawSettings(content: HTMLElement, ids: readonly SettingId[], ctx: CardContext): Promise<void> {
  let rows: HTMLElement | null = null;
  for (const id of ids) {
    const drawn = await drawCard(id, ctx);
    let first = true;
    for (const node of [drawn].flat()) {
      if (!node) continue;
      // Where the search and `openSettings(…, focus)` scroll to, whatever the interface language.
      if (first && node instanceof HTMLElement) node.dataset.setting = id;
      first = false;
      if (node instanceof HTMLElement && node.classList.contains('setting-row')) {
        if (!rows) {
          rows = card();
          content.append(rows);
        }
        rows.append(node);
      } else {
        rows = null;
        content.append(node);
      }
    }
  }
}
