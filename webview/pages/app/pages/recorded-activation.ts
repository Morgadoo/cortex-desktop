/**
 * Activation decisions for a recorded routine result, without browser or canvas imports.
 * The production adapter supplies IPC, navigation and the artifact panel; tests can supply
 * the same boundaries with local fakes.
 */
import type { RoutineOutput, RoutineResults } from '../core/generated/ipc';
import { recordedOutputsFor, uniqueRoutineReport, type RecordedIdentity } from './recorded-results-model';

export interface RecordedTarget extends RecordedIdentity {
  artifactId: string;
  versionId: string;
  /** When set, the output must have this report role as well as the exact pair. */
  report?: boolean;
}

export interface RecordedActivationIo {
  visit: () => number;
  read: (identity: RecordedIdentity, expected?: [string, string]) => Promise<RoutineResults | null>;
  navigate: (chat: string) => void;
  open: (target: RecordedTarget, destinationVisit: number) => Promise<boolean>;
}

function present(value: unknown): value is string {
  return typeof value === 'string' && value.trim().length > 0;
}

/** Select only an unambiguous exact artifact/version pair, optionally with its report role. */
export function exactRecordedOutput(outputs: readonly RoutineOutput[] | null | undefined, target: Pick<RecordedTarget, 'artifactId' | 'versionId' | 'report'>): RoutineOutput | null {
  if (!present(target.artifactId) || !present(target.versionId) || !outputs) return null;
  const matches = outputs.filter((output) => output.artifactId === target.artifactId && output.versionId === target.versionId);
  if (matches.length !== 1) return null;
  const output = matches[0]!;
  return target.report === undefined || output.report === target.report ? output : null;
}

function outputsOf(result: RoutineResults | null, identity: RecordedIdentity): RoutineOutput[] | null {
  return result ? recordedOutputsFor(result, identity) : null;
}

/**
 * Recheck a requested pair at activation, then navigate to its original chat only after the
 * metadata still matches. The canvas adapter performs the second, exact-version check.
 */
export async function activateRecordedTarget(target: RecordedTarget, sourceVisit: number, io: RecordedActivationIo): Promise<boolean> {
  const result = await io.read(target, [target.artifactId, target.versionId]);
  if (io.visit() !== sourceVisit) return false;
  const output = exactRecordedOutput(outputsOf(result, target), target);
  if (!output) return false;
  io.navigate(target.chat);
  const destinationVisit = io.visit();
  return io.open(target, destinationVisit);
}

/** Resolve the unique recorded report, then activate that exact pair with a fresh read. */
export async function activateRecordedReport(identity: RecordedIdentity, sourceVisit: number, io: RecordedActivationIo): Promise<boolean> {
  const result = await io.read(identity);
  if (io.visit() !== sourceVisit) return false;
  const report = uniqueRoutineReport(outputsOf(result, identity));
  if (!report || !present(report.artifactId) || !present(report.versionId)) return false;
  return activateRecordedTarget({ ...identity, artifactId: report.artifactId, versionId: report.versionId, report: true }, sourceVisit, io);
}
