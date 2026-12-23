/**
 * What Cortex shows instead of the chats while everything it saved is locked: encrypted, with no
 * key to open it (`chat_data_lock`). The data is still there, so nothing here invites the person
 * to start over: no sidebar, no new chat, no welcome. "Try again" asks the keychain once more, and
 * Cortex starts again when the key is back.
 *
 * With "Encrypt data on this computer" off only artifacts and the activity log are locked: the
 * chats work, and the artifacts' page says the same in its own place (`lockedArtifacts`).
 */
import { api } from '../core/api';
import type { DataLock, LockedBy } from '../core/generated/ipc';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { button, emptyState } from '../ui/ui';

/** Each cause in words, and what the person can do about it. */
const CAUSE: Record<LockedBy, { why: string; todo: string; orElse?: string }> = {
  keychainUnavailable: {
    why: 'The keychain is locked, or it does not answer. That is common just after the computer starts.',
    todo: 'Unlock the keychain. If your system asks for a password, it is usually the one you sign in with.',
  },
  noDefaultKeychain: {
    why: 'Your system has no default keychain at the moment.',
    todo: 'In your system’s password manager, set the keychain you used before as the default, and unlock it.',
  },
  keyMissing: {
    why: 'The keychain answers, but the key is not in it.',
    todo: 'If a program such as KeePassXC keeps your passwords, open it and unlock it.',
    orElse: 'If the keychain was cleared or replaced, or you changed computers, restore the old one from a backup.',
  },
  wrongKey: {
    why: 'The keychain gave a key, but it does not open all of them. It may be another key, or a file may be damaged.',
    todo: 'If the keychain was replaced, restore the one you used before from a backup.',
    orElse: 'If a file was damaged, restore Cortex’s folder from a backup.',
  },
};

/** For those who know what a key is: where the data is, and what is missing. */
function details(lock: DataLock, error: string | null): HTMLElement {
  return h(
    'details',
    {},
    h('summary', {}, 'Details'),
    h(
      'dl',
      {},
      h('dt', {}, 'Folder'),
      h('dd', { class: 'mono no-translate', dir: 'ltr' }, lock.folder),
      h('dt', {}, 'Key in the keychain'),
      h('dd', { class: 'mono no-translate', dir: 'ltr' }, 'connector:local:at-rest-key'),
      error ? h('dt', {}, 'Error') : null,
      error ? h('dd', { class: 'no-translate', dir: 'auto' }, error) : null
    )
  );
}

function draw(page: HTMLElement, lock: DataLock, tried: boolean, error: string | null = null) {
  const retry = button({ variant: 'primary', label: 'Try again', onClick: () => void tryAgain() });
  async function tryAgain() {
    retry.disabled = true;
    try {
      // Cortex closes and starts again when the key is back: then there is no answer.
      draw(page, (await api.unlockData()) ?? lock, true);
    } catch (e) {
      draw(page, lock, true, String(e));
    }
  }
  const { why, todo, orElse } = CAUSE[lock.reason];
  const status = h('span', { class: 'muted', role: 'status' });
  // Without the key itself, all that is left is the backup of it.
  const lost = lock.reason === 'keyMissing' || lock.reason === 'wrongKey';
  clear(
    page,
    h(
      'div',
      { class: 'data-locked-text' },
      icon('key', 28),
      h('h1', {}, 'Your data is locked'),
      h('p', {}, 'Nothing was deleted. Your chats are still on this computer, but Cortex cannot open them now.'),
      h('p', { class: 'muted' }, h('span', {}, 'They are encrypted, and your system keeps the key that opens them in its keychain, with your saved passwords.'), ' ', h('span', {}, why)),
      h('h2', {}, 'What to do'),
      h('ol', {}, h('li', {}, todo), orElse ? h('li', {}, orElse) : null, h('li', {}, 'Press “Try again”.')),
      h('p', {}, h('strong', {}, 'Do not delete Cortex’s folder: your chats are in it.'), ' ', lost ? h('span', {}, 'Without the key nobody can open them, not even Cortex.') : null),
      h('div', { class: 'data-locked-actions' }, retry, status),
      details(lock, error)
    )
  );
  retry.focus();
  // Once it is on the page, so that a screen reader says it.
  if (tried) requestAnimationFrame(() => status.append('Still locked.'));
}

/** Takes the place of the whole interface; Cortex starts again to leave it. */
export function showDataLocked(lock: DataLock) {
  const page = h('main', { class: 'data-locked' });
  document.body.append(page);
  draw(page, lock, false);
}

/** In place of "No artifacts yet" when they are locked: the rest of Cortex works meanwhile. */
export function lockedArtifacts(lock: DataLock, retry: () => void): HTMLElement {
  const { why, todo, orElse } = CAUSE[lock.reason];
  const el = emptyState('key', 'Your artifacts are locked', 'They are still on this computer, but Cortex cannot open them now, nor save new ones.', button({ variant: 'secondary', label: 'Try again', onClick: retry }));
  el.lastElementChild!.before(
    h(
      'p',
      { class: 'muted' },
      [why, todo, orElse ?? ''].map((sentence) => h('span', {}, sentence, ' '))
    )
  );
  return el;
}
