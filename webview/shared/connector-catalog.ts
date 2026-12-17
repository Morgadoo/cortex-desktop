import CATALOG from './connector-catalog.json';
import EXPERIMENTAL_CONNECTOR_PRESETS from './experimental-connector-presets.json';

/**
 * Public description of the connectors this app knows how to set up: only servers that run on
 * this device or are open source and can be self-hosted, so no entry depends on a proprietary
 * service.
 *
 * Read by the Ligações page, and by the Rust side (`tools/connectors/mcp/catalog.rs`) for the
 * catalog's server addresses. Holds display data only: anything needed to authorize a connector
 * (scopes, client ids, secrets, headers) must never be added here, because the file ships in the
 * page bundle where any page script can read it.
 */

export type ConnectorCategoryId = 'device' | 'communication' | 'home' | 'observability' | 'developer' | 'research' | 'custom' | 'hub';

/**
 * A kind of connection reserved before it exists, so it arrives as one more entry. Only the Hub
 * for now (report 10 §6.2: Ligações reserves the Hub type in R2; it is built in R10). Built-in
 * connectors and MCP servers need no type: the `builtin` and `featured` lists say what they are.
 */
export type ReservedConnectionType = 'hub';

export interface ConnectorCategory {
  id: ConnectorCategoryId;
  label: string;
}

export interface ConnectorCatalogEntry {
  /** Manifest id the connector registers under once added. */
  id: string;
  /** MCP server id, for entries backed by an MCP server. */
  server_id?: string;
  category: ConnectorCategoryId;
  icon: string;
  iconSrc: string;
  name: string;
  description: string;
  /** Endpoint of an HTTP MCP server. */
  url?: string;
  /** How an HTTP server signs in; OAuth when absent. `token`: a Bearer token the user types. */
  auth?: 'oauth' | 'none' | 'token';
  /** Program and arguments of a local (stdio) MCP server. */
  command?: string;
  args?: string[];
  /**
   * A self-hosted server whose address differs per user and that signs in with a token: Add asks
   * for both. Such an entry has no `url`, so the Rust side does not vouch for the address typed.
   */
  setup?: CatalogSetup;
  /** Set on reserved entries only. */
  type?: ReservedConnectionType;
  /** `soon`: shown, marked "Coming soon", and cannot be added. */
  availability?: 'soon';
}

/**
 * What Add asks for on a self-hosted entry. Names of variables and a default address only: the
 * token goes to the keychain, never here.
 */
export interface CatalogSetup {
  /** Pre-filled, editable: the MCP endpoint of an HTTP server, or the instance a local server talks to. */
  address: string;
  /** Local server: the environment variable that receives the address. */
  addressEnv?: string;
  /** Local server: the environment variable that receives the token, kept in the keychain. */
  tokenEnv?: string;
}

export const CONNECTOR_CATEGORIES: ConnectorCategory[] = [
  { id: 'device', label: 'This device' },
  { id: 'communication', label: 'Communication' },
  { id: 'home', label: 'Home' },
  { id: 'observability', label: 'Observability' },
  { id: 'developer', label: 'Developer tools' },
  { id: 'research', label: 'Research' },
  { id: 'custom', label: 'Custom' },
  { id: 'hub', label: 'Hub' },
];

/**
 * The entries are data, in `connector-catalog.json`, because the Rust side reads them too
 * (`src-tauri/src/tools/connectors/mcp/catalog.rs` trusts the read-only hints of catalog servers).
 */
export const BUILTIN_CONNECTORS = CATALOG.builtin as ConnectorCatalogEntry[];

export const FEATURED_MCP_SERVERS = CATALOG.featured as ConnectorCatalogEntry[];

/** Connection types shown in the catalogue before they can be added (the Hub). */
export const RESERVED_CONNECTIONS = CATALOG.reserved as ConnectorCatalogEntry[];

const CATALOG_BY_ID = new Map([...BUILTIN_CONNECTORS, ...FEATURED_MCP_SERVERS].map((entry) => [entry.id, entry]));

/** Connectors the user added themselves fall in `custom`. */
export const categoryOf = (id: string): ConnectorCategoryId => CATALOG_BY_ID.get(id)?.category ?? 'custom';

/** Settings tab value that opens the connectors tab on one connector. */
export const SETTINGS_CONNECTOR_TAB_PREFIX = 'connectors/';

/** Experimental presets stay hidden unless the frontend flag is enabled. */
export const getFeaturedMcpServers = (experimentalConnectors: boolean): ConnectorCatalogEntry[] =>
  FEATURED_MCP_SERVERS.filter((entry) => experimentalConnectors || !(EXPERIMENTAL_CONNECTOR_PRESETS as string[]).includes(entry.server_id ?? ''));
