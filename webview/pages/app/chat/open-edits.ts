/** The open editors of messages and answers. A new drawing of the chat takes the living row of each, so the text, the cursor and the keyboard stay until the person sends, saves or cancels. */
import { api, type Conversation, type Turn } from '../core/api';
import { reported } from '../core/call';
import { toast } from '../ui/overlay';
import { composer } from './composer/current';
import { viewCache } from './views';

type Edit = { chat: string; turn: Turn; el: Element; area: HTMLTextAreaElement; was: string };
export const edits = new Set<Edit>();
const said = (t: Turn) => JSON.stringify([t.role, t.parts.filter((p) => p.kind === 'text')]);
/** By its time, as an index moves when an earlier message is deleted; by its place where another version took the time away. */
const isOf = (e: Edit, chat: string, t: Turn) => e.chat === chat && said(t) === said(e.turn) && (t.time && e.turn.time ? t.time === e.turn.time : t.index === e.turn.index);

/** The row of the editor open on `turn`, if there is one. */
export function editedRow(chat: string, turn: Turn) {
  const el = [...edits].find((e) => isOf(e, chat, turn))?.el as HTMLElement | undefined;
  el?.setAttribute('data-index', String(turn.index));
  return el;
}

/** With the saved chat: an editor whose message moved follows it, and one whose message is gone closes. What was typed goes to the message box. */
export function followEdits(c: Pick<Conversation, 'id' | 'turns' | 'older'>) {
  for (const edit of edits) {
    const turn = c.turns.find((t) => isOf(edit, c.id, t));
    // The program compares the time too, as it is saved now.
    if (turn) Object.assign(edit.turn, { index: turn.index, time: turn.time });
    if (turn || edit.chat !== c.id || (c.older && edit.turn.index < c.turns[0]!.index)) continue;
    edits.delete(edit);
    if (edit.area.value === edit.was) continue;
    composer.putBack(c.id, edit.area.value);
    toast('The message you were editing was changed or is no longer in this chat. What you wrote is in the message box.');
  }
}

export const closeEdit = async (edit: Edit) => edits.delete(edit) && viewCache.chat?.refresh(false);

/** Whether the message of `edit` is still there to write to, by the whole chat as it is saved now. */
export async function editable(edit: Edit) {
  if (edit.area.readOnly) return false; // Asked already.
  edit.area.readOnly = true;
  const saved = await reported(api.conversation(edit.chat)).catch(() => null);
  if (saved) followEdits(saved);
  await viewCache.chat?.refresh(false);
  edit.area.readOnly = false;
  return saved !== null && edits.has(edit);
}
