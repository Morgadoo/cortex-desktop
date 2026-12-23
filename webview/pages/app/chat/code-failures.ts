/** What each Code action says when it did not happen (`ui/failure.ts`). */
import type { Failure } from '../ui/failure';

export const CODE_FAILURES = {
  createTask: { what: 'The task was not created', next: 'Your project is as it was. Check that its folder still opens and has at least one saved version, then try again.' },
  archiveTask: { what: 'The task was not archived', next: 'It is still in your list, with its files. Close any program that is using its folder, then try again.' },
  restoreTask: { what: 'The task was not restored', next: 'It is still archived and nothing was lost. Try again.' },
  cleanUpTask: { what: 'The task was not cleaned up', next: 'Its branch and files may still be there. Refresh the list, then try again.' },
  removeTask: { what: 'The task was not removed from the list', next: 'It is still there. Try again.' },
  makePoint: { what: 'No restore point was made', next: 'Your files did not change. Try again.' },
  goBack: { what: 'Your files may not have gone back', next: 'Look at the changes before you try again.' },
  revert: { what: 'The change was not undone', next: 'Look at the file, then try again.' },
  readChanges: { what: 'The changes could not be read', next: 'Your files are as they were. Try again.' },
  commit: { what: 'Your changes were not saved', next: 'They are still in your files. Check them, then try again.' },
  openPullRequest: { what: 'The pull request was not opened', next: 'Your work is safe on this computer. Check your connection and that you are signed in where the project is kept, then try again.' },
  push: { what: 'Your new changes were not sent', next: 'Your work is safe on this computer. Check your connection and that you are signed in where the project is kept, then try again.' },
  fixCi: { what: 'The failed checks could not be read', next: 'Check your connection, then try again.' },
  refreshChecks: { what: 'The checks were not updated', next: 'Check your connection, then try again.' },
  requestChanges: { what: 'Your request was not sent', next: 'Try again.' },
  merge: { what: 'The task was not merged', next: 'Refresh the review and look for changes that clash, then try again.' },
} satisfies Record<string, Failure>;
