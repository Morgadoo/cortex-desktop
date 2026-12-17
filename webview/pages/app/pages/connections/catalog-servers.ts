/**
 * The server settings and credentials a self-hosted catalog entry (Home Assistant, Gitea, Forgejo)
 * is saved with, from the address and token the user typed. The token only ever goes to the
 * credentials, which the connector moves to the system keychain; the saved settings name the
 * variable that receives it, never its value.
 */
import type { ConnectorCatalogEntry } from '../../../../shared/connector-catalog';

/** Where to create each entry's token, shown under the token field. */
export const TOKEN_HINTS: Record<string, string> = {
  'mcp-home-assistant': 'In Home Assistant, open your profile, then Security, and create a long-lived access token. The address is under Settings → System → AI. The token is kept in the system keychain.',
  'mcp-gitea': 'In Gitea, open Settings → Applications and generate an access token with the permissions the assistant should have. It is kept in the system keychain.',
  'mcp-forgejo': 'In Forgejo, open Settings → Applications and generate an access token with the permissions the assistant should have. It is kept in the system keychain.',
};

/** The id a catalog entry's MCP server is saved under. */
export const serverId = (entry: ConnectorCatalogEntry): string => entry.server_id ?? entry.id.replace(/^mcp-/, '');

/** The id of the connector the saved server becomes. */
export const connectorId = (entry: ConnectorCatalogEntry): string => `mcp-${serverId(entry)}`;

/** The address as typed, if it is a web address (`http:` or `https:`); null otherwise. */
export function webAddress(value: string): string | null {
  try {
    const url = new URL(value.trim());
    return url.protocol === 'http:' || url.protocol === 'https:' ? value.trim() : null;
  } catch {
    return null;
  }
}

/** The MCP server to save for `entry` at `address`. */
export function serverFor(entry: ConnectorCatalogEntry, address: string): Record<string, unknown> {
  const base = { id: serverId(entry), display_name: entry.name, description: entry.description };
  const setup = entry.setup;
  if (entry.command) {
    return {
      ...base,
      transport: 'stdio',
      command: entry.command,
      args: entry.args ?? [],
      env: setup?.addressEnv ? { [setup.addressEnv]: address } : {},
      secret_env: setup?.tokenEnv ? [setup.tokenEnv] : [],
    };
  }
  return {
    ...base,
    transport: 'http',
    url: address,
    auth: entry.auth === 'token' ? { type: 'token', scheme: 'Bearer' } : entry.auth === 'none' ? { type: 'none' } : { type: 'oauth', scopes: [] },
    request_headers: {},
  };
}

/** What the connector stores in the keychain when it connects: the token, under the right name. */
export function credentialsFor(entry: ConnectorCatalogEntry, token: string): Record<string, unknown> {
  const tokenEnv = entry.setup?.tokenEnv;
  return entry.command && tokenEnv ? { env: { [tokenEnv]: token } } : { token };
}
