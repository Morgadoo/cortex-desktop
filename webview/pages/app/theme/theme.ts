/** The light, dark or system theme: what is stored, and applying it with the accent and background tuned to it. */
import { applyAppearance } from './appearance';
import { isDark, type Theme, themePref } from './stored-theme';
import { syncWindowTheme } from './window-theme';

export type { Theme };

export function applyTheme(theme: Theme) {
  document.documentElement.dataset.theme = isDark(theme) ? 'dark' : 'light';
  syncWindowTheme(theme);
  // The accent and background are tuned per theme, so they follow it.
  applyAppearance();
}

export function storedTheme(): Theme {
  return themePref.get();
}

export function setTheme(theme: Theme) {
  // Not persisted when storage is unavailable, still applied.
  themePref.set(theme);
  applyTheme(theme);
}
