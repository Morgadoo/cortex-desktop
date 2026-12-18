/**
 * The activity vocabulary (openspec activity-loaders D2): which loader each state of the app
 * shows, in one place, so the same wait looks the same everywhere. The "Indicator style"
 * setting (Appearance, advanced) can put one kind everywhere instead; the page keeps the choice
 * on `:root[data-loader]` (theme/appearance.ts), read here as `ui/motion.ts` reads the motion level.
 */
import { h } from './h';
import { elapsed, LOADER_KINDS, loader, type LoaderKind } from './loader';

/** What the app is waiting on. */
export type ActivityState =
  /** A reply was asked for and nothing has come back yet. */
  | 'waiting'
  /** The model thinks, or works between two steps. */
  | 'thinking'
  /** A tool call runs. */
  | 'tool'
  /** A task, chat or sub-agent works elsewhere: the sidebar, the board, Atividade. */
  | 'task'
  /** A panel or list fetches what it shows. */
  | 'loading'
  /** A machine or a connection starts. */
  | 'machine'
  /** Speech is heard or transcribed. */
  | 'audio';

/** The Automático mapping: one kind per state, and the size it shows at by default. */
export const AUTOMATIC: Record<ActivityState, { kind: LoaderKind; size: number }> = {
  waiting: { kind: 'sigma', size: 32 },
  thinking: { kind: 'glyph', size: 16 },
  tool: { kind: 'orbit', size: 16 },
  task: { kind: 'pulse', size: 14 },
  loading: { kind: 'pulse', size: 16 },
  machine: { kind: 'halo', size: 16 },
  audio: { kind: 'signal', size: 16 },
};

/** The setting: Automático, or one kind for every state. */
export type IndicatorStyle = 'auto' | LoaderKind;

export const INDICATOR_STYLES: readonly IndicatorStyle[] = ['auto', ...LOADER_KINDS];

/** The kind a state shows under `style`. Pure, for the tests. */
export function loaderFor(state: ActivityState, style: IndicatorStyle): LoaderKind {
  return style === 'auto' ? AUTOMATIC[state].kind : style;
}

/**
 * The size a state's loader shows at. A single kind chosen for everything keeps the line's own
 * size, so the signature Sigma of "waiting" does not grow a sidebar row, and the reverse.
 */
export function sizeFor(state: ActivityState, style: IndicatorStyle): number {
  if (style === 'auto' || state !== 'waiting') return AUTOMATIC[state].size;
  return style === 'sigma' ? AUTOMATIC.waiting.size : 16;
}

/** The style the page applies; Automático when none is set (the small windows, tests). */
export function indicatorStyle(): IndicatorStyle {
  const value = typeof document === 'undefined' ? undefined : document.documentElement.dataset.loader;
  return (INDICATOR_STYLES as readonly string[]).includes(value ?? '') ? (value as IndicatorStyle) : 'auto';
}

/** The loader for `state`, at its size unless `size` is given. */
export function activity(state: ActivityState, size?: number): HTMLElement {
  const style = indicatorStyle();
  return loader(loaderFor(state, style), size ?? sizeFor(state, style));
}

/**
 * A loader, then words that shimmer while the wait lasts ("Thinking…"), then, after ten seconds,
 * how long it has been. `since` is when the wait began (epoch ms); without it, no count.
 */
export function activityLine(state: ActivityState, words: (Node | string)[], since?: number): HTMLElement {
  return h('span', { class: 'ld-line' }, activity(state), h('span', { class: 'shimmer' }, ...words), since === undefined ? null : elapsed(since));
}
