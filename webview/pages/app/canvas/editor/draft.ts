/**
 * The draft of a document being edited, held by the page: the Markdown the editor last sent (or
 * the source text area holds), and how saving it works. Saving makes exactly one version, and
 * none when nothing changed, so opening and closing the editor never rewrites a document. No DOM,
 * so it is unit-tested.
 */

/** What a save needs: `chat_save_canvas` for this document, returning how many versions it now has. */
export type SaveFn = (markdown: string) => Promise<{ versions: unknown[] }>;

export type SaveResult =
  /** Nothing changed: no version was made. */
  | { kind: 'unchanged' }
  /** One version was made; `newer` when someone (the model) saved a version during the edit, which stays in the history. */
  | { kind: 'saved'; newer: boolean; versions: number };

export class DocumentDraft {
  /** The Markdown the editor is working on; starts as the version being edited. */
  markdown: string;
  /** The version's Markdown as the editor would save it untouched, once the frame has loaded it. */
  private normal: string | null = null;
  /** Whether the editor keeps the whole document's structure (see `editor/markdown.ts`). */
  lossless = true;
  private saving = false;

  /**
   * `original` is the Markdown of the version being edited; `versions` how many versions the
   * document had then.
   */
  constructor(
    readonly original: string,
    readonly versions: number
  ) {
    this.markdown = original;
  }

  /** The frame parsed the document: what it would save unchanged, and whether it keeps everything. */
  loaded(normal: string, lossless: boolean) {
    // Only the first load counts: a reloaded frame is given the draft, not the version.
    if (this.normal !== null) return;
    this.normal = normal;
    this.lossless = lossless;
  }

  /** Whether the draft differs from the version, beyond the editor's own normalisation. */
  get changed(): boolean {
    return this.markdown !== this.original && this.markdown !== this.normal;
  }

  /** Saves the draft as one new version, or nothing when it has not changed. A second call while one runs is ignored. */
  async save(save: SaveFn): Promise<SaveResult | null> {
    if (this.saving) return null;
    if (!this.changed) return { kind: 'unchanged' };
    this.saving = true;
    try {
      const saved = await save(this.markdown);
      return { kind: 'saved', newer: saved.versions.length > this.versions + 1, versions: saved.versions.length };
    } finally {
      this.saving = false;
    }
  }
}
