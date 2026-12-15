/**
 * Light or dark for the small windows (quick ask, dictation, recording): the theme chosen in the
 * main window's Settings → Appearance, read from the local storage they share, and the OS
 * preference while that choice is "system". Loaded from <head> so `data-theme` is set before
 * first paint.
 */
import { isDark, THEME_KEY, themePref } from './app/theme/stored-theme';

(function () {
  const apply = () => {
    document.documentElement.dataset.theme = isDark(themePref.get()) ? 'dark' : 'light';
  };

  apply();
  window.matchMedia('(prefers-color-scheme: dark)').addEventListener('change', apply);
  // Fired in the other windows of the origin when the main window saves a new choice.
  window.addEventListener('storage', (event) => {
    if (event.key === THEME_KEY || event.key === null) apply();
  });
  // The pills stay loaded while hidden; reading again when shown covers a missed event.
  window.addEventListener('focus', apply);
})();
