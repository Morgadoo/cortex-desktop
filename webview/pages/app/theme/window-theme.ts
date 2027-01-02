/**
 * The window's own theme, which the toolkit draws native controls with: the open list of a
 * `<select>`, scrollbars of popups. On Linux WebKitGTK hands those to GTK, which follows the
 * window's theme and not the page's `color-scheme`, so a dark page showed a light list. Setting it
 * here keeps the two in step. On Linux GTK applies it to every window of the app.
 *
 * Linux only: WebView2 and WKWebView draw those popups from the page's `color-scheme`, and there the
 * window theme is what the tray icon follows to match the taskbar or menu bar.
 */
import { invoke } from '../core/call';
import { appImageSystemTheme, type Theme } from './stored-theme';

/** The window theme for a chosen theme; `null` lets the window follow the OS. */
export function windowTheme(theme: Theme): 'light' | 'dark' | null {
  return theme === 'system' ? appImageSystemTheme() : theme;
}

/**
 * Gives this window the native theme of `theme`, quietly. Sent every time, not only on a change:
 * when the OS theme changes, the toolkit takes it over the forced one, and this puts it back.
 */
export function syncWindowTheme(theme: Theme): void {
  if (!navigator.userAgent.includes('Linux')) return;
  // Cosmetic: outside a Tauri webview, or if refused, the page keeps its own colours.
  invoke('plugin:window|set_theme', { value: windowTheme(theme) }).catch(() => undefined);
}
