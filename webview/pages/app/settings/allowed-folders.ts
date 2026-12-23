/**
 * The folders the person allowed: the question before a folder's first use for Code chats, the one
 * asked once about a folder kept from an earlier version, and their list in Settings. A folder is
 * allowed at its real place, so that is what each of them shows, with what was chosen when that is
 * another path.
 */
import { api, type AppSettings } from '../core/api';
import { reported, shown } from '../core/call';
import { sentence } from '../core/i18n';
import type { FolderState, FolderUse, FolderView, PickedFolder } from '../core/generated/ipc';
import { h } from '../ui/h';
import { icon } from '../ui/icons';
import { confirmDialog } from '../ui/overlay';
import { badge, button, iconButton } from '../ui/ui';

/**
 * What the backend answers when a folder is not to be used (`allowed_folder.rs`), in a chat that
 * works there and for a routine that watches it; listed here so the interface translates it.
 */
export const REFUSED = [
  'This is no longer the folder that was allowed: a link or another folder is in its place. To use it, choose the folder again.',
  'This folder is off until it is confirmed in Settings → Privacy & permissions.',
  'That folder could not be read.',
];

/** A path as it is written, also where the text around it reads from right to left. */
const place = (path: string) => h('bdi', { dir: 'ltr' }, path);

/** Asks once per folder: from then on, each Code chat started in it gets it for itself. */
export function askForCode({ path, chosen }: PickedFolder): Promise<boolean> {
  return confirmDialog(
    'Use this folder for Code chats?',
    [
      sentence('A Code chat you start in {0} will be able to read and change its files and run commands there. Only that chat gets this access, not your other chats.', place(path)),
      ...(chosen ? [sentence('You chose {0}. It leads to this folder: {1}', place(chosen), place(path))] : []),
    ],
    'Allow',
    false
  );
}

const MAY: Record<FolderUse, string> = {
  code: 'Code chats you start there can read and change its files and run commands.',
  'every-chat': 'Every chat can read its files, with the permissions you set under Files.',
};

/** The folders that are off since an update and were not asked about yet: one question for each. */
export async function askAboutFolders(): Promise<void> {
  const settings = await api.appSettings().catch(() => null);
  for (const folder of settings?.folders.filter((f) => f.ask) ?? []) {
    const allow = await confirmDialog(
      'Is this the folder you allowed?',
      [
        sentence('You allowed {0}. It leads to this folder now: {1}', place(folder.chosen ?? folder.path), place(folder.path)),
        MAY[folder.use],
        'It stays off until you confirm it. You can do that later in Settings → Privacy & permissions.',
      ],
      'Use this folder',
      false,
      'Leave it off'
    );
    await reported(api.confirmFolder(folder.use, folder.path, allow)).catch(shown);
  }
}

const STATE: Record<Exclude<FolderState, 'on'>, { label: string; why: string }> = {
  waiting: { label: 'Off', why: 'Turn it on if this is the folder you meant.' },
  replaced: { label: 'Changed', why: 'A link or another folder is in its place. Choose the folder again to use it.' },
  missing: { label: 'Not found', why: 'It is not there now. A disk may be disconnected.' },
};

/** Picks a folder for `use`, in the place of `old` when it is given. */
export async function chooseFolder(use: FolderUse, old?: FolderView): Promise<AppSettings | null> {
  const picked = await reported(api.pickDirectory());
  if (!picked || (use === 'code' && !(await askForCode(picked)))) return null;
  let next: AppSettings;
  if (use === 'code') {
    await reported(api.approveCodeFolder(picked.path));
    next = await api.appSettings();
  } else next = await reported(api.allowFolder(picked.path));
  return old && old.path !== picked.path ? reported(api.forgetFolder(use, old.path)) : next;
}

/** One folder in Settings. `change` runs an action and draws the list again with what it answers. */
function folderRow(folder: FolderView, change: (action: () => Promise<AppSettings | null>) => void): HTMLElement {
  const { use, path, chosen, state } = folder;
  const off = state === 'on' ? null : STATE[state];
  const fix =
    state === 'waiting'
      ? button({ size: 'sm', label: 'Turn on', onClick: () => change(() => reported(api.confirmFolder(use, path, true))) })
      : state === 'replaced'
        ? button({ size: 'sm', label: 'Choose again', onClick: () => change(() => chooseFolder(use, folder)) })
        : null;
  return h(
    'div',
    { class: 'root-row' },
    icon('folder', 16),
    h('div', { class: 'root-text' }, h('bdi', { class: 'root-path', dir: 'ltr' }, path), chosen ? h('small', { class: 'muted' }, sentence('You chose {0}', place(chosen))) : null, off ? h('small', { class: 'muted' }, off.why) : null),
    off ? badge(off.label, state === 'missing' ? 'neutral' : 'warning') : null,
    fix,
    iconButton({ icon: 'close', size: 'sm', title: 'Remove', onClick: () => change(() => reported(api.forgetFolder(use, path))) })
  );
}

/** The folders allowed for `use`, or `none` when there are none. */
export function folderList(settings: AppSettings, use: FolderUse, none: string, change: (action: () => Promise<AppSettings | null>) => void): HTMLElement[] {
  const folders = settings.folders.filter((folder) => folder.use === use);
  return folders.length ? folders.map((folder) => folderRow(folder, change)) : [h('p', { class: 'muted' }, none)];
}
