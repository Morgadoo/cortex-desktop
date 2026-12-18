/**
 * The Tauri invoke entry point, resolved once for every bundled script.
 *
 * `__TAURI_INTERNALS__` is the current API; `__TAURI__.core` is the `withGlobalTauri` surface and
 * exists as a fallback. Rejects rather than throwing when neither is present, so a caller outside a
 * Tauri webview gets a rejected promise instead of a synchronous exception.
 */
export function tauriInvoke<T = unknown>(command: string, args?: TauriInvokeArgs): Promise<T> {
  if (window.__TAURI_INTERNALS__?.invoke) {
    return window.__TAURI_INTERNALS__.invoke<T>(command, args);
  }
  if (window.__TAURI__?.core?.invoke) {
    return window.__TAURI__.core.invoke<T>(command, args);
  }
  return Promise.reject(new Error('Tauri invoke API not available'));
}

/**
 * Subscribes to a Rust event; resolves to the unsubscribe function. Outside a Tauri webview it
 * resolves to a function that does nothing.
 */
export function listen<T>(event: string, handler: (payload: T) => void): Promise<() => void> {
  const listener = window.__TAURI__?.event?.listen ?? window.__TAURI_INTERNALS__?.event?.listen;
  if (!listener) return Promise.resolve(() => {});
  return listener(event, (e) => handler(e.payload as T));
}

/**
 * Calls `handler` when this window gains or loses the focus, from Tauri's own window events: unlike
 * the page's `focus` and `blur`, they do not fire when the focus moves into a frame of the page.
 * Outside a Tauri webview, falls back to the page's events. Resolves to the unsubscribe function.
 */
export function onWindowFocus(handler: (focused: boolean) => void): Promise<() => void> {
  const current = window.__TAURI__?.window?.getCurrentWindow?.();
  if (current?.onFocusChanged) return current.onFocusChanged((e) => handler(Boolean(e.payload)));
  const on = () => handler(true);
  const off = () => handler(false);
  window.addEventListener('focus', on);
  window.addEventListener('blur', off);
  return Promise.resolve(() => {
    window.removeEventListener('focus', on);
    window.removeEventListener('blur', off);
  });
}
