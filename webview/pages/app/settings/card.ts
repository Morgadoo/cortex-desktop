/**
 * The shape of a settings card as the dialog draws it: each module of `settings/` exports its
 * cards keyed by the schema's setting id, and `cards.ts` gathers them. Types only, so the modules
 * do not import the registry that imports them.
 */
import type { SettingId } from '../core/generated/settings';

/** What a card function draws: cards, rows (`.setting-row`, grouped into one card), or nothing. */
export type Drawn = Node | null | (Node | null)[];

/** What the cards of one section share while it is drawn. */
export interface CardContext {
  /** Data several cards need (the app settings, the audio form), loaded once per drawing. */
  once<T>(key: string, load: () => Promise<T>): Promise<T>;
  /** Draws the section again, for a choice that changes how the others look (the theme). */
  redraw(): void;
  /** Closes Settings, for a card that leads somewhere else (the welcome). */
  close(): void;
}

/** A setting's card, or the setting whose card draws it as one of its rows. */
export type Card = ((ctx: CardContext) => Drawn | Promise<Drawn>) | { within: SettingId };

/** A module's cards: only ids the schema declares, which `cards.ts` checks are all there. */
export type Cards = Partial<Record<SettingId, Card>>;
