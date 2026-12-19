/**
 * The activity vocabulary (openspec activity-loaders D2): which loader each state of the app
 * shows, and at what size, in one place, so the same wait looks the same everywhere. One loading
 * animation shows for every wait (Deriva by default; Settings → Appearance → Loading animation
 * picks another), except speech, which keeps its signal bars. The page keeps the choice on
 * `:root[data-loader]` (theme/appearance.ts), read here as `ui/motion.ts` reads the motion level.
 */
import { h } from './h';
import { elapsed, LOADER_KINDS, loader, type LoaderKind, type SvgLoaderKind } from './loader';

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

/** The size each state's loader shows at: the place's own, whichever animation is chosen. */
export const SIZE: Record<ActivityState, number> = { waiting: 20, thinking: 16, tool: 16, task: 14, loading: 16, machine: 16, audio: 16 };

/** The setting: which loading animation shows. */
export type IndicatorStyle = SvgLoaderKind;

/** The owner's choice (18/12): Deriva, the dots that leave a grid, turn once and settle. */
export const DEFAULT_STYLE: IndicatorStyle = 'drift';

/** The choices, the default first. */
export const INDICATOR_STYLES: readonly IndicatorStyle[] = LOADER_KINDS;

/** The kind a state shows under `style`. Pure, for the tests. Speech keeps its bars: they mean a voice. */
export function loaderFor(state: ActivityState, style: IndicatorStyle): LoaderKind {
  return state === 'audio' ? 'signal' : style;
}

/** The size a state's loader shows at. */
export function sizeFor(state: ActivityState): number {
  return SIZE[state];
}

/** The style the page applies; Deriva when none is set (the small windows, tests). */
export function indicatorStyle(): IndicatorStyle {
  const value = typeof document === 'undefined' ? undefined : document.documentElement.dataset.loader;
  return (INDICATOR_STYLES as readonly string[]).includes(value ?? '') ? (value as IndicatorStyle) : DEFAULT_STYLE;
}

/** The loader for `state`, at its size unless `size` is given. */
export function activity(state: ActivityState, size?: number): HTMLElement {
  const style = indicatorStyle();
  return loader(loaderFor(state, style), size ?? sizeFor(state));
}

/**
 * A loader, then words that shimmer while the wait lasts ("Thinking…"), then, after ten seconds,
 * how long it has been. `since` is when the wait began (epoch ms); without it, no count.
 */
export function activityLine(state: ActivityState, words: (Node | string)[], since?: number): HTMLElement {
  return h('span', { class: 'ld-line' }, activity(state), h('span', { class: 'shimmer' }, ...words), since === undefined ? null : elapsed(since));
}
