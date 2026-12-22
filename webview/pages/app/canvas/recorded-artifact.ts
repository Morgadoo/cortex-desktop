import type { Artifact } from './artifact-model';

/**
 * How opening a recorded result ended. `left`: the person moved on, so say nothing. `draft`: the
 * same document has unsaved edits, which stay. `private`: only its chat may be shown from here.
 */
export type RecordedOutcome = 'opened' | 'left' | 'draft' | 'private' | 'unavailable';

/** A run binds one stored version. A title, position or birth conversation cannot identify it. */
export function recordedVersionIndex(artifact: Artifact, id: string, versionId: string): number | null {
  if (!id?.trim() || !versionId?.trim() || artifact?.id !== id || !Array.isArray(artifact.versions)) return null;
  if (artifact.classification === 'confidential' || artifact.classification === 'restricted') return null;
  let match: number | null = null;
  for (const [index, version] of artifact.versions.entries()) {
    if (version?.id !== versionId) continue;
    if (match !== null) return null;
    match = index;
  }
  return match;
}

interface RecordedOpen {
  current: () => boolean;
  /** The shell's monotonic visit number; Back to the same view is still a new visit. */
  visit: () => number;
  /** Whether this artifact has unsaved edits, which opening another version would hide. */
  hasDraft: () => boolean;
  get: (id: string) => Promise<Artifact>;
  onReady: () => void;
  frame: (done: () => void) => void;
  show: (artifact: Artifact, index: number) => boolean;
}

/** Check the source visit before navigation and the destination visit once its panel has mounted. */
export async function openRecordedVersion(id: string, versionId: string, open: RecordedOpen): Promise<RecordedOutcome> {
  let activeVisit = open.visit();
  /** Why it must stop here, or `null` to go on. */
  const stop = (): RecordedOutcome | null => (open.visit() !== activeVisit || !open.current() ? 'left' : open.hasDraft() ? 'draft' : null);
  if (!id?.trim() || !versionId?.trim()) return 'unavailable';
  const before = stop();
  if (before) return before;
  const artifact = await open.get(id);
  const read = stop();
  if (read) return read;
  const index = recordedVersionIndex(artifact, id, versionId);
  if (index === null) return 'unavailable';
  open.onReady();
  // `onReady` may synchronously navigate to the original chat. That destination is the visit
  // this read must belong to; leaving and returning to it later changes the visit number.
  activeVisit = open.visit();
  const ready = stop();
  if (ready) return ready;
  await new Promise<void>((resolve) => open.frame(() => open.frame(resolve)));
  return stop() ?? (open.show(artifact, index) ? 'opened' : 'unavailable');
}
