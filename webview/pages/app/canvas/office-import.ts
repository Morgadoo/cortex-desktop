/**
 * Importing Word, PowerPoint and Excel files as artifacts (R4.7, report 09 §12; design D8 of
 * `office-import-templates`): from the gallery's Create → Import a file…, and from a file
 * dropped on or attached to a chat's message box after the person chooses Import. The backend
 * reads the file under its limits and keeps the original; this module sends the file, says when
 * it was refused, and lists in whole sentences what the import left out.
 */
import { call } from '../core/call';
import { blobToBase64 } from '../core/format';
import type { ImportOutcome, ImportedFile, ImportRefusal, LeftOut } from '../core/generated/ipc';
import { plural } from '../core/plural';
import { h } from '../ui/h';
import { modal, toast } from '../ui/overlay';

/** The file picker's filter. */
export const OFFICE_ACCEPT = '.docx,.pptx,.xlsx';

/** The largest file the import reads (the backend checks it again). */
const MAX_BYTES = 50 * 1024 * 1024;

/** Whether `name` is a file the import reads. */
export function isOfficeFile(name: string): boolean {
  return /\.(docx|pptx|xlsx)$/i.test(name);
}

/** What the import left out, as one whole sentence. */
export function leftSentence(left: LeftOut): string {
  const n = left.count;
  switch (left.what) {
    case 'comments':
      return plural(n, { one: '1 comment was not imported.', other: '{0} comments were not imported.' });
    case 'footnotes':
      return plural(n, { one: '1 footnote was not imported.', other: '{0} footnotes were not imported.' });
    case 'headersFooters':
      return 'Headers and footers were not imported.';
    case 'trackedChanges':
      return plural(n, { one: '1 tracked change was imported as accepted.', other: '{0} tracked changes were imported as accepted.' });
    case 'linkedImages':
      return plural(n, { one: '1 image that links to the internet was not downloaded.', other: '{0} images that link to the internet were not downloaded.' });
    case 'images':
      return plural(n, { one: '1 image was too large or in a format Cortex cannot show.', other: '{0} images were too large or in a format Cortex cannot show.' });
    case 'objects':
      return plural(n, { one: '1 chart, video or embedded object was not imported.', other: '{0} charts, videos or embedded objects were not imported.' });
    case 'macros':
      return 'The file’s macros were not imported and never run.';
    case 'formulas':
      return plural(n, { one: '1 formula was imported as its value.', other: '{0} formulas were imported as their values.' });
    case 'truncated':
      return 'The file is larger than Cortex imports; the rest was left out.';
    case 'sheets':
      return plural(n, { one: '1 sheet could not be read and is empty here.', other: '{0} sheets could not be read and are empty here.' });
  }
}

/** Why a file was not imported, as one whole sentence. */
export function refusalSentence(reason: ImportRefusal): string {
  switch (reason) {
    case 'unsupported':
      return 'Only .docx, .pptx and .xlsx files can be imported.';
    case 'tooLarge':
      return 'This file is too large to import.';
    case 'damaged':
      return 'This file is damaged or is not a Word, PowerPoint or Excel file.';
    case 'unreadable':
      return 'The file is too large or damaged.';
    case 'protected':
      return 'This file is protected with a password or saved in an old Office format. Save it as .docx, .pptx or .xlsx and try again.';
    case 'unsafe':
      return 'This file holds content Cortex does not read, so it was not imported.';
  }
}

/** Says what an import left out, in a dialog; with nothing left out, a toast is enough. */
function report(file: ImportedFile) {
  if (!file.left.length) {
    toast(`Imported “${file.title}”.`);
    return;
  }
  void modal((close) =>
    h(
      'div',
      { class: 'dialog-small' },
      h('h2', {}, 'Some parts were not imported'),
      h(
        'ul',
        { class: 'import-left' },
        file.left.map((l) => h('li', {}, leftSentence(l)))
      ),
      file.left.some((l) => l.what === 'formulas') ? h('p', { class: 'muted' }, 'Cortex keeps a formula when it gets the result that the file holds.') : null,
      h('p', { class: 'muted' }, 'The original file is kept with the artifact.'),
      h('div', { class: 'dialog-actions' }, h('button', { class: 'btn btn-primary', on: { click: close } }, 'OK'))
    )
  );
}

/**
 * Imports `file` as an artifact of chat `chatId` (none from the gallery) and says how it went;
 * the new artifact, or null when it was refused or failed (already said).
 */
export async function importOffice(file: File, chatId: string | null, projectId: string | null = null): Promise<ImportedFile | null> {
  if (file.size > MAX_BYTES) {
    toast('This file is too large to import.', 'error');
    return null;
  }
  toast(`Importing ${file.name}…`);
  try {
    const data = await blobToBase64(file);
    const outcome = await call<ImportOutcome>('chat_import_office', { name: file.name, data, chatId, projectId });
    if (outcome.outcome === 'refused') {
      toast(refusalSentence(outcome.reason), 'error');
      return null;
    }
    report(outcome);
    return outcome;
  } catch {
    // Already shown.
    return null;
  }
}

/** Opens the system file picker for one Office file; null when the person cancels. */
export function pickOfficeFile(): Promise<File | null> {
  return new Promise((resolve) => {
    const input = h('input', { type: 'file', accept: OFFICE_ACCEPT, class: 'hidden' });
    // WebKitGTK only reports the choice for an input that is in the document.
    document.body.append(input);
    input.addEventListener('change', () => {
      input.remove();
      resolve(input.files?.[0] ?? null);
    });
    input.addEventListener('cancel', () => {
      input.remove();
      resolve(null);
    });
    input.click();
  });
}

/** Asks what to do with an Office file dropped on a chat: attach its text, or import it. */
export function askImport(name: string): Promise<'import' | 'attach' | null> {
  let choice: 'import' | 'attach' | null = null;
  const pick = (c: 'import' | 'attach', close: () => void) => () => {
    choice = c;
    close();
  };
  return modal((close) =>
    h(
      'div',
      { class: 'dialog-small' },
      h('h2', {}, 'Import as an artifact?'),
      h('p', { class: 'muted' }, `${name} can become a document, presentation or sheet you edit here, or go with your message as text.`),
      h('div', { class: 'dialog-actions' }, h('button', { class: 'btn btn-secondary', on: { click: pick('attach', close) } }, 'Attach as text'), h('button', { class: 'btn btn-primary', on: { click: pick('import', close) } }, 'Import'))
    )
  ).then(() => choice);
}
