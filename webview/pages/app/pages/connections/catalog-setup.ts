/**
 * Adding a self-hosted catalog entry (Home Assistant, Gitea, Forgejo): the dialog that asks for the
 * server's address and a token, saves the server, and connects so the token reaches the keychain.
 * The connector forgets a token that did not connect, so a server that fails is removed again: the
 * dialog stays open to fix the address or token, and Add stays available.
 */
import { api, newId } from '../../core/api';
import { call } from '../../core/call';
import { h } from '../../ui/h';
import { modal } from '../../ui/overlay';
import { dialogActions, field, modalHeader } from '../../ui/ui';
import type { ConnectorCatalogEntry } from '../../../../shared/connector-catalog';
import { connectorId, credentialsFor, serverFor, serverId, TOKEN_HINTS, webAddress } from './catalog-servers';

/** Opens the dialog; resolves when it closes, with whether the server was saved. */
export function openCatalogSetup(entry: ConnectorCatalogEntry): Promise<boolean> {
  let saved = false;
  let attempt: string | null = null;
  return modal((close) => {
    const address = h('input', { class: 'input', type: 'url', spellcheck: 'false', autocomplete: 'off', value: entry.setup?.address ?? '' });
    const token = h('input', { class: 'input', type: 'password', autocomplete: 'off', spellcheck: 'false' });
    const status = h('p', { class: 'muted', role: 'status' });
    const cancel = h('button', { class: 'btn btn-secondary' }, 'Cancel');
    const add = h('button', { class: 'btn btn-primary' }, 'Add and connect');
    cancel.addEventListener('click', () => {
      // Stops a connection in progress; the dialog stays open to fix the address or token.
      if (attempt) void api.cancelConnection(connectorId(entry), attempt).catch(() => undefined);
      else close();
    });
    add.addEventListener('click', async () => {
      const url = webAddress(address.value);
      if (!url) {
        status.textContent = 'Enter the server’s address, starting with http:// or https://.';
        return;
      }
      if (!token.value.trim()) {
        status.textContent = 'Enter the access token.';
        return;
      }
      attempt = newId();
      add.disabled = true;
      cancel.textContent = 'Stop';
      status.textContent = 'Connecting…';
      let added = false;
      try {
        await call('save_mcp_server', { server: serverFor(entry, url) });
        added = true;
        await api.connectConnector(connectorId(entry), attempt, credentialsFor(entry, token.value.trim()));
        saved = true;
        close();
      } catch (e) {
        if (added) await api.removeMcpServer(serverId(entry)).catch(() => undefined);
        status.textContent = `Could not connect to ${entry.name}: ${String(e)}`;
      } finally {
        attempt = null;
        add.disabled = false;
        cancel.textContent = 'Cancel';
      }
    });
    return h(
      'div',
      { class: 'dialog-small wide catalog-setup' },
      modalHeader(entry.name, close, { flush: true }),
      h('p', { class: 'muted' }, entry.description),
      field('Server address', address),
      field('Access token', token, TOKEN_HINTS[entry.id]),
      status,
      dialogActions(cancel, add)
    );
  }, true).then(() => saved);
}
