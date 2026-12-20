/**
 * Preferences kept in this window's local storage: per-device conveniences such as a sort order,
 * a dismissed banner or a voice setting. Settings that must follow the user or survive a reset
 * belong in Rust (chat/*.json); these do not.
 *
 * Storage can be missing or full (a private window, a locked-down profile). Every read here then
 * gives the fallback and every write is dropped, so a preference can never break the page.
 *
 * Keys are part of what users have saved: renaming one resets that preference for everyone.
 */

export interface Pref<T> {
  get(): T;
  /** Saves the value; false when storage refused it (it is then kept nowhere). */
  set(value: T): boolean;
}

function read(key: string): string | null {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}

function write(key: string, value: string | null): boolean {
  try {
    if (value === null) localStorage.removeItem(key);
    else localStorage.setItem(key, value);
    return true;
  } catch {
    // A convenience only: callers that must tell the user check the result.
    return false;
  }
}

/** A switch, stored as `on` or `off`; anything else (or nothing) reads as `fallback`. */
export function flag(key: string, fallback: boolean): Pref<boolean> {
  return {
    get: () => {
      const v = read(key);
      return v === 'on' ? true : v === 'off' ? false : fallback;
    },
    set: (on) => write(key, on ? 'on' : 'off'),
  };
}

/** One of a fixed set of strings; anything else reads as `fallback`. */
export function choice<T extends string>(key: string, options: readonly T[], fallback: T): Pref<T> {
  return {
    get: () => {
      const v = read(key);
      return options.includes(v as T) ? (v as T) : fallback;
    },
    set: (value) => write(key, value),
  };
}

/** Free text, or `null` when unset; setting `null` removes it. */
export function textPref(key: string): Pref<string | null> {
  return { get: () => read(key), set: (value) => write(key, value) };
}

/** A number; a missing or non-numeric value reads as `fallback`. */
export function number(key: string, fallback: number): Pref<number> {
  return {
    get: () => {
      const v = read(key);
      const n = v === null || v.trim() === '' ? NaN : Number(v);
      return Number.isFinite(n) ? n : fallback;
    },
    set: (value) => write(key, String(value)),
  };
}

/**
 * A JSON value. A missing or unreadable value reads as `fallback()`; for objects, saved fields
 * are laid over the fallback's, so a field added later gets its default.
 */
export function json<T>(key: string, fallback: () => T): Pref<T> {
  return {
    get: () => {
      const v = read(key);
      if (v === null) return fallback();
      try {
        const parsed = JSON.parse(v) as unknown;
        const base = fallback();
        if (isPlainObject(base) && isPlainObject(parsed)) return { ...base, ...parsed } as T;
        return parsed === null || parsed === undefined ? base : (parsed as T);
      } catch {
        return fallback();
      }
    },
    set: (value) => write(key, JSON.stringify(value)),
  };
}

function isPlainObject(v: unknown): v is Record<string, unknown> {
  return typeof v === 'object' && v !== null && !Array.isArray(v);
}

// Preferences more than one module reads, declared once.

/** The Code pillar: the folder new sessions work in. */
export const workdir = textPref('workdir');

/**
 * Settings → Show advanced options (at the foot of the navigation): off by default. What only someone curious about
 * the machinery wants (the token counter in a chat's header, a Code session's Debug panel) is
 * shown only while it is on. Further advanced controls belong behind this same switch.
 */
export const showAdvanced = flag('cortex.showAdvanced', false);

export const highlightCode = flag('cortex.highlightCode', true);

/** Settings → Appearance: the "AI can make mistakes" note under the message box. Off by default (owner, 20/12/2026). */
export const showDisclaimer = flag('cortex.chat.showDisclaimer', false);

/**
 * Whether the agent wizard may put a description's unclear hints ("messages") to the local model
 * the app already serves (R6.7); off, only the keyword lists decide. Never the cloud either way.
 */
export const agentNeedsLocalModel = flag('cortex.agentNeedsLocalModel', true);

/**
 * Whether an agent's live screen opens by itself when its page shows the machine running (R6.5):
 * off by default, so the stream runs only when asked. An advanced option in the Machine section.
 */
export const agentScreenOpensByItself = flag('cortex.agentScreenOpensByItself', false);

/**
 * "I'm a programmer", from the welcome's last step or Settings → Profile: off by default. The
 * sidebar and Ctrl+K show the Code pillar when it is on (`core/pillars.ts → codeVisible`).
 */
export const programmer = flag('cortex.programmer', false);

/**
 * Whether the Activity list approves simple steps from its row (R6.18); off, every approval row
 * opens its card. Irreversible steps always open their card.
 */
export const approveFromActivity = flag('cortex.approveFromActivity', true);

/**
 * Whether the window lists runs started outside it (R6.25): `cortex-desktop -p`, the terminal
 * chat. Off, they are still recorded, only not shown.
 */
export const showOutsideRuns = flag('cortex.showOutsideRuns', true);
export const approveOutsideRuns = flag('cortex.approveOutsideRuns', true);

/**
 * The Hoje start screen's optional sections (Settings → Appearance, advanced): today's runs and
 * events, the active projects and the recent results. All on by default; "Needs you" always shows.
 */
export const homeShowsToday = flag('cortex.home.today', true);
export const homeShowsProjects = flag('cortex.home.projects', true);
export const homeShowsResults = flag('cortex.home.results', true);
export const homeShowsDays = flag('cortex.home.days', true);
/**
 * Whether "Turn off Private" in a "Not sent" card also sends the message (audit C10). Off: it
 * only turns Privado off, and the card then offers "Send to" the named provider.
 */
export const privateOffSends = flag('cortex.privateOffSends', false);

/** Hoje's "Tomorrow" (audit M1): on by default; it shows only when tomorrow has something. */
export const homeShowsTomorrow = flag('cortex.home.tomorrow', true);

/**
 * Where a project's page opens (R4.11): at its overview by default; on, at its notebook, as before
 * tasks existed. An advanced option in the project's settings.
 */
export const projectOpensAtNotebook = flag('cortex.project.opensAtNotebook', false);

export const suggestActions = flag('cortex.suggestActions', true);
