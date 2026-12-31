import type { Attachment } from './composer';

export function medium(file: File) {
  if (file.type.startsWith('video/') || /\.(mp4|mov|m4v|mkv|avi)$/i.test(file.name)) return 'video';
  if (file.type.startsWith('audio/') || /\.(mp3|m4a|wav|ogg|oga|opus|flac|webm)$/i.test(file.name)) return 'audio';
  return null;
}

export function extracted(name: string, text: string, note: string): Attachment {
  const partial = text.length > 400_000;
  return { name, text: partial ? `${text.slice(0, 400_000)}\n${note}` : text, file: true, partial };
}

/** A workbook as CSV, one block per sheet. What is missing comes first, where a cut of the text never takes it. */
export function workbook(name: string, sheets: [string, string, string | null][]): Attachment {
  const missing = sheets.flatMap(([sheet, , why]) => (why ? [`"${sheet}" (${why})`] : [])).join(', ');
  const text = sheets.map(([sheet, csv, why]) => `Sheet "${sheet}" (CSV${why ? `, ${why}` : ''}):\n${csv}`).join('\n\n');
  return { ...extracted(name, missing ? `Not all of this workbook is here: ${missing}.\n\n${text}` : text, '… (cut; analyse the full file with run_code)'), missing: !!missing };
}

/** Each part is a separate translatable text node. Pending agent files stay unopened. */
export function representation(file: Attachment, search: (length: number) => boolean): string[] {
  const reference = 'Reference to content';
  const pendingText = 'Text read on send; extraction may be partial';
  if (file.ref || file.document) return [reference];
  if (file.image) return ['Image'];
  if (file.pending) {
    const kind = medium(file.pending);
    if (kind === 'video') return ['Up to 6 frames and a possible transcript', '200 MB maximum'];
    if (kind === 'audio') return ['Transcript on send', '25 MB maximum'];
    if (file.pending.type.startsWith('image/')) return ['Image', '8 MB maximum'];
    return [pendingText];
  }
  const cut = [file.partial ? 'Partial text (first 400,000 characters)' : '', file.missing ? 'Partial text (rows or sheets are missing)' : ''].filter(Boolean);
  return [...(cut.length ? cut : [/\.zip$/i.test(file.name) ? 'Readable archive entries only' : 'Text']), search(file.text.length) ? 'Uploads reference; sends text if storage fails' : ''].filter(Boolean);
}

/** A removal or navigation during the read or the approval prompt cancels the transfer. */
export async function authorizeSpeech(current: () => boolean, destination: () => Promise<string | null>, confirm: (recipient: string) => Promise<boolean>) {
  if (!current()) return null;
  const recipient = await destination();
  if (!current() || (recipient && !(await confirm(recipient)))) return null;
  return current() ? (recipient ?? '') : null;
}

/** Who receives an attachment, by the models' names: a reference is not what a person picked. */
export function recipientNames(recipient: string, name: (reference: string) => string): string {
  return recipient.split(' · ').map(name).join(' · ');
}
