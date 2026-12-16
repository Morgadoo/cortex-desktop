/**
 * Cortex desktop: the quick-ask window.
 *
 * Takes a question and hands it to the main window via `inject_search`, then hides itself; the
 * main window starts a new conversation with it.
 */
import { logError } from '../shared/logger';
import { tauriInvoke } from '../shared/tauri';
import { LANGUAGE_KEY, wantedLanguage } from './app/core/i18n';

/** The window's text, in English as search.html has it. Listed in the interface's string catalog. */
const TEXT = {
  placeholder: 'Ask anything…',
  field: 'Ask Cortex',
  askHint: 'Ask (Enter)',
  ask: 'Ask',
};

document.addEventListener('DOMContentLoaded', () => {
  const searchInput = document.getElementById('search') as HTMLInputElement;
  const hint = document.getElementById('hint') as HTMLElement;
  const pill = document.getElementById('pill') as HTMLElement;
  const askButton = document.getElementById('ask') as HTMLButtonElement;

  /*
   * The window's text in the interface's language. This page is not the app's, so the app's
   * translation layer does not run here; it asks for its own few strings instead. Without a
   * translation (English, or a language not shipped) the English text stays.
   */
  let shownLanguage = '';
  const applyLanguage = async () => {
    const code = wantedLanguage();
    if (code === shownLanguage) return;
    shownLanguage = code;
    let known: Record<string, string> = {};
    if (code && code !== 'en') {
      try {
        known = await tauriInvoke<Record<string, string>>('chat_ui_translations_of', { code, strings: Object.values(TEXT) });
      } catch (error) {
        logError('could not load the quick-ask translations:', error);
      }
    }
    // A newer choice was made while this one loaded.
    if (code !== shownLanguage) return;
    const text = (english: string) => known[english] ?? english;
    searchInput.placeholder = text(TEXT.placeholder);
    searchInput.setAttribute('aria-label', text(TEXT.field));
    askButton.title = text(TEXT.askHint);
    askButton.setAttribute('aria-label', text(TEXT.ask));
  };
  void applyLanguage();
  // Fired here when the main window saves another language; the pill stays loaded while hidden.
  window.addEventListener('storage', (event) => {
    if (event.key === LANGUAGE_KEY || event.key === null) void applyLanguage();
  });

  const showError = (message: string) => {
    hint.textContent = message;
    hint.hidden = false;
  };

  const clearError = () => {
    hint.textContent = '';
    hint.hidden = true;
  };

  /*
   * The window is only hidden between uses, and the OS might show the last frame it drew as soon as
   * it is shown again, resulting in a flicker. So the pill is put away (invisible, field emptied)
   * and that state is painted *before* the window hides; the next show then starts from an empty
   * frame and fades in, instead of flashing the old pill and restarting the animation over it.
   */
  let hiding = false;

  const nextFrame = () =>
    new Promise<void>((resolve) => {
      requestAnimationFrame(() => resolve());
      // rAF can stall if the window is already occluded; never let that block hiding.
      setTimeout(resolve, 50);
    });

  const hide = async () => {
    if (hiding) return;
    hiding = true;
    pill.classList.remove('appearing');
    pill.classList.add('stowed');
    searchInput.value = '';
    clearError();
    try {
      // One frame to apply the change, one to be sure it has reached the screen.
      await nextFrame();
      await nextFrame();
      // Shown again meanwhile (the shortcut right after closing): stay open.
      if (!pill.classList.contains('stowed')) return;
      await tauriInvoke('hide_search');
    } catch (error) {
      logError('could not hide search:', error);
      reveal();
    } finally {
      hiding = false;
    }
  };

  /** Fade the pill in, once per show: only from the put-away state. */
  const reveal = () => {
    searchInput.focus();
    if (!pill.classList.contains('stowed')) return;
    clearError();
    pill.classList.remove('stowed');
    pill.classList.add('appearing');
  };

  reveal();

  window.addEventListener('focus', reveal);
  document.addEventListener('visibilitychange', () => {
    if (document.visibilityState === 'visible') reveal();
  });

  searchInput.addEventListener('input', clearError);

  const ask = async () => {
    const query = searchInput.value.trim();
    if (!query) {
      return;
    }
    try {
      await tauriInvoke('inject_search', { query });
    } catch (error) {
      // Left open on failure, so the question is not lost to a window that vanishes.
      showError(String(error));
      return;
    }
    await hide();
  };

  // Keep the caret in the field: clicking the button must not take focus from it.
  askButton.addEventListener('mousedown', (e) => e.preventDefault());
  askButton.addEventListener('click', () => {
    searchInput.focus();
    void ask();
  });

  searchInput.addEventListener('keydown', async (e) => {
    if (e.key === 'Enter') {
      await ask();
    } else if (e.key === 'Escape') {
      await hide();
    }
  });

  window.addEventListener('blur', () => void hide());
});
