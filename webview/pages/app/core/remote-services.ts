/** Reduce saved service metadata to display names and payloads, never full addresses. */
import type { ProviderView } from './generated/ipc';

export function remoteHost(value?: string | null): string | null {
  if (!value) return null;
  try {
    const url = new URL(value);
    if (!['http:', 'https:', 'ws:', 'wss:'].includes(url.protocol)) return null;
    const host = url.hostname.replace(/\.$/, '');
    return /^(localhost|127\.\d+\.\d+\.\d+|\[::1\])$/.test(host) ? null : host || null;
  } catch {
    return null;
  }
}

export function remoteProvider(p: ProviderView): string | null {
  if (!p.ready && !p.settings.enabled && !p.settings.hasKey) return null;
  if (p.settings.baseUrl) {
    const host = remoteHost(p.settings.baseUrl);
    if (!host) return null;
    // A compatible server is somebody else's: naming OpenAI would say the data goes there.
    return p.vendor === 'openai' && !/(^|\.)openai\.com$/.test(host) ? host : `${p.label} · ${host}`;
  }
  return p.local ? null : p.label;
}
