/**
 * The messages between the page and the document editor's frame. The frame is sandboxed (no
 * IPC, no network), so these are the only way in and out: Markdown text, command ids, a link
 * address and colours, never code or HTML. Each side checks every message (`fromFrame`,
 * `toFrame`) before using it, because a message event can come from anywhere.
 */
import { COMMAND_IDS, type CommandId } from './commands';

/** The app's colours the frame paints with, as CSS custom properties (`--text`, `--bg`…). */
export type Theme = Record<string, string>;

export type ToFrame =
  | { type: 'load'; markdown: string; theme: Theme; dark: boolean; dir: 'ltr' | 'rtl' }
  | { type: 'command'; id: CommandId; href?: string }
  | { type: 'focus' }
  /** Send the document now (answered with `change`), before a save. */
  | { type: 'flush' };

export type FromFrame =
  | { type: 'ready' }
  /** `normal` is the document as the editor would save it unchanged, so the page can tell an edit from normalisation. */
  | { type: 'loaded'; lossless: boolean; normal: string }
  | { type: 'state'; active: CommandId[]; disabled: CommandId[]; inTable: boolean; link: string }
  | { type: 'change'; markdown: string }
  | { type: 'save' }
  | { type: 'link' };

/** A message as posted: tagged with the frame's key, so one page can hold several editors. */
export type Envelope<T> = T & { editorKey: string };

const isObject = (v: unknown): v is Record<string, unknown> => typeof v === 'object' && v !== null;
const isCommand = (v: unknown): v is CommandId => typeof v === 'string' && (COMMAND_IDS as readonly string[]).includes(v);
const commandList = (v: unknown): v is CommandId[] => Array.isArray(v) && v.every(isCommand);

/** A colour the frame may use: hex, rgb()/hsl()/oklch() or a plain name, nothing that can load or run anything. */
export function isColour(v: string): boolean {
  return /^(#[0-9a-f]{3,8}|(rgba?|hsla?|oklch|oklab|color-mix)\([\w\s.,%/#()-]*\)|[a-z]+)$/i.test(v.trim()) && !/url|expression|var\(/i.test(v);
}

/** A link the editor may set: an `http`, `https` or `mailto` address, or null. */
export function safeHref(raw: string): string | null {
  const href = raw.trim();
  if (!href) return null;
  const withScheme = /^[a-z][a-z0-9+.-]*:/i.test(href) ? href : href.includes('@') && !href.includes('/') ? `mailto:${href}` : `https://${href}`;
  try {
    const url = new URL(withScheme);
    return ['http:', 'https:', 'mailto:'].includes(url.protocol) ? withScheme : null;
  } catch {
    return null;
  }
}

/** A message from the frame with key `key`, or null when `data` is anything else. */
export function fromFrame(data: unknown, key: string): FromFrame | null {
  if (!isObject(data) || data.editorKey !== key) return null;
  switch (data.type) {
    case 'ready':
    case 'save':
    case 'link':
      return { type: data.type };
    case 'loaded':
      return typeof data.lossless === 'boolean' && typeof data.normal === 'string' ? { type: 'loaded', lossless: data.lossless, normal: data.normal } : null;
    case 'state':
      return commandList(data.active) && commandList(data.disabled) && typeof data.inTable === 'boolean' && typeof data.link === 'string'
        ? { type: 'state', active: data.active, disabled: data.disabled, inTable: data.inTable, link: data.link }
        : null;
    case 'change':
      return typeof data.markdown === 'string' ? { type: 'change', markdown: data.markdown } : null;
    default:
      return null;
  }
}

/** A message from the page for the frame with key `key`, or null when `data` is anything else. */
export function toFrame(data: unknown, key: string): ToFrame | null {
  if (!isObject(data) || data.editorKey !== key) return null;
  switch (data.type) {
    case 'load': {
      if (typeof data.markdown !== 'string' || !isObject(data.theme)) return null;
      const theme: Theme = {};
      for (const [name, value] of Object.entries(data.theme)) {
        if (/^--[a-z0-9-]+$/.test(name) && typeof value === 'string' && isColour(value)) theme[name] = value;
      }
      return { type: 'load', markdown: data.markdown, theme, dark: data.dark === true, dir: data.dir === 'rtl' ? 'rtl' : 'ltr' };
    }
    case 'command': {
      if (!isCommand(data.id)) return null;
      if (data.id !== 'link') return { type: 'command', id: data.id };
      // An empty address removes the link; anything else must be a safe one.
      const raw = typeof data.href === 'string' ? data.href : '';
      const href = raw.trim() ? safeHref(raw) : '';
      return href === null ? null : { type: 'command', id: 'link', href };
    }
    case 'focus':
    case 'flush':
      return { type: data.type };
    default:
      return null;
  }
}
