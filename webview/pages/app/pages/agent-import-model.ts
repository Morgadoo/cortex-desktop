/** What an agent added from a file asked for, and what it may use once the person gives it. */

/** What `chat_import_agent` answers. The servers that came in the file are turned off, and the tools already here are not the agent's yet. */
export interface ImportedAgent {
  id: string;
  name: string;
  servers: ImportedServer[];
  /** Servers the file names that were here before it, as they are here. */
  here: ImportedServer[];
  /** Tool names or connector ids it asked for and did not get. */
  asks: string[];
  asksAll: boolean;
}

export interface ImportedServer {
  connectorId: string;
  name: string;
  runs: string;
}

/** The agent's tools once `given` are given besides the ones it `has`. Empty means every tool. */
export function toolsWith(has: readonly string[], given: ReadonlySet<string>, all: boolean): string[] {
  return all ? [] : [...new Set([...has, ...given])];
}
