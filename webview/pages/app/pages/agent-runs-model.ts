/**
 * The bar of each run on an agent's page (R6.20, after Raycast Agents): where it ran, with which
 * model and effort, and beside it what it made. The place and model rules are the Activity's
 * (R6.18), which uses them from here. A run's outputs are the artifacts its chat made for that
 * agent (R6.8: `run_results.rs` records the run's chat in each artifact's origin), the report
 * first. The effort is not kept per run, so the bar shows the agent's own (`think`), as the
 * backend runs it (`routing.rs`). No DOM here, so the rules are unit-tested; `agent-runs.ts` draws them.
 */
import type { Agent, ArtifactType, ConversationSummary, GalleryItem, Speed } from '../core/generated/ipc';

/** Where a run runs: this computer, the agent's machine, or a code task's worktree. */
export type RunPlace = 'computer' | 'machine' | 'worktree';

/** Where a run runs: a code task's worktree first, then the agent's machine, else this computer. */
export function runPlace(inCodeTask: boolean, agent: Pick<Agent, 'machine'> | undefined): RunPlace {
  return inCodeTask ? 'worktree' : agent?.machine ? 'machine' : 'computer';
}

/** The run's model: the chat's own, else its task's, else the agent's; `null` when none is known. */
export function runModel(chat: { model: string | null } | undefined, task: { model?: string | null } | undefined, agent: { model: string | null } | undefined): string | null {
  return chat?.model ?? task?.model ?? agent?.model ?? null;
}

/** The effort an agent runs with: thinking when it is set to think, else a direct answer. */
export function agentEffort(agent: Pick<Agent, 'think'>): Speed {
  return agent.think ? 'think' : 'fast';
}

/** One thing a run made, as its bar lists it. */
export interface RunOutput {
  id: string;
  title: string;
  type: ArtifactType;
  /** The run's report (a document), listed first. */
  report: boolean;
}

export interface RunBar {
  place: RunPlace;
  model: string | null;
  effort: Speed;
  outputs: RunOutput[];
}

/** At most this many outputs beside a run; the rest are in Artifacts. */
export const MAX_OUTPUTS = 4;

/**
 * What one chat of an agent made for it: artifacts attributed to that agent, or left without run
 * attribution, newest first. Artifacts explicitly attributed to another agent stay out. The report
 * (its newest document, the Activity's rule) is moved to the front.
 */
export function runOutputs(chatId: string, agentId: string, items: readonly GalleryItem[]): RunOutput[] {
  const made = items.filter((i) => i.chatId === chatId && (!i.agentRun || i.agentRun.agentId === agentId)).sort((a, b) => (Date.parse(b.modified) || 0) - (Date.parse(a.modified) || 0));
  const report = made.find((i) => i.artifactType === 'document');
  const ordered = report ? [report, ...made.filter((i) => i !== report)] : made;
  return ordered.map((i) => ({ id: i.id, title: i.title, type: i.artifactType, report: i === report }));
}

/** The bar of one of the agent's chats. */
export function runBar(chat: Pick<ConversationSummary, 'id' | 'model' | 'codeTaskId'>, agent: Pick<Agent, 'id' | 'model' | 'think' | 'machine'>, task: { model?: string | null } | undefined, items: readonly GalleryItem[]): RunBar {
  return {
    place: runPlace(chat.codeTaskId != null, agent),
    model: runModel(chat, task, agent),
    effort: agentEffort(agent),
    outputs: runOutputs(chat.id, agent.id, items),
  };
}
