/**
 * The window's own theme, which the toolkit draws native controls with: the open list of a
 * `<select>`, scrollbars of popups. On Linux WebKitGTK hands those to GTK, which follows the
 * window's theme and not the page's `color-scheme`, so a dark page showed a light list. Setting it
 * here keeps the two in step. On Linux GTK applies it to every window of the app.
 */
import { invoke } from '../core/call';
import type { Theme } from './stored-theme';

/** The window theme for a chosen theme; `null` lets the window follow the OS. */
export function windowTheme(theme: Theme): 'light' | 'dark' | null {
  return theme === 'system' ? null : theme;
}

let sent: 'light' | 'dark' | null | undefined;

/** Gives this window the native theme of `theme`; only when it changed, and quietly. */
export function syncWindowTheme(theme: Theme): void {
  const value = windowTheme(theme);
  if (value === sent) return;
  sent = value;
  // Cosmetic: outside a Tauri webview, or if refused, the page keeps its own colours.
  invoke('plugin:window|set_theme', { value }).catch(() => {
    sent = undefined;
  });
}
