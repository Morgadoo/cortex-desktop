/** Link or detach one listed Código board without changing folder permissions. */
import type { Repo } from '../core/generated/ipc';
import { navigate } from '../core/state';
import { h } from '../ui/h';
import { button } from '../ui/ui';

export function projectRepository(repoId: string | null, repos: Pick<Repo, 'id' | 'name'>[], save: (id: string | null) => Promise<void>, add?: () => void) {
  const linked = repos.find((repo) => repo.id === repoId);
  const picker = h(
    'select',
    { class: 'input' },
    h('option', { value: '' }, 'None'),
    repoId && !linked ? h('option', { value: repoId, selected: true, disabled: true }, 'This repository is not listed') : null,
    repos.map(({ id, name }) => h('option', { value: id, selected: id === repoId }, repos.some((r) => r.id !== id && r.name === name) ? `${name} · ${id.slice(0, 8)}` : name))
  );
  picker.addEventListener('change', async () => {
    picker.disabled = true;
    try {
      await save(picker.value || null);
    } catch {
      // The save error has already been shown. Keep the last saved choice.
      picker.value = repoId ?? '';
    } finally {
      picker.disabled = false;
    }
  });
  return h(
    'div',
    { class: 'project-repository' },
    h('label', {}, 'Code repository', picker),
    linked ? button({ icon: 'columns', label: 'Open board', onClick: () => navigate({ kind: 'board', repoId: linked.id }) }) : add ? button({ icon: 'plus', label: 'Add repository', onClick: add }) : null
  );
}
