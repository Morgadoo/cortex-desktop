/**
 * What the agent machine's network section says and offers (R6.12, decision C8), without the
 * page: the three modes and which are offered, the line under each, the presets (offered, never
 * applied by themselves) and the reason a domain was refused. Kept apart so it is tested
 * without a window.
 */
import type { EntryError, MachineNetwork } from '../core/generated/ipc';

/** A set of domains a common task needs, added only when the person picks it. */
export interface Preset {
  id: string;
  label: string;
  entries: string[];
}

/**
 * The presets. No site where anyone can publish (report 07 §8: broad domains carry data out),
 * so no code host or paste site.
 */
export const PRESETS: Preset[] = [
  { id: 'search', label: 'Web search', entries: ['duckduckgo.com', '*.duckduckgo.com'] },
  { id: 'wikipedia', label: 'Wikipedia', entries: ['wikipedia.org', '*.wikipedia.org', '*.wikimedia.org'] },
  { id: 'maps', label: 'Maps', entries: ['openstreetmap.org', '*.openstreetmap.org'] },
];

/** The presets that would still add something to `domains`. */
export function presetsOffered(domains: string[]): Preset[] {
  return PRESETS.filter((p) => !p.entries.every((e) => domains.includes(e)));
}

export const MODE_LABEL: Record<MachineNetwork, string> = {
  none: 'No network',
  approved: 'Approved domains only',
  open: 'Open internet',
};

/** The modes the section offers: open internet only with advanced options, or once chosen. */
export function modesOffered(current: MachineNetwork, advanced: boolean): MachineNetwork[] {
  return advanced || current === 'open' ? ['none', 'approved', 'open'] : ['none', 'approved'];
}

/** The line under the modes: what the chosen one means for the person. */
export function modeNote(mode: MachineNetwork, domains: number): string {
  switch (mode) {
    case 'none':
      return 'It cannot reach any site, starting now. Turning the network back on applies the next time the machine starts.';
    case 'approved':
      return domains === 0 ? 'Nothing is approved yet. When it tries a site, you are asked first.' : 'It reaches only these domains. Any other site asks you first. An approved site receives whatever the agent types there.';
    case 'open':
      return 'Not recommended. It can reach any public site and send there whatever it types, without asking you. Your local network and this computer stay out of reach.';
  }
}

/** Why a domain could not be added, in one sentence. */
export function entryErrorText(reason: EntryError): string {
  switch (reason) {
    case 'empty':
      return 'Type a domain, such as example.com.';
    case 'address':
      return 'Approve a domain, not an IP address.';
    case 'tooBroad':
      return 'That would let in far more than one site. Use a domain such as example.com, or *.example.com for its subdomains.';
    case 'invalid':
      return 'That is not a domain. Use example.com, or *.example.com for its subdomains.';
    case 'full':
      return 'The list is full. Remove a domain first.';
  }
}
