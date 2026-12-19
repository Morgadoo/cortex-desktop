/** The Tauri IPC globals the pages reach through shared/tauri.ts, and the types they use. */

declare global {
  type TauriInvokeArgs = Record<string, unknown>;

  type TauriInvoke = <T = unknown>(command: string, args?: TauriInvokeArgs) => Promise<T>;

  type TauriUnlisten = () => void;

  type TauriListen = (event: string, handler: (event: { payload?: unknown }) => void) => Promise<TauriUnlisten>;

  /**
   * Tauri IPC globals. `__TAURI_INTERNALS__` is absent outside a Tauri webview, and `__TAURI__`
   * exists only because `withGlobalTauri` is set in tauri.conf.json. Every member is optional, so
   * callers must fall back from the first to the second and handle neither being present.
   */
  interface Window {
    __TAURI_INTERNALS__?: {
      invoke?: TauriInvoke;
      event?: {
        listen?: TauriListen;
      };
    };
    __TAURI__?: {
      core?: {
        invoke?: TauriInvoke;
      };
      event?: {
        listen?: TauriListen;
      };
      window?: {
        getCurrentWindow?: () => {
          onFocusChanged?: (handler: (event: { payload: boolean }) => void) => Promise<TauriUnlisten>;
        };
      };
    };
  }
}

export {};
