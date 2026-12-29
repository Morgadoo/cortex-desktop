/**
 * What going back in a chat's own folder would do, as the dialog groups it (change
 * `code-folder-restore-point`): a renamed file is one row, what may be someone else's change is
 * not picked, and what cannot be put back is only named.
 *
 * No DOM here: the tests import it.
 */
import type { FolderChange, FolderDoubt, FolderLine, FolderPick } from '../core/generated/ipc';

export interface PlanRow {
  /** Where the file is now, or where it comes back. */
  path: string;
  /** The name it gets, when it was renamed. */
  to: string | null;
  change: FolderChange;
  doubt: FolderDoubt | null;
  /** What to send when it is picked: both names of a renamed file. */
  picks: FolderPick[];
}

export interface PlanRows {
  /** Explained by the chat's own requests: picked at first. */
  sure: PlanRow[];
  /** Changed since, by someone or something: left as it is unless picked. */
  doubtful: PlanRow[];
  /** Its earlier contents were not kept. */
  lost: string[];
}

export function planRows(lines: readonly FolderLine[]): PlanRows {
  const rows: PlanRows = { sure: [], doubtful: [], lost: [] };
  const pick = (line: FolderLine): FolderPick => ({ path: line.path, seen: line.seen });
  const away = new Map(lines.filter((line) => line.change === 'movedAway').map((line) => [line.path, line]));
  const paired = new Set<FolderLine>();
  for (const line of lines) {
    if (line.change !== 'renamed' || line.otherName === null) continue;
    const from = away.get(line.otherName);
    if (from?.otherName === line.path) paired.add(from);
  }
  for (const line of lines) {
    if (paired.has(line)) continue;
    if (line.change === 'lost') {
      rows.lost.push(line.path);
      continue;
    }
    const renamed = line.change === 'renamed' ? line.otherName : null;
    const from = renamed === null ? undefined : away.get(renamed);
    const other = from && paired.has(from) ? from : undefined;
    const row: PlanRow = {
      path: renamed ?? line.path,
      to: renamed === null ? (line.change === 'movedAway' ? line.otherName : null) : line.path,
      change: line.change,
      doubt: line.doubt ?? other?.doubt ?? null,
      picks: other ? [pick(line), pick(other)] : [pick(line)],
    };
    (row.doubt ? rows.doubtful : rows.sure).push(row);
  }
  return rows;
}

/** How many of the picked rows get what: earlier contents, back again, removed, or an earlier name. */
export function counted(rows: Iterable<PlanRow>): Record<'restored' | 'returned' | 'removed' | 'renamed', number> {
  const count = { restored: 0, returned: 0, removed: 0, renamed: 0 };
  for (const { change } of rows) {
    if (change === 'movedAway') count.renamed++;
    else if (change !== 'lost') count[change]++;
  }
  return count;
}
