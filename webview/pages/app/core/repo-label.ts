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

function baseLabel(repo: Pick<Repo, 'name' | 'path' | 'remote'> & { id?: string }, projects: (Pick<Project, 'name' | 'icon' | 'sources'> & { repoIds?: string[] })[]) {
  const linked = projects.find((p) => repo.id && p.repoIds?.includes(repo.id));
  if (linked) return { name: repo.name, icon: linked.icon };
  const root = folder(repo.path);
  const owners = projects.filter((p) => p.sources.some((s) => s.kind === 'folder' && folder(s.target) === root));
  const owner = owners.length === 1 ? owners[0] : undefined;
  return { name: owner?.name || remoteName(repo.remote) || repo.name, icon: owner?.icon ?? '' };
}

export function repoLabel(repo: Parameters<typeof baseLabel>[0], projects: Parameters<typeof baseLabel>[1], repos: Parameters<typeof baseLabel>[0][] = []) {
  const label = baseLabel(repo, projects);
  const duplicate = repos.some((other) => folder(other.path) !== folder(repo.path) && baseLabel(other, projects).name === label.name);
  const parts = repo.path.split(/[\\/]/).filter(Boolean);
  const parent = parts[parts.length - 2];
  return duplicate && parent ? { ...label, name: `${parent}/${label.name}` } : label;
}
