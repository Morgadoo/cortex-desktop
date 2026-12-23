/**
 * What the artifact panel's header shows for each type, and the review of a model change, as
 * plain data (no page needed, so it is unit-tested). The panel (`artifact-panel.ts`) draws it.
 *
 * The Export menu is a list per type: later packages add entries with `addExport` (Word and PDF
 * for documents, R2.15; a presentation's, R2.16) without touching the header.
 */
import type { Classification } from '../core/generated/ipc';
import { plural } from '../core/plural';

/** The artifact types the panel opens: the canvas kinds the store keeps. */
export type ArtifactKind = 'document' | 'slides' | 'sheet' | 'app' | 'diagram' | 'code' | 'image';

/** A version of an artifact, as `chat_get_canvas` returns it. */
export interface ArtifactVersion {
  /** Stored version identity; older responses may omit it. */
  id?: string;
  content: string;
  /** `assistant` or `user`. */
  author: string;
  at: string;
}

/** An artifact as `chat_get_canvas` returns it. */
export interface Artifact {
  id: string;
  conversationId: string;
  title: string;
  kind: string;
  /** A code file's language; absent for other types. */
  language?: string;
  versions: ArtifactVersion[];
  /** Which models may read it (R5.10). */
  classification?: Classification;
}

export type View = 'view' | 'source';

/** The ways out the panel itself knows how to do; an entry added later brings its own `run`. */
export type ExportAction = 'save' | 'copy' | 'svg' | 'png';

/** What an export entry is given when it runs: the artifact and the version on screen. */
export interface ExportContext {
  artifact: Artifact;
  content: string;
  /** The drawn diagram's frame, when the type draws one. */
  frame: () => HTMLIFrameElement | null;
}

export interface ExportEntry {
  id: string;
  label: string;
  action?: ExportAction;
  run?: (ctx: ExportContext) => unknown;
}

const KINDS: ArtifactKind[] = ['document', 'slides', 'sheet', 'app', 'diagram', 'code', 'image'];

/** The type an artifact is shown as; an unknown kind is a document, as the store reads it. */
export function kindOf(kind: string): ArtifactKind {
  return (KINDS as string[]).includes(kind) ? (kind as ArtifactKind) : 'document';
}

const TYPE_LABELS: Record<ArtifactKind, string> = {
  document: 'Document',
  slides: 'Presentation',
  sheet: 'Sheet',
  app: 'App',
  diagram: 'Diagram',
  code: 'Code',
  image: 'Image',
};

/** Types with a rendered view and a source view; code and images have one view. */
const TWO_VIEWS: ArtifactKind[] = ['document', 'slides', 'sheet', 'app', 'diagram'];

const EXPORTS: Record<ArtifactKind, ExportEntry[]> = {
  document: [
    { id: 'markdown', label: 'Markdown (.md)', action: 'save' },
    { id: 'copy', label: 'Copy text', action: 'copy' },
  ],
  // PDF, Markdown and Copy text, added by `presentation.ts` (R2.16).
  slides: [],
  sheet: [
    { id: 'workbook', label: 'Excel or CSV', action: 'save' },
    { id: 'copy', label: 'Copy as CSV', action: 'copy' },
  ],
  app: [
    { id: 'page', label: 'Web page (.html or .zip)', action: 'save' },
    { id: 'copy', label: 'Copy code', action: 'copy' },
  ],
  diagram: [
    { id: 'svg', label: 'SVG image', action: 'svg' },
    { id: 'png', label: 'PNG image', action: 'png' },
    { id: 'mermaid', label: 'Mermaid source (.mmd)', action: 'save' },
  ],
  code: [
    { id: 'file', label: 'Source file', action: 'save' },
    { id: 'copy', label: 'Copy code', action: 'copy' },
  ],
  image: [{ id: 'file', label: 'Image file', action: 'save' }],
};

/** The Export menu of a type, in order. */
export function exportsFor(kind: ArtifactKind): ExportEntry[] {
  return [...EXPORTS[kind]];
}

/** Adds an entry to a type's Export menu, after the ones it has; an entry with the same id is replaced. */
export function addExport(kind: ArtifactKind, entry: ExportEntry) {
  const list = EXPORTS[kind];
  const at = list.findIndex((e) => e.id === entry.id);
  if (at >= 0) list[at] = entry;
  else list.push(entry);
}

export interface HeaderModel {
  title: string;
  kind: ArtifactKind;
  typeLabel: string;
  /** The version on screen (1 for the first) and how many there are. */
  version: { number: number; count: number };
  views: View[];
  exports: ExportEntry[];
}

/** The header of `artifact` showing the version at index `at` (the current one by default). */
export function headerModel(artifact: Artifact, at = artifact.versions.length - 1): HeaderModel {
  const kind = kindOf(artifact.kind);
  const count = artifact.versions.length;
  return {
    title: artifact.title,
    kind,
    typeLabel: TYPE_LABELS[kind],
    version: { number: Math.min(Math.max(at, 0), Math.max(count - 1, 0)) + 1, count },
    views: TWO_VIEWS.includes(kind) ? ['view', 'source'] : ['view'],
    exports: exportsFor(kind),
  };
}

/** Library opens the head; an explicit calendar index must still exist. */
export function initialVersionIndex(artifact: Artifact, index = artifact.versions.length - 1): number | null {
  return artifact.versions[index] ? index : null;
}

/** The two versions a review compares: the one before the model's change and the one it saved. */
export function reviewOf(artifact: Artifact, saved: number): { before: ArtifactVersion; after: ArtifactVersion; undoTo: number } | null {
  const after = artifact.versions[saved - 1];
  const before = artifact.versions[saved - 2];
  return after && before ? { before, after, undoTo: saved - 1 } : null;
}

/**
 * Whether a review opens on the changed lines: for a text they are what the person reads. A
 * changed app, presentation, sheet or diagram opens on the result, its lines one button away.
 */
export function reviewOpensOnChanges(kind: ArtifactKind): boolean {
  return kind === 'document' || kind === 'code';
}

/** What the review's buttons call: Undo restores a version as a new one; Accept saves nothing. */
export interface ReviewApi {
  restore: (id: string, version: number) => Promise<Artifact>;
}

export function reviewActions(api: ReviewApi, artifact: Artifact, saved: number) {
  const review = reviewOf(artifact, saved);
  return {
    /** The change stays: it is already the current version. */
    accept: (): Artifact => artifact,
    /** The version before the change becomes current again, as a new version. */
    undo: (): Promise<Artifact> => (review ? api.restore(artifact.id, review.undoTo) : Promise.resolve(artifact)),
  };
}

/** The change summary as one whole sentence, with the right form for one and for several. */
export function changeSummary(added: number, removed: number): string {
  if (!added && !removed) return 'No lines changed.';
  if (added === 1 && removed === 1) return '1 line added, 1 line removed';
  if (added === 1) return `1 line added, ${removed} lines removed`;
  if (removed === 1) return `${added} lines added, 1 line removed`;
  return `${added} lines added, ${removed} lines removed`;
}

/** The label of a run of unchanged lines folded away. */
export function foldLabel(count: number): string {
  return plural(count, { one: '… {0} unchanged line', other: '… {0} unchanged lines' });
}
