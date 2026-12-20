/** Where a mini app is served and what files it has: a leaf, so canvas, diagrams and share need not import each other for these. */
/** Where a mini app is served: the `cortexapp` protocol, spelled per platform. */
export function appUrl(id: string, version = 0): string {
  const windows = navigator.userAgent.includes('Windows');
  // The trailing slash lets a multi-file app's relative links (style.css, js/app.js) resolve.
  return `${windows ? 'http://cortexapp.localhost' : 'cortexapp://localhost'}/${id}/?v=${version}`;
}

/** A multi-file app's files (Vibe's file list), or `null` for a one-file app. */
export function appFiles(code: string): { path: string; content: string }[] | null {
  if (!code.trimStart().startsWith('{')) return null;
  try {
    const files = (JSON.parse(code) as { appFiles?: { path: string; content: string }[] }).appFiles;
    return Array.isArray(files) && files.length ? files : null;
  } catch {
    return null;
  }
}

/** Only successful, complete HTML writes have a document to preview. */
export function htmlWrite(part: { name: string; arguments: Record<string, unknown>; output: string | null; isError?: boolean }) {
  const { path, content } = part.arguments;
  if (part.name !== 'filesystem__fs_write' || part.output === null || part.isError || typeof path !== 'string' || !/\.html?$/i.test(path) || typeof content !== 'string' || !content.trim()) return null;
  return { title: path.split(/[\\/]/).pop()!, content };
}
