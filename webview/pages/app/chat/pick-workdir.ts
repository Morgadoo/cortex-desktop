/** Native Code folder choice and per-folder approval shared by the heading and send. */
import { api } from '../core/api';
import { workdir } from '../core/prefs';
import { state } from '../core/state';
import { confirmDialog, toast } from '../ui/overlay';
import { viewCache } from './views';
import { reported, shown } from '../core/call';
import { repositoryOf } from './workdir';

export async function pickWorkdir() {
  const picked = await api.pickDirectory();
  if (!picked) return;
  const repository = repositoryOf(picked);
  const dir = repository ?? picked;
  if (repository) toast(`A .git folder holds Git’s own files, so the Code chat will work in ${repository} instead.`);
  const settings = await api.appSettings();
  if (!settings.code_folders.includes(dir)) {
    // Asked once per folder: from then on, each Code chat started in it gets it for itself.
    const allowed = await confirmDialog(
      'Use this folder for Code chats?',
      `A Code chat you start in ${dir} will be able to read and change its files and run commands there. Only that chat gets this access, not your other chats.`,
      'Allow',
      false
    );
    if (!allowed) return;
  }
  // The backend accepts only a folder just chosen in the picker. It no longer opens the folder,
  // or writing and commands, to every chat.
  const approved = await reported(api.approveCodeFolder(dir)).catch(shown);
  if (!approved) return;
  state.workdir = approved;
  workdir.set(approved);
  viewCache.home?.build();
}
