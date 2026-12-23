/**
 * Word and PDF in a document's Export menu (R2.15): entries added to the panel header's list,
 * written by the app itself (`chat_export_document`) and recorded in the artifact's envelope.
 */
import type { DocumentExport, DocumentFormat } from '../core/generated/ipc';
import { call, shown } from '../core/call';
import { popover, toast } from '../ui/overlay';
import { icon } from '../ui/icons';
import { addExport } from './artifact-model';
import { h } from '../ui/h';
import { markdown, writingBlocks } from '../ui/markdown';

/** The document alone, through the system's print dialog. */
function printDocument(content: string) {
  const page = h('div', { class: 'print-document markdown no-translate' }, markdown(content, { breaks: true }));
  document.body.append(page);
  document.body.classList.add('printing-document');
  const done = () => {
    page.remove();
    document.body.classList.remove('printing-document');
  };
  window.addEventListener('afterprint', done, { once: true });
  // The menu that started this closes first.
  setTimeout(() => window.print(), 120);
}

function saying(format: DocumentFormat | null) {
  return (done: DocumentExport | null) => {
    if (!done) return;
    if (done.replaced > 0) toast('Some characters could not be written in the PDF. Export to Word to keep them.');
    else toast(format === 'docx' ? 'Saved as Word.' : format === 'pdf' ? 'Saved as PDF.' : 'Saved.');
  };
}

function exportAs(id: string, format: DocumentFormat) {
  void call<DocumentExport | null>('chat_export_document', { id, format }).then(saying(format)).catch(shown);
}

function exportText(text: string, format: DocumentFormat | null) {
  void call<DocumentExport | null>('chat_export_text', { text, format }).then(saying(format)).catch(shown);
}

/** The same Export as a document's card, for a text the reply set apart, which is in no document. */
writingBlocks.exportButton = (text) => {
  // No tooltip: the word is on the button, and the tooltip would cover the menu it opens.
  const button = h('button', { class: 'code-copy writing-copy' }, icon('download', 14), 'Export');
  button.addEventListener('click', () => {
    const entry = (label: string, run: () => void) =>
      h(
        'button',
        {
          class: 'menu-item',
          on: {
            click: () => {
              close();
              run();
            },
          },
        },
        h('span', {}, label)
      );
    const close = popover(
      button,
      h(
        'div',
        { class: 'menu' },
        entry('Word (.docx)', () => exportText(text, 'docx')),
        entry('PDF', () => exportText(text, 'pdf')),
        entry('Markdown (.md)', () => exportText(text, null)),
        entry('Print', () => printDocument(text))
      ),
      'below',
      { focus: true }
    );
  });
  return button;
};

addExport('document', { id: 'docx', label: 'Word (.docx)', run: ({ artifact }) => exportAs(artifact.id, 'docx') });
addExport('document', { id: 'pdf', label: 'PDF', run: ({ artifact }) => exportAs(artifact.id, 'pdf') });
addExport('document', { id: 'print', label: 'Print', run: ({ content }) => printDocument(content) });
