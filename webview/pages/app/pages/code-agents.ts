/** The ACP registry is fetched only by the explicit catalogue action. */
import { call, reported } from '../core/call';
import type { Offer } from '../core/generated/ipc';
import { reloadModels } from '../core/models';
import { clear, h } from '../ui/h';
import { confirmDialog } from '../ui/overlay';
import { button } from '../ui/ui';

export type Acp = { id: string; name: string; command: string; args: string[]; detected?: boolean };

export function agentCatalog(updated: (agents: Acp[]) => void): HTMLElement {
  const panel = h('div', { class: 'hook-list' });
  const open = button({ label: 'Open the ACP catalog', onClick: () => void browse() });
  const close = () => {
    clear(panel);
    open.hidden = false;
  };
  async function install(offer: Offer) {
    const confirmed = await confirmDialog(
      'Install this external agent?',
      [offer.name, offer.source, 'Only install agents you trust. They run outside the sandbox and can read and change your files. npx and uvx may download packages when you run a task.'],
      'Install agent'
    );
    if (!confirmed) return;
    panel.inert = true;
    try {
      updated(await call<Acp[]>('install_acp_agent', { selection: offer.selection, confirmed }));
      close();
      await reported(reloadModels());
    } catch {
      // The command already reported the failure. Keep the selection available.
    } finally {
      panel.inert = false;
    }
  }
  async function browse() {
    open.hidden = true;
    clear(panel, h('p', { class: 'muted' }, 'Loading…'));
    try {
      const offers = await call<Offer[]>('list_acp_registry');
      clear(
        panel,
        button({ label: 'Close', onClick: close }),
        offers.length
          ? offers.map((offer) =>
              h('div', { class: 'hook-row' }, h('div', { class: 'hook-text' }, h('strong', {}, offer.name), h('code', {}, offer.source)), button({ label: 'Install agent', size: 'sm', onClick: () => void install(offer) }))
            )
          : h('p', { class: 'muted' }, 'No compatible agents found.')
      );
    } catch {
      close();
    }
  }
  return h('div', {}, open, panel);
}
