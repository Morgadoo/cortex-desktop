/**
 * The hunks of one file's diff, as the Changes panel cuts it (hunk headers and lines, no file
 * header): what "Revert hunk" sends back to the backend, which applies it only if git's own diff
 * still has exactly those lines. No DOM here, so it is tested in Node (`hunks.test.ts`).
 */

/**
 * The hunk whose header is line `index` of a file's diff: that header and every line up to the
 * next header, without the empty lines that end the diff. Null when line `index` is no header.
 */
export function hunkAt(lines: string[], index: number): string[] | null {
  if (!lines[index]?.startsWith('@@')) return null;
  let end = index + 1;
  while (end < lines.length && !lines[end]!.startsWith('@@')) end++;
  const hunk = lines.slice(index, end);
  while (hunk.length > 1 && hunk[hunk.length - 1] === '') hunk.pop();
  return hunk;
}
