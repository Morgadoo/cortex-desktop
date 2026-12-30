/** Why the app does not go back in a folder, word for word as it says it, so that the page translates it. */
export const CHANGED_SINCE = 'The folder changed since you saw the list. Nothing was put back; look at it again.';

export const REFUSALS: readonly string[] = [
  CHANGED_SINCE,
  'A chat is working in this folder. Wait for it to finish, or stop it, and try again.',
  'A copy that is needed is missing or damaged, so nothing was put back.',
  'There is not enough free space.',
  'This chat has no folder that Cortex may change.',
];
