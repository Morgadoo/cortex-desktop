/** What a sync did, as one line in the interface's language. */
import type { SyncTotals } from './generated/ipc';
import { translate } from './i18n';
import { plural } from './plural';

/** "2 sent · 1 received". Each part is translated by itself, with the plural forms of its count. */
export function syncTotals(did: SyncTotals): string {
  const parts = [
    did.sent && plural(did.sent, { one: '{0} sent', other: '{0} sent' }),
    did.received && plural(did.received, { one: '{0} received', other: '{0} received' }),
    did.deleted && plural(did.deleted, { one: '{0} deleted', other: '{0} deleted' }),
    did.conflicts && plural(did.conflicts, { one: '{0} kept in two versions', other: '{0} kept in two versions' }),
    did.errors && plural(did.errors, { one: '{0} error', other: '{0} errors' }),
  ].filter((part) => part !== 0);
  return (parts.length ? parts : ['Everything was already in sync.']).map((part) => translate(part) ?? part).join(' · ');
}
