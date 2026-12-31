/** Connects Markdown code blocks to the backend: which languages run, running them, saving them. */
import { previewHtml } from '../canvas/html-preview';
import { invoke } from '../core/call';
import { saveFile } from '../core/files';
import { observeHighlights } from '../ui/highlight';
import { codeBlocks } from '../ui/markdown';
import { confirmDialog } from '../ui/overlay';

codeBlocks.preview = previewHtml;
observeHighlights((blocks) => invoke('highlight_code_batch', { blocks }));
codeBlocks.save = (name, blob) => void saveFile(name, blob);
codeBlocks.run = async (language, code) => {
  const run = (onComputer: boolean) => invoke<string | null>('chat_run_snippet', { language, code, onComputer });
  const report = await run(false);
  // Null: nothing isolates it here, and it did not run.
  if (report !== null) return report;
  const yes = await confirmDialog('Run this code on this computer?', 'Cortex cannot isolate this code here. The code can read and change your files and use the internet, like any program you start yourself.', 'Run', false);
  return yes ? run(true) : null;
};
// Learned once, at start.
void invoke<string[]>('chat_snippet_languages')
  .then((l) => (codeBlocks.languages = l))
  .catch(() => undefined);
