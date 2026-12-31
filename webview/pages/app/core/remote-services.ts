/** Reduce saved service metadata to display names and payloads, never full addresses. */
import type { ProviderView } from './generated/ipc';

/** Whether a host is this computer itself, as `support::http::on_this_computer` in Rust has it. The whole name is compared: `127.0.0.1.example.org` is elsewhere. */
export function isThisComputer(host?: string | null): boolean {
  return /^(localhost|127\.\d{1,3}\.\d{1,3}\.\d{1,3}|\[?::1\]?)$/i.test(host ?? '');
}

/** Whether an address is on this computer. */
export function onThisComputer(url: string): boolean {
  try {
    return isThisComputer(new URL(url.trim()).hostname);
  } catch {
    return false;
  }
}

export function remoteHost(value?: string | null): string | null {
  if (!value) return null;
  try {
    const url = new URL(value);
    if (!['http:', 'https:', 'ws:', 'wss:'].includes(url.protocol)) return null;
    return isThisComputer(url.hostname) ? null : url.hostname.replace(/\.$/, '') || null;
  } catch {
    return null;
  }
}

export function remoteProvider(p: ProviderView): string | null {
  if (!p.ready && !p.settings.enabled && !p.settings.hasKey) return null;
  if (p.settings.baseUrl) {
    if (onThisComputer(p.settings.baseUrl)) return null;
    // An address that cannot be read is not shown as one here.
    const host = remoteHost(p.settings.baseUrl);
    if (!host) return p.label;
    // A compatible server is somebody else's: naming OpenAI would say the data goes there.
    return p.vendor === 'openai' && !/(^|\.)openai\.com$/.test(host) ? host : `${p.label} · ${host}`;
  }
  return p.local ? null : p.label;
}

/** An OpenAI setting that points at somebody else's server. */
function elsewhere(p: ProviderView | undefined): string | null {
  const host = p?.vendor === 'openai' ? remoteHost(p.settings.baseUrl) : null;
  return host && !/(^|\.)openai\.com$/.test(host) ? host : null;
}

/**
 * Who received a request the activity log holds: the address it went to, else the vendor. `null`
 * when the entry is older than the record of addresses and may not have gone to the vendor itself.
 */
export function loggedRecipient(to: { vendor: string; host?: string | null; hostRecorded: boolean }, providers: ProviderView[]): string | null {
  const p = providers.find((each) => each.vendor === to.vendor);
  const label = p?.label ?? to.vendor;
  if (to.host) return to.vendor === 'openai' && !/(^|\.)openai\.com$/.test(to.host) ? to.host : `${label} · ${to.host}`;
  return !to.hostRecorded && elsewhere(p) ? null : label;
}
