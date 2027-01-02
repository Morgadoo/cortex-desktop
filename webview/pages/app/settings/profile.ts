/** Settings cards about the user and their data: profile, data, storage, sync, encryption and imports. */
import { row } from './row';
import { switchInput } from '../ui/ui';
import { call, invoke, reported } from '../core/call';
import { api } from '../core/api';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { confirmDialog, modal, toast } from '../ui/overlay';
import { fileSize } from '../core/format';
import { changed, state } from '../core/state';
import { programmer } from '../core/prefs';
import { button, card, modalHeader } from '../ui/ui';
import { uploadsCard } from '../chat/uploads';
import { sharedLinksCard } from '../canvas/share';
import type { Cards } from './card';
import { codeLinkCard } from './code-link';
import { deleteAllButton, recentlyDeletedCard } from './delete-chats';
import { plural } from '../core/plural';
import { dateLabel } from '../core/clock';
import { interfaceLanguage } from '../core/i18n';
import { openActivityLog } from './activity-log';
import { activity } from '../ui/activity';
import { dateTime, formatWhen } from '../core/locale';
import { syncTotals } from '../core/sync-totals';
import type { SyncTotals } from '../core/generated/ipc';

/** All of them, since the person accepts all of them. */
const fileNames = (names: string[]): HTMLElement => h('pre', { class: 'step-pre no-translate', dir: 'ltr' }, names.join('\n'));

/** Files that are not encrypted where all the others are: not used until the person says so. */
function waitingFiles(paths: string[]): HTMLElement {
  const use = button({
    variant: 'secondary',
    size: 'sm',
    label: 'Encrypt and use',
    onClick: async () => {
      if (!(await confirmDialog('Encrypt and use?', 'Do it only if you know where this came from, for example a backup you put back. Cortex encrypts it and starts again.', 'Encrypt and use', false))) return;
      use.disabled = true;
      await call('chat_use_plain_files', { paths }).catch(() => undefined);
      // Starting again was not possible, or nothing was changed.
      use.disabled = false;
    },
  });
  return h(
    'div',
    { class: 'card-notes' },
    h(
      'p',
      { class: 'hint' },
      plural(paths.length, {
        one: '{0} file is not encrypted, and the others are. Cortex left it as it is and does not use it.',
        other: '{0} files are not encrypted, and the others are. Cortex left them as they are and does not use them.',
      })
    ),
    fileNames(paths),
    use
  );
}

/** Encryption at rest: conversations and everything Cortex keeps, sealed with a keychain key. */
export function encryptionCard(): HTMLElement {
  type Status = { enabled: boolean; locked: boolean; sealed: number; plain: number; converting: number; waiting: string[]; failed: { path: string; reason: string }[] };
  const box = card();
  const render = (s: Status | null) => {
    const busy = h('p', { class: 'muted small' });
    const sw = switchInput(!!s?.enabled, async (v) => {
      if (!v && !(await confirmDialog('Decrypt your data?', 'Every chat, knowledge page and the rest are written back in the clear on this computer, and the key is removed from the keychain.', 'Decrypt'))) return void render(s);
      clear(busy, activity('loading'), v ? ' Encrypting…' : ' Decrypting…');
      try {
        const n = await call<number>('chat_set_encryption', { on: v });
        toast(
          v
            ? plural(n, { one: 'Encrypted {0} file. New ones are encrypted as they are saved.', other: 'Encrypted {0} files. New ones are encrypted as they are saved.' })
            : plural(n, { one: 'Decrypted {0} file.', other: 'Decrypted {0} files.' })
        );
      } catch {
        // Already shown.
      }
      await refresh();
    });
    clear(
      box,
      h('h3', {}, 'Encrypt data on this computer'),
      h(
        'p',
        { class: 'muted' },
        'Encrypts your chats, memories, knowledge, projects, agents, routines, artifacts, libraries and backups. The key is in your system’s keychain, so someone who copies Cortex’s folder can’t read them. Not encrypted: the browser profiles of agents, with their sign-ins, the homes of agents, with what they install and save, files that code works on, skills, and usage statistics, which hold no text from your chats. Other programs need to read those. What you export isn’t encrypted either.'
      ),
      h(
        'p',
        { class: 'muted' },
        'Also not encrypted: what you typed and have not sent yet (drafts, queued messages and comments on changes), your settings and connections, the index of your notes folder with its headings and properties, copies made before an update, and the eval cases and runs of the last day that were there before you turned this on.'
      ),
      row(
        'Encrypt data',
        s?.locked
          ? 'On, but the key could not be read from the keychain: unlock it and restart Cortex.'
          : s?.enabled
            ? s.plain
              ? plural(s.sealed, { one: '{0} file encrypted, {1} not yet.', other: '{0} files encrypted, {1} not yet.' }, s.plain)
              : plural(s.sealed, { one: '{0} file encrypted.', other: '{0} files encrypted.' })
            : 'Off: files are plain JSON on this computer.',
        sw
      ),
      s?.converting && !s.locked
        ? h(
            'p',
            { class: 'muted small' },
            activity('loading'),
            ' ',
            s.enabled
              ? plural(s.converting, { one: 'Still encrypting restore points: {0} copy left.', other: 'Still encrypting restore points: {0} copies left.' })
              : plural(s.converting, { one: 'Still decrypting restore points: {0} copy left.', other: 'Still decrypting restore points: {0} copies left.' })
          )
        : null,
      s?.waiting.length ? waitingFiles(s.waiting) : null,
      s?.failed.length
        ? h(
            'div',
            { class: 'card-notes' },
            h(
              'p',
              { class: 'hint' },
              plural(s.failed.length, {
                one: '{0} file could not be encrypted and is still in the clear. Cortex tries again when it next starts.',
                other: '{0} files could not be encrypted and are still in the clear. Cortex tries again when it next starts.',
              })
            ),
            fileNames(s.failed.map((file) => `${file.path}: ${file.reason}`))
          )
        : null,
      busy
    );
    // The app goes on with them by itself, also after a restart.
    if (s?.converting) setTimeout(() => box.isConnected && void refresh(), 2000);
  };
  const refresh = async () => render(await invoke<Status>('chat_encryption_status').catch(() => null));
  render(null);
  void invoke<Status>('chat_encryption_status')
    .then(render)
    .catch(() => undefined);
  return box;
}

interface CodingSession {
  path: string;
  source: 'claude-code' | 'codex';
  folder: string;
  title: string;
  messages: number;
  updatedAt: string | null;
  imported: boolean;
}

/**
 * Sessions from other coding agents (Vibe Desktop imports them too): Claude Code and Codex
 * sessions on this computer, picked and brought in as Code chats in their project folders.
 */
export function importCodingSessions() {
  void modal((close) => {
    const list = h('div', { class: 'hook-list import-list' }, h('div', { class: 'status-line' }, activity('loading'), ' Looking for sessions…'));
    const picked = new Set<string>();
    const go = button({
      variant: 'primary',
      label: 'Import',
      onClick: async () => {
        if (!picked.size) return toast('Pick the sessions to import.', 'error');
        try {
          const ids = await call<string[]>('chat_import_coding_sessions', { paths: [...picked] });
          toast(plural(ids.length, { one: 'Imported {0} session as Code chats.', other: 'Imported {0} sessions as Code chats.' }));
          window.dispatchEvent(new Event('chat:conversations-changed'));
          close();
        } catch {
          // Already shown.
        }
      },
    });
    void invoke<CodingSession[]>('chat_find_coding_sessions')
      .then((found) =>
        clear(
          list,
          found.length
            ? found.map((s) => {
                const box = h('input', { type: 'checkbox', checked: false });
                box.addEventListener('change', () => (box.checked ? picked.add(s.path) : picked.delete(s.path)));
                const when = s.updatedAt ? formatWhen(s.updatedAt, { dateStyle: 'medium' }) : '';
                return h(
                  'label',
                  { class: 'hook-row import-row' },
                  box,
                  h(
                    'div',
                    { class: 'grow share-row' },
                    h('div', {}, h('strong', { class: 'no-translate' }, s.title || 'Untitled')),
                    h('div', { class: `muted small share-url${s.folder ? ' mono no-translate' : ''}` }, s.folder || '(no folder)'),
                    h(
                      'div',
                      { class: 'muted small' },
                      [s.source === 'codex' ? 'Codex' : 'Claude Code', plural(s.messages, { one: '{0} message', other: '{0} messages' }), when, s.imported ? 'imported before: updates it' : ''].filter(Boolean).join(' · ')
                    )
                  )
                );
              })
            : h('p', { class: 'muted' }, 'No Claude Code or Codex sessions were found on this computer (~/.claude/projects, ~/.codex/sessions).')
        )
      )
      .catch((e) => clear(list, h('p', { class: 'error-text' }, String(e))));
    return h(
      'div',
      { class: 'dialog-small wide' },
      modalHeader('Import coding sessions', close, { flush: true }),
      h('p', { class: 'muted' }, 'Sessions from Claude Code and Codex become Code chats in their project folder: what was said is kept, and each tool step is a short line. Importing one again updates it.'),
      list,
      h('div', { class: 'dialog-actions' }, button({ variant: 'secondary', label: 'Cancel', onClick: close }), go)
    );
  });
}

/** Storage, backups and anything damaged (advanced); the bin is its own card, `recentlyDeletedCard`. */
function storageCard(): HTMLElement {
  const dataCard = card();
  const renderData = async () => {
    const health = await api.storageHealth();
    const size = fileSize(Math.max(1000, health.bytes));
    const refresh = () => {
      window.dispatchEvent(new Event('chat:conversations-changed'));
      void renderData();
    };
    clear(
      dataCard,
      h('h3', {}, 'Storage and backups'),
      h(
        'p',
        { class: 'muted' },
        plural(health.conversations, { one: '{0} chat, {1} on this device.', other: '{0} chats, {1} on this device.' }, size),
        ' ',
        health.newestBackup
          ? plural(
              health.backupDays,
              {
                one: 'A copy of each chat is kept before its first change of the day, for {1} days ({0} day so far, newest {2}).',
                other: 'A copy of each chat is kept before its first change of the day, for {1} days ({0} days so far, newest {2}).',
              },
              health.keepDays,
              health.newestBackup ? dateLabel(health.newestBackup, interfaceLanguage()) : ''
            )
          : `A copy of each chat is kept before its first change of the day, for ${health.keepDays} days.`
      ),
      health.damaged.length
        ? h(
            'div',
            { class: 'data-warning' },
            h('strong', {}, plural(health.damaged.length, { one: '{0} chat file cannot be read', other: '{0} chat files cannot be read' })),
            health.damaged.map((d) =>
              h(
                'div',
                { class: 'data-row' },
                h('span', { class: 'grow mono' }, d.id),
                d.backup
                  ? button({
                      variant: 'secondary',
                      size: 'sm',
                      label: `Restore the ${dateLabel(d.backup, interfaceLanguage())} backup`,
                      onClick: async () => {
                        try {
                          await reported(api.recoverConversation(d.id));
                          toast('Restored from the backup.');
                          refresh();
                        } catch {
                          // Already shown.
                        }
                      },
                    })
                  : h('span', { class: 'muted' }, 'No backup yet; the file is kept as it is.')
              )
            )
          )
        : null
    );
  };
  void renderData();
  return dataCard;
}

function yourProfileCard(): HTMLElement {
  const name = h('input', { class: 'input', value: state.instructions.name, placeholder: 'Your name' });
  const save = h('button', { class: 'btn btn-primary' }, 'Save');
  save.addEventListener('click', async () => {
    state.instructions = { ...state.instructions, name: name.value.trim() };
    await api.saveInstructions(state.instructions);
    toast('Profile saved.');
    changed();
  });
  return card(
    h('h3', {}, 'Your profile'),
    h('p', { class: 'muted' }, 'Everything stays on this device. Chats are saved as files in the app’s config folder; API keys are stored in the OS keychain.'),
    h('label', { class: 'field-label' }, 'Name'),
    name,
    h('p', { class: 'hint' }, 'Used in the greeting and shared with the model so it can address you.'),
    h('div', { class: 'card-actions' }, save)
  );
}

function yourDataCard(): HTMLElement {
  return card(
    h('h3', {}, 'Your data'),
    h(
      'p',
      { class: 'muted' },
      'Export every chat as Markdown, with a copy of your projects, agents, tasks, knowledge, skills and libraries, and of the backups and the trash. The copy includes usage statistics: tools and models, times, tokens, costs and how each call ended. Not included: shared links and their pages, the sign-ins in your agents’ browsers, the message box’s history, what is in your system’s keychain, your connections, some settings, downloaded models and restore points. The copy is not encrypted: keep it somewhere safe.'
    ),
    h(
      'div',
      { class: 'card-actions start' },
      h(
        'button',
        {
          class: 'btn btn-secondary',
          on: {
            click: async () => {
              try {
                const done = await call<string | null>('chat_export_all');
                if (done) toast(done);
              } catch {
                // Already shown.
              }
            },
          },
        },
        icon('download', 15),
        'Export all data'
      ),
      button({
        variant: 'secondary',
        icon: 'upload',
        label: 'Import from ChatGPT or Claude',
        title: 'Choose the data export zip, or its conversations.json',
        onClick: async () => {
          try {
            const report = await call<{ imported: number; skipped: number; source: string } | null>('chat_import_conversations');
            if (!report) return;
            toast(
              report.skipped
                ? plural(report.imported, { one: 'Imported {0} {1} chat ({2} empty skipped).', other: 'Imported {0} {1} chats ({2} empty skipped).' }, report.source, report.skipped)
                : plural(report.imported, { one: 'Imported {0} {1} chat.', other: 'Imported {0} {1} chats.' }, report.source)
            );
            window.dispatchEvent(new Event('chat:conversations-changed'));
          } catch {
            // Already shown.
          }
        },
      }),
      // What the assistant did, for everyone: the log itself is an advanced setting (R6.11).
      button({ variant: 'secondary', icon: 'list', label: 'Activity log', title: 'What the assistant did: tools, approvals, models and what was sent to the cloud', onClick: () => void openActivityLog() }),
      deleteAllButton()
    )
  );
}

/** The cards of this module, by the schema's setting id (see `cards.ts`). */
export const profileCards = {
  'your-profile': yourProfileCard,
  'your-data': yourDataCard,
  'uploaded-files': uploadsCard,
  'recently-deleted': recentlyDeletedCard,
  'storage-and-backups': storageCard,
  'encrypt-data': encryptionCard,
  'sync-between-devices': syncCard,
  'shared-links': sharedLinksCard,
  // Claude Code and Codex sessions as Code chats: the action is on the Code home now.
  'import-coding-sessions': (ctx) => codeLinkCard(ctx, 'Import coding sessions', null),
  'i-m-a-programmer': programmerRow,
} satisfies Cards;

/**
 * "I'm a programmer" again after the welcome (R2.7): the same stored preference. The sidebar and
 * Ctrl+K show Code at once (`changed()` redraws them).
 */
function programmerRow(): HTMLElement {
  return row(
    'I’m a programmer',
    'Shows Code in the sidebar, for repositories and coding tasks.',
    switchInput(programmer.get(), (v) => {
      programmer.set(v);
      changed();
    })
  );
}

/** The first five of `names`, and how many more there are. */
const firstNames = (names: string[]): string => names.slice(0, 5).join(', ') + (names.length > 5 ? ` +${names.length - 5}` : '');

const THINGS: Record<string, string> = {
  agents: 'Agents',
  memories: 'Memories',
  knowledge: 'Pages',
  projects: 'Projects',
  instructions: 'Instructions',
  conversations: 'Chats',
  'artifact-store': 'Artifacts',
  skills: 'Skills',
  'confidential-memories': 'Confidential memories',
  'confidential-knowledge': 'Confidential pages',
};

/** Why a sync stopped at a limit (`TOO_LARGE` and `TOO_MUCH` in `sync/place.rs`), the first after the file's name. */
const SYNC_LIMITS = [
  'This file in the sync folder is too large, so nothing was synced. Nothing was changed or deleted. It may be damaged: your sync service may have an earlier version.',
  'The sync folder holds more than 4 GB, which is more than Cortex can sync. Nothing was changed or deleted. To go on, remove what you no longer need on each computer and choose an empty sync folder.',
];

/** The app's name for the synced file at `path`, also once it was set aside; a title or another path as it is. */
function thing(path: string): HTMLElement {
  const at = /^(?:chat\/sync-kept\/(?:artifacts\/)?[0-9a-f]{12}\/)?(?:chat\/(?:canvases\/(?=confidential-))?|(?=skills\/))([a-z-]+)[/.]/.exec(path);
  const name = at && THINGS[at[1]!];
  return h('span', { class: name ? undefined : 'no-translate', dir: 'auto' }, name || path);
}

/**
 * Sync between devices (Osaurus): conversations, agents, knowledge, memories, projects, canvases
 * and skills, encrypted with a passphrase, through a folder a sync service mirrors.
 */
export function syncCard(): HTMLElement {
  type Lists = Record<'lastLinks' | 'lastKept' | 'lastExtra' | 'lastUnread' | 'lastDamaged' | 'lastMended' | 'lastErrors', string[]>;
  type View = Lists & { folder: string | null; everyMinutes: number; lastSync: string | null; lastTotals: SyncTotals | null; hasPassphrase: boolean };
  let view: View = { folder: null, everyMinutes: 0, lastSync: null, lastTotals: null, lastLinks: [], lastKept: [], lastExtra: [], lastUnread: [], lastDamaged: [], lastMended: [], lastErrors: [], hasPassphrase: false };
  const box = card();
  const things = (paths: string[]) => [...paths.slice(0, 5).flatMap((path, i) => [i ? ', ' : null, thing(path)]), paths.length > 5 ? ` +${paths.length - 5}` : null];
  const render = () => {
    let folder = view.folder ?? '';
    const folderLabel = h('span', { class: folder ? 'grow mono root-path' : 'grow muted' }, folder || 'No folder chosen');
    const choose = button({
      variant: 'secondary',
      size: 'sm',
      icon: 'folder',
      label: folder ? 'Change' : 'Choose folder',
      onClick: async () => {
        const dir = (await api.pickDirectory())?.path;
        if (dir) {
          folder = dir;
          folderLabel.textContent = dir;
          folderLabel.className = 'grow mono root-path';
        }
      },
    });
    const passphrase = h('input', {
      class: 'input',
      type: 'password',
      autocomplete: 'new-password',
      placeholder: view.hasPassphrase ? 'Saved in the keychain; type to change' : 'At least 8 characters, the same on every device',
      'aria-label': 'Sync passphrase',
    });
    const every = h(
      'select',
      { class: 'input', 'aria-label': 'How often' },
      ...[
        [0, 'Only when I press Sync now'],
        [5, 'Every 5 minutes'],
        [15, 'Every 15 minutes'],
        [60, 'Every hour'],
      ].map(([v, label]) => h('option', { value: String(v), selected: view.everyMinutes === v }, String(label)))
    );
    const last = view.lastSync && (view.lastTotals ? `Last sync ${dateTime(view.lastSync)}: ${syncTotals(view.lastTotals)}` : `Last sync ${dateTime(view.lastSync)}`);
    const status = h('p', { class: 'muted small' }, last || (view.folder ? 'Not synced yet.' : ''));
    const save = async () => {
      if (!folder) return toast('Choose the folder your sync service mirrors.', 'error');
      try {
        view = await call<View>('chat_save_sync_settings', { folder, everyMinutes: Number(every.value), passphrase: passphrase.value || null });
        toast('Sync is set up.');
        await reported(syncNow());
      } catch {
        // Already shown.
      }
    };
    const syncNow = async () => {
      clear(status, activity('loading'), ' Syncing…');
      try {
        toast(syncTotals(await call<SyncTotals>('chat_sync_now')));
        window.dispatchEvent(new Event('chat:conversations-changed'));
      } catch {
        // Already shown.
      }
      view = await invoke<View>('chat_sync_settings').catch(() => view);
      render();
    };
    clear(
      box,
      h('h3', {}, 'Sync between devices'),
      h(
        'p',
        { class: 'muted' },
        'Keep chats, agents, knowledge, memories, projects, canvases and skills the same on your computers through a folder that Syncthing, Nextcloud, Dropbox, iCloud Drive or OneDrive mirrors. Everything is encrypted with your passphrase before it is written there; settings, API keys and the vault stay on each device.'
      ),
      h('label', { class: 'field-label' }, 'Folder'),
      h('div', { class: 'root-row' }, icon('folder', 16), folderLabel, choose),
      h('label', { class: 'field-label' }, 'Passphrase'),
      passphrase,
      h('label', { class: 'field-label' }, 'Sync automatically'),
      every,
      status,
      h(
        'div',
        { class: 'card-notes' },
        view.lastErrors.length
          ? h(
              'div',
              { class: 'error-card' },
              icon('close', 16),
              h(
                'div',
                { class: 'grow' },
                h('strong', {}, 'Some things did not sync:'),
                view.lastErrors.slice(0, 5).map((why) => {
                  const limit = SYNC_LIMITS.find((said) => why.endsWith(said));
                  if (limit) return h('div', {}, h('span', { class: 'no-translate', dir: 'auto' }, why.slice(0, -limit.length)), h('span', {}, limit));
                  const [path, ...reason] = why.split(': ');
                  return h('div', {}, thing(path!), ': ', h('span', { class: 'no-translate', dir: 'auto' }, reason.join(': ')));
                })
              )
            )
          : null,
        view.lastDamaged.length
          ? h(
              'div',
              { class: 'error-card' },
              icon('close', 16),
              h(
                'div',
                { class: 'grow' },
                h('strong', {}, 'Damaged on this device:'),
                ' ',
                things(view.lastDamaged),
                h('div', {}, 'Cortex cannot read this and found no good copy in the sync folder. It was left as it is and not sent, so your other devices keep theirs. The rest synced.')
              )
            )
          : null,
        view.lastMended.length
          ? h(
              'p',
              { class: 'hint' },
              h('span', {}, 'This was damaged on this device, so the copy from your other devices is in use. What you changed here since the last sync may be missing. The damaged file was set aside:'),
              ' ',
              things(view.lastMended)
            )
          : null,
        view.lastKept.length
          ? h('p', { class: 'hint' }, h('span', {}, 'The last time something changed on two devices before they synced, both versions were kept. The later one is in use; this is the other:'), ' ', things(view.lastKept))
          : null,
        [...view.lastKept, ...view.lastMended].some((name) => name.startsWith('chat/sync-kept/'))
          ? h(
              'p',
              { class: 'hint' },
              'Files were set aside in a folder of their own, and nothing clears it. Those that are encrypted can be read after “Export all data”.',
              ' ',
              h('button', { class: 'link-btn', type: 'button', on: { click: () => void call('chat_open_sync_kept').catch(() => undefined) } }, 'Open the folder')
            )
          : null,
        view.lastUnread.length
          ? h(
              'p',
              { class: 'hint' },
              plural(
                view.lastUnread.length,
                {
                  one: 'Cortex could not read all of {0} artifact: {1}. Until it can, the contents of artifacts that you delete can stay in the sync folder and on your devices, encrypted.',
                  other: 'Cortex could not read all of {0} artifacts: {1}. Until it can, the contents of artifacts that you delete can stay in the sync folder and on your devices, encrypted.',
                },
                firstNames(view.lastUnread)
              )
            )
          : null,
        view.lastExtra.length
          ? h(
              'p',
              { class: 'hint' },
              plural(
                view.lastExtra.length,
                {
                  one: '{0} file in the sync folder is not one of Cortex’s, so it was left alone: {1}. Sync services make such copies when two devices write at the same time. You can delete it.',
                  other: '{0} files in the sync folder are not Cortex’s, so they were left alone: {1}. Sync services make such copies when two devices write at the same time. You can delete them.',
                },
                firstNames(view.lastExtra)
              )
            )
          : null,
        view.lastLinks.length
          ? h(
              'p',
              { class: 'hint' },
              plural(view.lastLinks.length, { one: '{0} link was left out, because sync does not follow links: {1}', other: '{0} links were left out, because sync does not follow links: {1}' }, view.lastLinks.slice(0, 5).join(', '))
            )
          : null
      ),
      h(
        'div',
        { class: 'card-actions' },
        view.folder
          ? button({
              variant: 'secondary',
              label: 'Turn off',
              onClick: async () => {
                if (!(await confirmDialog('Turn off sync?', 'This device stops syncing and forgets the passphrase. Nothing is deleted here or in the folder.'))) return;
                view = await invoke<View>('chat_save_sync_settings', { folder: null, everyMinutes: 0, passphrase: null });
                render();
              },
            })
          : null,
        view.folder ? button({ variant: 'secondary', icon: 'reset', label: 'Sync now', onClick: () => void syncNow() }) : null,
        button({ variant: 'primary', label: 'Save', onClick: () => void save() })
      )
    );
  };
  render();
  void invoke<View>('chat_sync_settings')
    .then((v) => {
      view = v;
      render();
    })
    .catch(() => undefined);
  return box;
}
