/**
 * What a Code chat's header shows (report 03 §5 n.º 17): the folder and the title, a task's model
 * and cost, "Changes (n)" and "Terminal" in the bar, and everything else in its ⋯ menu, so the title and folder are never
 * squeezed. The ⋯ menu keeps a group for a task's run commands (R3.5). The renderer
 * (`chat-view.ts`) draws the ids given here, so "what does the bar hold" is answered, and tested,
 * in one place.
 *
 * No DOM here: the tests import it.
 */
import { visible } from './simple-mode';

/** The controls the bar holds, in order. */
export type CodeBarId = 'meter' | 'changes' | 'terminal' | 'more';

/** The ⋯ menu's entries, in order. `run` is the task's run commands (Prepare, Run, Tests). */
export type CodeMenuId = 'files' | 'points' | 'run' | 'debug' | 'usage' | 'outline' | 'bookmarks' | 'outputs' | 'pin' | 'share';

/**
 * The bar and the ⋯ menu of a Code chat. Changes and Terminal need git (`hasGit`); the menu
 * holds Files, the folder's restore points (a task has its own in Changes), the run group, then the header's other entries the mode shows.
 */
export function codeHeader(advanced: boolean, hasGit: boolean, task = false): { bar: CodeBarId[]; menu: CodeMenuId[] } {
  const bar: CodeBarId[] = hasGit ? ['changes', 'terminal', 'more'] : ['more'];
  // A code task names its model, tokens and cost first (change `dogfood-fixes-1`).
  if (task) bar.unshift('meter');
  const rest = visible('header', advanced).filter((id): id is Exclude<typeof id, 'title' | 'code'> => id !== 'title' && id !== 'code');
  return { bar, menu: ['files', ...(task ? [] : (['points'] as const)), 'run', ...rest] };
}

/** The folder's last name; both separators, for Windows paths. */
export function folderName(workdir: string): string {
  return workdir.split(/[\\/]/).filter(Boolean).pop() ?? workdir;
}

/**
 * The crumbs' text and their tooltips: each crumb is cut with an ellipsis when it does not fit,
 * so the tooltip carries the whole folder path and the whole title.
 */
export function crumbLabels(title: string, workdir: string): { folder: string; folderTip: string; title: string; titleTip: string } {
  return { folder: folderName(workdir), folderTip: workdir, title, titleTip: title };
}
