/** Local search in the selected checkout. Only checked references enter the new chat's draft. */
import { call } from '../core/call';
import type { GraphFile, RepoGraph } from '../core/generated/ipc';
import { clear, h } from '../ui/h';

export function matches(files: GraphFile[], query: string) {
  const term = query.trim().toLowerCase();
  return files.filter((file) => [file.path, ...file.symbols, ...file.imports].some((value) => value.toLowerCase().includes(term))).slice(0, 30);
}

export function reference(file: GraphFile) {
  return [file.path, ...file.symbols, ...file.imports.map((name) => `→ ${name}`)].join(' · ').slice(0, 800);
}

export function repositoryMap(repoId: string) {
  const selected = new Set<string>();
  const search = h('input', { class: 'input', type: 'search', placeholder: 'Search files, symbols and imports' });
  const results = h('div', { class: 'repo-map-results' });
  const panel = h('details', { class: 'repo-map' }, h('summary', {}, 'Repository map'), h('p', {}, 'Select up to five references for the task draft.'), search, results);
  let started = false;
  panel.addEventListener('toggle', async () => {
    if (!panel.open || started) return;
    started = true;
    search.focus();
    clear(results, 'Loading…');
    const graph = await call<RepoGraph>('chat_repo_graph', { repoId }).catch(() => null);
    if (!graph) {
      started = false;
      clear(results);
      panel.open = false;
      return;
    }
    if (graph.truncated) results.before(h('p', {}, 'Scan limit reached. Some references are missing.'));
    const draw = () => {
      const files = matches(graph.files, search.value);
      clear(
        results,
        files.length ? null : 'Nothing found',
        files.map((file) => {
          const text = reference(file);
          const check = h('input', { type: 'checkbox', checked: selected.has(text) });
          check.disabled = !check.checked && selected.size >= 5;
          check.onchange = () => {
            if (check.checked) selected.add(text);
            else selected.delete(text);
            for (const box of results.querySelectorAll('input')) box.disabled = !box.checked && selected.size >= 5;
          };
          return h('label', {}, check, h('span', { class: 'no-translate', dir: 'ltr' }, text));
        })
      );
    };
    search.oninput = draw;
    draw();
  });
  return { panel, context: () => [...selected].join('\n') };
}
