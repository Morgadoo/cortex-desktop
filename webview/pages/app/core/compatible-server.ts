/** The welcome never borrows a stored key or silently switches destinations. */
import type { ProviderView } from './generated/ipc';

const loopback = (hostname: string) => hostname === 'localhost' || hostname === '[::1]' || /^127\.\d+\.\d+\.\d+$/.test(hostname);

/** Whether the address is a program on this computer. */
export function onThisComputer(input: string): boolean {
  const url = serverAddress(input);
  return !!url && loopback(url.hostname);
}

/** A model's name as a person reads it: a service's "maker/name" as "name · Maker". */
export function offeredName(id: string): string {
  const cut = id.lastIndexOf('/');
  if (cut <= 0 || cut === id.length - 1) return id;
  const maker = id.slice(0, cut);
  // i18n-ok: both are the service's own names.
  return `${id.slice(cut + 1)} · ${maker[0]!.toUpperCase()}${maker.slice(1)}`;
}

export function serverAddress(input: string): URL | null {
  const raw = input.trim();
  if (!/^https?:\/\/[^/]/i.test(raw) || /[\s\\?#]/.test(raw) || raw.split('/')[2]?.includes('@')) return null;
  try {
    const url = new URL(raw);
    if (url.username || url.password || (url.protocol !== 'https:' && !loopback(url.hostname))) return null;
    return url;
  } catch {
    return null;
  }
}

const base = (raw: string) => serverAddress(raw)?.href.replace(/\/+$/, '');

export function replacesServer(provider: ProviderView, raw: string) {
  const { settings } = provider;
  const used = provider.ready || settings.enabled || settings.hasKey || settings.baseUrl || settings.customModels.length;
  return !!used && base(raw) !== base(settings.baseUrl || provider.defaultBaseUrl);
}

/** A confirmation belongs to the configuration the person saw, including its model list. */
export function sameServerSettings(seen: ProviderView, latest: ProviderView | undefined) {
  if (!latest || latest.vendor !== seen.vendor || latest.defaultBaseUrl !== seen.defaultBaseUrl || latest.ready !== seen.ready) return false;
  const a = seen.settings;
  const b = latest.settings;
  return a.baseUrl === b.baseUrl && a.enabled === b.enabled && a.hasKey === b.hasKey && a.customModels.length === b.customModels.length && a.customModels.every((id, i) => id === b.customModels[i]);
}

type ServerSettings = { vendor: string; enabled: boolean; baseUrl: string; apiKey: string; customModels: string[] };

interface SaveDeps<T> {
  current(): boolean;
  readProvider(): Promise<ProviderView | undefined>;
  saveProvider(settings: ServerSettings): Promise<ProviderView>;
  saved(provider: ProviderView): void;
  setDefaultModel(reference: string): Promise<void>;
  models(): Promise<{ models: T[]; defaultModel: string | null }>;
}

/** Local to one visit. A late reply cannot revive a previous check, even after A → B → A. */
export class ServerCheck {
  private revision = 0;
  private checked?: { baseUrl: string; apiKey: string; ids: string[] };
  private pending?: { baseUrl: string; model: string; selected: boolean };

  reset() {
    this.revision++;
    this.checked = undefined;
    this.pending = undefined;
  }

  async list(raw: string, key: string, fetch: (url: string, key: string) => Promise<string[]>) {
    this.reset();
    const visit = this.revision;
    const baseUrl = base(raw);
    const apiKey = key.trim();
    if (!baseUrl) throw new Error('invalid-address');
    if (!apiKey) throw new Error('empty');
    const ids = await fetch(baseUrl, apiKey);
    if (visit !== this.revision) return null;
    if (!ids.length) throw new Error('no-models');
    this.checked = { baseUrl, apiKey, ids: [...ids] };
    return ids;
  }

  selection(provider: ProviderView, raw: string, key: string, model: string, replace: boolean) {
    const match = this.checked;
    if (provider.vendor !== 'openai' || !match || match.baseUrl !== base(raw) || match.apiKey !== key.trim() || !model || !match.ids.includes(model)) return null;
    const changing = replacesServer(provider, raw);
    if (changing && !replace) return null;
    const kept = changing ? [] : provider.settings.customModels;
    return { vendor: 'openai', enabled: true, baseUrl: match.baseUrl, apiKey: match.apiKey, customModels: [...new Set([...kept, model])] };
  }

  get saved() {
    return !!this.pending;
  }

  /** After storage succeeds, retry only the unfinished model work. Never publish a stale reload. */
  async save<T extends { reference: string }>(provider: ProviderView, raw: string, key: string, model: string, replace: boolean, deps: SaveDeps<T>) {
    const visit = this.revision;
    const current = () => visit === this.revision && deps.current();
    if (!current()) return 'stale';
    const settings = this.selection(provider, raw, key, model, replace);
    if (this.pending) {
      if (this.pending.baseUrl !== base(raw) || this.pending.model !== model || key || provider.vendor !== 'openai' || base(provider.settings.baseUrl ?? '') !== this.pending.baseUrl) return 'changed';
    } else if (!settings) {
      return !replace && replacesServer(provider, raw) ? 'confirm' : 'changed';
    }
    try {
      const latest = await deps.readProvider();
      if (!current()) return 'stale';
      if (!sameServerSettings(provider, latest)) return 'changed';
      let expected = provider;
      if (settings) {
        const saved = await deps.saveProvider(settings);
        if (!current()) return 'stale';
        this.checked = undefined;
        this.pending = { baseUrl: settings.baseUrl, model, selected: false };
        expected = saved;
        deps.saved(saved);
      }
      // i18n-ok: provider/model is an opaque backend identifier.
      const reference = `openai/${model}`;
      if (!this.pending?.selected) {
        await deps.setDefaultModel(reference);
        if (!current()) return 'stale';
        this.pending!.selected = true;
      }
      const list = await deps.models();
      if (!current()) return 'stale';
      if (list.defaultModel !== reference || !list.models.some((m) => m.reference === reference)) return 'model';
      const confirmed = await deps.readProvider();
      if (!current()) return 'stale';
      if (!sameServerSettings(expected, confirmed)) return 'changed';
      return { models: list.models, reference };
    } catch {
      if (!current()) return 'stale';
      return this.pending ? 'model' : 'storage';
    }
  }
}
