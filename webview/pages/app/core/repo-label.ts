/** Display identity only. A folder source gives Código no additional access. */
import type { Project, Repo } from './generated/ipc';

function folder(path: string) {
  const clean = path.replace(/\\/g, '/').replace(/\/+$/, '');
  return /^[a-z]:\//i.test(clean) ? clean.toLowerCase() : clean;
}

function remoteName(remote: string | null) {
  if (!remote) return '';
  let path = remote.split(/[?#]/)[0]!;
  if (path.includes('://')) {
    try {
      path = new URL(path).pathname;
    } catch {
      return '';
    }
  }
  return path
    .replace(/\/+$/, '')
    .split(/[/:\\]/)
    .pop()
    ?.replace(/\.git$/i, '');
}

export function repoLabel(repo: Pick<Repo, 'name' | 'path' | 'remote'> & { id?: string }, projects: (Pick<Project, 'name' | 'icon' | 'sources'> & { repoIds?: string[] })[]) {
  const linked = projects.find((p) => repo.id && p.repoIds?.includes(repo.id));
  if (linked) return { name: repo.name, icon: linked.icon };
  const root = folder(repo.path);
  const owners = projects.filter((p) => p.sources.some((s) => s.kind === 'folder' && folder(s.target) === root));
  const owner = owners.length === 1 ? owners[0] : undefined;
  return { name: owner?.name || remoteName(repo.remote) || repo.name, icon: owner?.icon ?? '' };
}
