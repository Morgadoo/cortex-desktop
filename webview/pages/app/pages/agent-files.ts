/** File handoff from agent cards, the sidebar and project reference files. */
import { composer } from '../chat/composer/current';
import type { Attachment } from '../chat/composer/composer';
import { stageFiles } from '../chat/drafts';
import { setCompareModels } from '../chat/send';
import { viewCache } from '../chat/views';
import { navigate, state } from '../core/state';
import { h } from '../ui/h';
import { popover, toast } from '../ui/overlay';
import { agentName, avatar } from './agent-list';

function openDraft(agentId: string, files: Attachment[]) {
  if (!files.length) return;
  if (!state.agents.some((a) => a.id === agentId)) return void toast('Agent not found', 'error');
  stageFiles(agentId, files, composer);
  setCompareModels([]);
  if (state.view.kind === 'home' && state.view.agentId === agentId) {
    if (!composer.el.isConnected) return viewCache.home?.build();
    composer.renderChips();
    composer.renderBar();
    composer.focus();
  } else navigate({ kind: 'home', agentId });
}

function localFiles(agentId: string, files: FileList | null) {
  openDraft(
    agentId,
    Array.from(files ?? [], (pending) => ({ name: pending.name, text: '', pending }))
  );
}

export function agentDrop(agentId: string) {
  return {
    dragover(e: DragEvent) {
      if (!e.dataTransfer?.types.includes('Files')) return;
      e.preventDefault();
      e.dataTransfer.dropEffect = 'copy';
      (e.currentTarget as HTMLElement).classList.add('agent-drop');
    },
    dragleave(e: DragEvent) {
      const el = e.currentTarget as HTMLElement;
      if (!el.contains(e.relatedTarget as Node | null)) el.classList.remove('agent-drop');
    },
    drop(e: DragEvent) {
      e.preventDefault();
      e.stopPropagation();
      (e.currentTarget as HTMLElement).classList.remove('agent-drop');
      const data = e.dataTransfer;
      if (!data || Array.from(data.items).some((item) => item.webkitGetAsEntry?.()?.isDirectory)) return;
      localFiles(agentId, data.files);
    },
  };
}

/** Keyboard equivalent for a file on disk. WebKitGTK needs the input in the document. */
export function pickAgentFiles(agentId: string) {
  const input = h('input', { type: 'file', multiple: true, class: 'hidden' });
  input.oncancel = () => input.remove();
  input.onchange = () => {
    localFiles(agentId, input.files);
    input.remove();
  };
  document.body.append(input);
  input.click();
}

export function useWith(libraryId: string, doc: { id: string; name: string }) {
  const button = h('button', { type: 'button', class: 'link-btn', 'aria-haspopup': 'menu' }, 'Use with…');
  button.addEventListener('click', () => {
    if (!state.agents.length) return void toast('No agents yet');
    const menu = h(
      'div',
      { class: 'menu' },
      state.agents.map((agent) =>
        h(
          'button',
          {
            type: 'button',
            class: 'menu-item',
            on: {
              click: () => {
                close();
                openDraft(agent.id, [{ name: doc.name, text: '', document: { libraryId, documentId: doc.id } }]);
              },
            },
          },
          avatar(agent),
          ...agentName(agent)
        )
      )
    );
    const close = popover(button, menu, 'below', { focus: true });
  });
  return button;
}
