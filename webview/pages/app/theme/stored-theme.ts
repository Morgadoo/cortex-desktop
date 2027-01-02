/**
 * The chosen theme as stored: light, dark or follow the system. Its own module so the small
 * windows (quick ask, dictation, recording) can follow it without loading the appearance code.
 */
import { choice } from '../core/prefs';

export type Theme = 'light' | 'dark' | 'system';

/** The local-storage key the choice is kept under; other windows watch it change. */
export const THEME_KEY = 'theme';

/** Unset or unreadable storage follows the system. */
export const themePref = choice<Theme>(THEME_KEY, ['light', 'dark', 'system'], 'system');

/** Without a desktop portal, WebKit's media query follows our own GTK overrides. */
export function appImageSystemTheme(): 'dark' | 'light' | null {
  const dark = (window as { cortexSystemDark?: boolean }).cortexSystemDark;
  return dark === undefined ? null : dark ? 'dark' : 'light';
}

/** Whether `theme` shows dark now. */
export function isDark(theme: Theme): boolean {
  if (theme !== 'system') return theme === 'dark';
  const system = appImageSystemTheme();
  return system ? system === 'dark' : window.matchMedia('(prefers-color-scheme: dark)').matches;
}
