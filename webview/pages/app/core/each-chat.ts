/**
 * The same step for many chats, one after the other (deleting or restoring all of them). One that
 * fails does not stop the others: the caller says how many were left. No window code here, so it
 * is tested.
 */
export async function eachChat(ids: readonly string[], step: (id: string) => Promise<unknown>): Promise<{ done: string[]; failed: string[] }> {
  const done: string[] = [];
  const failed: string[] = [];
  for (const id of ids) {
    try {
      await step(id);
      done.push(id);
    } catch {
      failed.push(id);
    }
  }
  return { done, failed };
}
