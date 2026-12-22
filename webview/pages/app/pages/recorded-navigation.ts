/**
 * Resolve and open a result only through its recorded invocation. Gallery birth records, chat
 * titles and current model settings are not identities: every activation gets a fresh local
 * metadata check, and the canvas then checks the exact stored version in the same response.
 */
import { invoke } from '../core/call';
import type { RoutineResults } from '../core/generated/ipc';
import { navigate, state } from '../core/state';
import { openRecordedArtifact } from '../canvas/artifact-panel';
import type { RecordedOutcome } from '../canvas/recorded-artifact';
import { toast } from '../ui/overlay';
import { activateRecordedReport, activateRecordedTarget, type RecordedActivationIo, type RecordedTarget } from './recorded-activation';
import type { RecordedIdentity } from './recorded-results-model';

/** Read metadata only; a failed read is an unavailable result, not a gallery fallback. */
export async function readRecordedResult(identity: RecordedIdentity, expected?: [string, string]): Promise<RoutineResults | null> {
  return invoke<RoutineResults>('list_run_outputs', {
    agent: identity.agent,
    task: identity.task,
    run: identity.run,
    expected: expected ?? null,
  }).catch(() => null);
}

export const PRIVATE_RESULT = 'This result is private. You can open it from the Library.';
export const MISSING_RESULT = 'This result is no longer available.';

const activationIo: RecordedActivationIo = {
  visit: () => state.visit,
  read: readRecordedResult,
  navigate: (chat) => navigate({ kind: 'chat', id: chat }),
  open: (target, destinationVisit) => {
    const current = () => state.visit === destinationVisit && state.view.kind === 'chat' && state.view.id === target.chat;
    return openRecordedArtifact(target.artifactId, target.versionId, current, () => undefined).catch((): RecordedOutcome => (current() ? 'unavailable' : 'left'));
  },
};

/** Say why nothing opened, unless the person has already gone somewhere else. */
function explain(outcome: RecordedOutcome) {
  if (outcome === 'private') toast(PRIVATE_RESULT);
  else if (outcome === 'draft') toast('This document has unsaved edits. Save or cancel them to see this result.');
  else if (outcome === 'unavailable') toast(MISSING_RESULT, 'error');
}

/**
 * Open one recorded pair beside its original chat. The second metadata read requires the pair,
 * so a deletion or contradictory binding between expansion and activation cannot open something
 * else. A response for a page the person has already left does nothing.
 */
export async function openRecordedTarget(target: RecordedTarget): Promise<void> {
  explain(await activateRecordedTarget(target, state.visit, activationIo));
}

/** Resolve the single recorded report, then recheck that exact pair before navigating. */
export async function openRecordedReport(identity: RecordedIdentity): Promise<void> {
  explain(await activateRecordedReport(identity, state.visit, activationIo));
}
