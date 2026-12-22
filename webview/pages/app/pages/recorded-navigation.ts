/**
 * Resolve and open a result only through its recorded invocation. Gallery birth records, chat
 * titles and current model settings are not identities: every activation gets a fresh local
 * metadata check, and the canvas then checks the exact stored version in the same response.
 */
import { invoke } from '../core/call';
import type { RoutineOutput, RoutineResults } from '../core/generated/ipc';
import { navigate, state } from '../core/state';
import { openRecordedArtifact } from '../canvas/artifact-panel';
import { activateRecordedReport, activateRecordedTarget, type RecordedActivationIo, type RecordedTarget } from './recorded-activation';
import { recordedOutputsFor, type RecordedIdentity } from './recorded-results-model';

export { activateRecordedReport, activateRecordedTarget, exactRecordedOutput } from './recorded-activation';
export { recordedOutputsFor, type RecordedIdentity } from './recorded-results-model';
export type { RecordedTarget } from './recorded-activation';

async function readRecordedResult(identity: RecordedIdentity, expected?: [string, string]): Promise<RoutineResults | null> {
  return invoke<RoutineResults>('list_run_outputs', {
    agent: identity.agent,
    task: identity.task,
    run: identity.run,
    expected: expected ?? null,
  }).catch(() => null);
}

/** Read metadata only; a failed or private lookup is an unavailable result, not a gallery fallback. */
export async function readRecordedOutputs(identity: RecordedIdentity, expected?: [string, string]): Promise<RoutineOutput[] | null> {
  const result = await readRecordedResult(identity, expected);
  return result ? recordedOutputsFor(result, identity) : null;
}

const activationIo: RecordedActivationIo = {
  visit: () => state.visit,
  read: readRecordedResult,
  navigate: (chat) => navigate({ kind: 'chat', id: chat }),
  open: (target, destinationVisit) =>
    openRecordedArtifact(
      target.artifactId,
      target.versionId,
      () => state.visit === destinationVisit && state.view.kind === 'chat' && state.view.id === target.chat,
      () => undefined
    ).catch(() => false),
};

/**
 * Open one recorded pair beside its original chat. The second metadata read requires the pair,
 * so a deletion or contradictory binding between expansion and activation cannot open something
 * else. `sourceVisit` also rejects a response from a page the person has already left.
 */
export async function openRecordedTarget(target: RecordedTarget, sourceVisit = state.visit): Promise<boolean> {
  return activateRecordedTarget(target, sourceVisit, activationIo);
}

/** Resolve the single recorded report, then recheck that exact pair before navigating. */
export async function openRecordedReport(identity: RecordedIdentity, sourceVisit = state.visit): Promise<boolean> {
  return activateRecordedReport(identity, sourceVisit, activationIo);
}
