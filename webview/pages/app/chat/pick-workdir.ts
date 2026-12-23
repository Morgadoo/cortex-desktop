/** Native Code folder choice and per-folder approval shared by the heading and send. */
import { api } from '../core/api';
import { workdir } from '../core/prefs';
import { state } from '../core/state';
import { askForCode } from '../settings/allowed-folders';
import { toast } from '../ui/overlay';
import { viewCache } from './views';
import { reported, shown } from '../core/call';
import { repositoryOf } from './workdir';

export async function pickWorkdir() {
  const picked = await api.pickDirectory();
  if (!picked) return;
  const repository = repositoryOf(picked.path);
  const dir = repository ?? picked.path;
  if (repository) toast(`A .git folder holds Git’s own files, so the Code chat will work in ${repository} instead.`);
  const settings = await api.appSettings();
  if (!settings.code_folders.includes(dir)) {
    if (!(await askForCode({ ...picked, path: dir }))) return;
  }
  // The backend accepts only a folder just chosen in the picker. It no longer opens the folder,
  // or writing and commands, to every chat.
  const approved = await reported(api.approveCodeFolder(dir)).catch(shown);
  if (!approved) return;
  state.workdir = approved;
  workdir.set(approved);
  viewCache.home?.build();
}
