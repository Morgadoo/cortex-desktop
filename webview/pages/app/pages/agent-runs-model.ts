/**
 * The bar of each run on an agent's page (R6.20, after Raycast Agents): where it ran, with which
 * model and effort, and beside it what it made. Only Activity uses the live fallback rules below.
 * A historical row uses the first turn's snapshot, never the chat's latest model or today's agent.
 */
import type { Agent, ArtifactType, ConversationSummary, GalleryItem, RunPlace } from '../core/generated/ipc';
import { splitCompactRoutineOutputs } from './recorded-results-model';
export type { RunPlace } from '../core/generated/ipc';

/** Where a run runs: a code task's worktree first, then the agent's machine, else this computer. */
export function runPlace(inCodeTask: boolean, agent: Pick<Agent, 'machine'> | undefined): RunPlace {
  return inCodeTask ? 'worktree' : agent?.machine ? 'machine' : 'computer';
}

/** The run's model: the chat's own, else its task's, else the agent's; `null` when none is known. */
export function runModel(chat: { model: string | null } | undefined, task: { model?: string | null } | undefined, agent: { model: string | null } | undefined): string | null {
  return chat?.model ?? task?.model ?? agent?.model ?? null;
}

/** One thing a run made, as its bar lists it. */
export interface RunOutput {
  id: string;
  title: string;
  type: ArtifactType;
  /** The run's report (a document), listed first. */
  report: boolean;
}

/**
 * What one chat of an agent made for it: artifacts attributed to that agent, or left without run
 * attribution, newest first. Artifacts explicitly attributed to another agent stay out. The report
 * (its newest document) is moved to the front.
 *
 * `routine` is set for a routine's chat, with the artifacts its recorded runs already list
 * (R6.20b): what is left has no report to guess, and private results are not named.
 */
export function runOutputs(chatId: string, agentId: string, items: readonly GalleryItem[], routine?: { listed: ReadonlySet<string> }): RunOutput[] {
  const made = items
    .filter((i) => i.chatId === chatId && (!i.agentRun || i.agentRun.agentId === agentId))
    .filter((i) => !routine || (!routine.listed.has(i.id) && i.classification !== 'confidential' && i.classification !== 'restricted'))
    .sort((a, b) => (Date.parse(b.modified) || 0) - (Date.parse(a.modified) || 0));
  const report = routine ? undefined : made.find((i) => i.artifactType === 'document');
  const ordered = report ? [report, ...made.filter((i) => i !== report)] : made;
  return ordered.map((i) => ({ id: i.id, title: i.title, type: i.artifactType, report: i === report }));
}

/** The bar of one of the agent's chats. */
export function runBar(chat: Pick<ConversationSummary, 'id' | 'runStart'>, agentId: string, items: readonly GalleryItem[], routine?: { listed: ReadonlySet<string> }) {
  return { start: chat.runStart, ...splitCompactRoutineOutputs(runOutputs(chat.id, agentId, items, routine)) };
}
