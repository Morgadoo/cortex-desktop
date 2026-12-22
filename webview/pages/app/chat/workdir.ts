/** The folder a Code session works in: which folder a pick in the folder dialog means. */

/**
 * The repository a path inside its `.git` folder belongs to, or `null` for any other path.
 * `.git` holds Git's own records, not the work: a session there would edit the repository's
 * history files, so a pick of it (or of a folder inside it) means the repository.
 */
export function repositoryOf(dir: string): string | null {
  // Names and separators alternate, so the path is put back exactly as it was written.
  const parts = dir.split(/([\\/])/);
  const at = parts.findIndex((part, i) => i % 2 === 0 && part === '.git');
  if (at < 0) return null;
  const parent = parts.slice(0, Math.max(at - 1, 0)).join('');
  // `/.git` is in the root folder; a bare `.git` has no parent to name.
  return parent || (at > 0 ? parts[1]! : null);
}

export function needsFolder(destination: string | null, code: boolean | undefined, folder: string | null) {
  return !destination && !!code && !folder;
}
