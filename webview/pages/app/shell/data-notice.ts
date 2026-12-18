/**
 * The notice shown once after start set aside a data folder from before versão pessoal 1
 * (V1.2 `data-migrations`, `src-tauri/src/data_folder.rs`): what happened, in plain words, and a
 * button that opens the old folder. Nothing was deleted, and the notice says so.
 */
import { api } from '../core/api';
import { reportError } from '../core/call';
import { welcomeDone } from '../core/welcome';
import { h } from '../ui/h';
import { modal } from '../ui/overlay';

/** Shows the notice when there is one; resolves once the person has closed it. */
export async function showDataNotice(): Promise<void> {
  const notice = await api.dataFolderNotice().catch(() => null);
  if (!notice) return;
  // The window's own storage stays where it was, so it still says the welcome was done: the
  // empty app gets the welcome again.
  welcomeDone.set(false);
  await modal((close) =>
    h(
      'div',
      { class: 'dialog-small data-notice' },
      h('h2', {}, 'Cortex started fresh'),
      h('p', { class: 'muted' }, 'Your data from a test version of Cortex can’t be opened by this version, so it was moved to a separate folder. Nothing was deleted.'),
      h('p', { class: 'muted' }, 'You can open that folder to keep or copy anything from it.'),
      h('p', { class: 'mono data-notice-path' }, notice.folder),
      h(
        'div',
        { class: 'dialog-actions' },
        h('button', { class: 'btn btn-secondary', on: { click: () => void api.openOldDataFolder().catch(reportError) } }, 'Open the old folder'),
        h('button', { class: 'btn btn-primary', autofocus: '', on: { click: close } }, 'Continue')
      )
    )
  );
  await api.dismissDataFolderNotice().catch(reportError);
}
