/**
 * A project's sources as plain data (R4.6, report 10 §6.2: the project's `fontes`): the folders,
 * libraries and links it draws on. How a typed address becomes a link, what each source is
 * called and drawn with, and adding without repeats. The backend checks the same rules when the
 * project is saved (`grounding/project_sources.rs`); `pages/project-files.ts` draws them.
 */
import type { ProjectSource, ProjectSourceKind } from './generated/ipc';

export type { ProjectSource, ProjectSourceKind };

/** The icon of each kind of source. */
export const SOURCE_ICONS: Record<ProjectSourceKind, string> = { folder: 'folder', library: 'library', link: 'link' };

/**
 * The address the user typed as an `http`/`https` link, or null. An address without a scheme
 * (`dre.pt/x`) is taken as `https://`; any other scheme (`javascript:`, `file:`) is refused.
 */
export function parseLink(text: string): string | null {
  const typed = text.trim();
  if (!typed || /\s/.test(typed)) return null;
  const withScheme = /^[a-z][a-z0-9+.-]*:/i.test(typed) ? typed : `https://${typed}`;
  let url: URL;
  try {
    url = new URL(withScheme);
  } catch {
    return null;
  }
  if (url.protocol !== 'http:' && url.protocol !== 'https:') return null;
  if (!url.hostname.includes('.') && url.hostname !== 'localhost') return null;
  return url.href;
}

/** What a source is called: its name, else a library's name, else its target. */
export function sourceLabel(source: ProjectSource, libraries: readonly { id: string; name: string }[]): string {
  if (source.name.trim()) return source.name.trim();
  if (source.kind === 'library') return libraries.find((l) => l.id === source.target)?.name ?? source.target;
  return source.target;
}

/** `sources` with `added` at the end, or null when the same kind and target is already there. */
export function withSource(sources: readonly ProjectSource[], added: ProjectSource): ProjectSource[] | null {
  if (sources.some((s) => s.kind === added.kind && s.target === added.target)) return null;
  return [...sources, added];
}

/** A new source of `kind` at `target`, added now. */
export function newSource(kind: ProjectSourceKind, target: string, name = ''): ProjectSource {
  return { kind, target, name, added: new Date().toISOString() };
}
