/**
 * A file in a message, written and read as the engine does (`storage/uploads.rs`). The person wrote
 * neither its name nor its text, so neither may end the block, start another or refer to anything.
 */
const TAG = '\\\\*[ \\t\\r\\n]*/?[ \\t\\r\\n]*(?:attachment|artifact|chat|document)\\b';
const OWN_TAG = new RegExp(`<(${TAG})`, 'gi');
const QUOTED_TAG = new RegExp(`<\\\\(${TAG})`, 'gi');

/** A name on one line, without what ends the attribute or the quotes it is in. */
export const plainName = (name: string): string => name.replace(/["<>]/g, '').replace(/[\p{Cc}\u2028\u2029]/gu, ' ');

/** `text` with a backslash in what would read as one of the app's tags. */
const quoted = (text: string): string => text.replace(OWN_TAG, (_, tag: string) => `<\\${tag}`);

/** The text of a block as the file has it. */
export const unquoted = (text: string): string => text.replace(QUOTED_TAG, (_, tag: string) => `<${tag}`);

export const attachmentBlock = (name: string, text: string): string => `<attachment name="${plainName(name)}">\n${quoted(text)}\n</attachment>`;
