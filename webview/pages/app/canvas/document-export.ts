/**
 * Word and PDF in a document's Export menu (R2.15): entries added to the panel header's list,
 * written by the app itself (`chat_export_document`) and recorded in the artifact's envelope.
 */
import type { DocumentExport, DocumentFormat } from '../core/generated/ipc';
import { call, shown } from '../core/call';
import { toast } from '../ui/overlay';
import { addExport } from './artifact-model';
import { h } from '../ui/h';
import { markdown } from '../ui/markdown';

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

function exportAs(id: string, format: DocumentFormat) {
  void call<DocumentExport | null>('chat_export_document', { id, format })
    .then((done) => {
      if (!done) return;
      if (done.replaced > 0) toast('Some characters could not be written in the PDF. Export to Word to keep them.');
      else toast(format === 'docx' ? 'Saved as Word.' : 'Saved as PDF.');
    })
    .catch(shown);
}

addExport('document', { id: 'docx', label: 'Word (.docx)', run: ({ artifact }) => exportAs(artifact.id, 'docx') });
addExport('document', { id: 'pdf', label: 'PDF', run: ({ artifact }) => exportAs(artifact.id, 'pdf') });
addExport('document', { id: 'print', label: 'Print', run: ({ content }) => printDocument(content) });
