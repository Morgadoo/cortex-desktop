/** Settings → Updates: the version, the automatic check, the channel, diagnostics and the reset. */
import { call, invoke, shown } from '../core/call';
import { h } from '../ui/h';
import { toast } from '../ui/overlay';
import { button, card, switchInput } from '../ui/ui';
import type { CardContext, Cards } from './card';
import { row } from './row';

type Prefs = { updateChecks: boolean; updateChannel: 'stable' | 'preview' };

/** The preferences two rows edit, loaded once per drawing so neither writes over the other. */
const prefsOf = (ctx: CardContext) => ctx.once('diagnostics-prefs', () => invoke<Prefs>('chat_diagnostics_prefs'));

const save = (prefs: Prefs, said: string) =>
  void call('chat_set_diagnostics_prefs', { prefs })
    .then(() => toast(said))
    .catch(shown);

function versionRow(): HTMLElement {
  return row('Version', `You have Cortex ${window.cortexVersion ?? ''}. “Check now” asks GitHub once whether there is a newer one.`, button({ label: 'Check now', onClick: () => void call('chat_check_for_updates').catch(shown) }));
}

/** Off until the person turns it on; Privado skips it. */
async function automaticRow(ctx: CardContext): Promise<HTMLElement> {
  const prefs = await prefsOf(ctx);
  return row(
    'Check for updates automatically',
    'When on, Cortex asks GitHub at each start whether a newer version exists. Off by default, and skipped in Privado.',
    switchInput(prefs.updateChecks, (v) => {
      prefs.updateChecks = v;
      save(prefs, 'Saved. Takes effect at the next start.');
    })
  );
}

async function channelRow(ctx: CardContext): Promise<HTMLElement> {
  const prefs = await prefsOf(ctx);
  const channel = h('select', { class: 'input' }, h('option', { value: 'stable', selected: prefs.updateChannel === 'stable' }, 'Stable'), h('option', { value: 'preview', selected: prefs.updateChannel === 'preview' }, 'Preview'));
  channel.addEventListener('change', () => {
    prefs.updateChannel = channel.value === 'preview' ? 'preview' : 'stable';
    save(prefs, prefs.updateChannel === 'preview' ? 'You will get previews as they are published.' : 'You will get stable releases only.');
  });
  return row(
    'Update channel',
    'Stable gets published releases. Preview also gets pre-releases to try new features early; they may have rough edges. Going back to Stable takes effect at the next stable release newer than the version you have.',
    channel
  );
}

/** A diagnostics file for bug reports that holds no content. */
function diagnosticsCard(): HTMLElement {
  const save = button({
    icon: 'download',
    label: 'Export diagnostics',
    onClick: () =>
      void call<boolean>('chat_export_diagnostics')
        .then((saved) => saved && toast('Diagnostics saved.'))
        .catch(shown),
  });
  return card(
    h('h3', {}, 'Diagnostics'),
    h('p', { class: 'muted' }, 'Cortex sends nothing about you or your use. Chats, files and keys stay on this computer; requests go only to the providers and services you set up.'),
    row('Diagnostics for a bug report', 'A file with the app version, platform, settings and counts, without anything said, typed or stored.', save)
  );
}

/**
 * Starting over with tools and connectors (reset.rs): Cortex asks in a dialog of its own, then
 * restarts and clears them before anything reads them. Chats and other settings stay.
 */
function resetCard(): HTMLElement {
  return card(
    h('h3', {}, 'Reset'),
    row(
      'Reset tool and connection configuration',
      'Removes your MCP servers and your email connection, with their saved passwords and keys, resets the settings and permissions of tools, and forgets the folders and shell access you allowed. Your chats, artifacts, models, AI services, messengers and other settings stay.',
      button({ variant: 'danger', label: 'Reset and restart…', onClick: () => void call('reset_local_configuration').catch(shown) })
    )
  );
}

export const updateCards = {
  'app-version': versionRow,
  'check-for-updates-at-start': automaticRow,
  'update-channel': channelRow,
  'updates-and-diagnostics': diagnosticsCard,
  reset: resetCard,
} satisfies Cards;
