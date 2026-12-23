/**
 * "See all models" as a person reads it: each model once per provider, its dated snapshots and
 * `-latest` alias folded under it, a readable name, and the model in use first. Pure, so the
 * picker (`chat/composer/pickers.ts`) only draws what `modelGroups` returns and the rules are
 * tested without a window.
 */
import type { ModelView } from './generated/ipc';
import { translate } from './i18n';
import { AUTO_LABEL, PROFILE_LABEL, profileOf } from './profiles';

/** One row of the list: the version shown, and the others behind its expander. */
export interface ModelRow {
  title: string;
  /** The whole id, where the name was made from its last part: a gateway may have two that end alike. */
  id?: string;
  primary: ModelView;
  /** Older or aliased versions, newest first. */
  versions: ModelView[];
  /** Whether the versions start open: the model in use or the only search match is among them. */
  open: boolean;
}

export interface ModelGroup {
  label: string;
  rows: ModelRow[];
}

/**
 * Splits a model id into its base and the date or alias that pins a version of it. `stamp` is
 * `latest`, a sortable `YYYYMMDD` (`YYYYMM00` for Mistral's `-YYMM`), or null for the base id.
 * Only the last path segment is looked at, since OpenRouter ids hold `/`.
 */
export function versionOf(id: string): { base: string; stamp: string | null } {
  const cut = id.lastIndexOf('/') + 1;
  const head = id.slice(0, cut);
  const seg = id.slice(cut);
  const found = (rest = '', stamp = '') => (rest ? { base: head + rest, stamp } : { base: id, stamp: null });
  const latest = /^(.*)-latest$/i.exec(seg);
  if (latest) return found(latest[1], 'latest');
  // `-2025-04-14` or `-20250514`, but not a mix of the two.
  const [, rest, y = '', mo = '', d = ''] = /^(.*)-(20\d\d)-(\d\d)-(\d\d)$/.exec(seg) ?? /^(.*)-(20\d\d)(\d\d)(\d\d)$/.exec(seg) ?? [];
  if (rest && month(mo) && day(d)) return found(rest, `${y}${mo}${d}`);
  // Mistral's `-2512`: a year that is plausibly a release, so `-1017` or `-2048` stay part of the name.
  const [, short, yy = '', mm = ''] = /^(.*)-(\d\d)(\d\d)$/.exec(seg) ?? [];
  if (short && Number(yy) >= 23 && Number(yy) <= 39 && month(mm)) return found(short, `20${yy}${mm}00`);
  return { base: id, stamp: null };
}

const month = (s: string) => Number(s) >= 1 && Number(s) <= 12;
const day = (s: string) => Number(s) >= 1 && Number(s) <= 31;

/** The undated id is the provider's alias for the newest, then `-latest`, then the newest date. */
function rank(stamp: string | null): string {
  if (stamp === null) return '3';
  if (stamp === 'latest') return '2';
  return `1${stamp}`;
}

const byRank = (a: string, b: string) => (a < b ? -1 : a > b ? 1 : 0);

/** Family names that are not just capitalised; the rest (Claude, Llama, Qwen…) are. */
const ACRONYMS = new Set(['gpt', 'glm']);

/** Words OpenAI writes in lower case after the model ("GPT-5 mini"). */
const LOWER = new Set(['mini', 'nano', 'latest']);

/** A name built from an id the catalogue does not know: `claude-sonnet-5-5` → "Claude Sonnet 5.5". */
function nameFromId(id: string): string {
  const seg = versionOf(id).base.split('/').pop() ?? id;
  const words: string[] = [];
  let joinNext = false; // after `gpt`, the next part joins with `-`
  let lastNumber = false; // the last word ended with a short number part, so `5`, `5` → `5.5`
  for (const part of seg.split(/[-_:\s]+/).filter(Boolean)) {
    const lower = part.toLowerCase();
    const isNumber = /^\d{1,2}$/.test(part);
    let word: string;
    if (/^a?e?\d+(\.\d+)?[bmk]$/i.test(part)) word = part.toUpperCase();
    else if (/^o\d+$/.test(lower) || LOWER.has(lower)) word = lower;
    else if (ACRONYMS.has(lower)) word = part.toUpperCase();
    // A replace keeps the brand's casing out of the interface's string catalog (scripts/ui-strings.mjs).
    else word = (part.charAt(0).toUpperCase() + part.slice(1)).replace(/^deepseek$/i, 'DeepSeek');
    if (joinNext && words.length) words[words.length - 1] += `-${word}`;
    else if (isNumber && lastNumber && words.length) words[words.length - 1] += `.${word}`;
    else words.push(word);
    joinNext = lower === 'gpt';
    lastNumber = isNumber;
  }
  return words.join(' ') || id;
}

/** The catalogue's name without "(latest)" or "(2024-08-06)", else one built from the id. */
export function readableName(model: ModelView): string {
  if (model.name && model.name !== model.id) {
    return model.name.replace(/\s*\((latest|\d{4}-\d{2}-\d{2})\)\s*$/i, '').trim() || model.name;
  }
  return nameFromId(model.id);
}

/**
 * The name of the model `reference` points at, also when `models` no longer has it: `lab/gpt-5-mini` from a
 * gateway is "GPT-5 mini". The id itself belongs in the full list, and in a tooltip with advanced options.
 */
export function nameOf(reference: string, models: readonly ModelView[]): string {
  // A reply records its model without the service's name before it.
  const model = models.find((m) => m.reference === reference) ?? models.find((m) => m.reference.endsWith(`/${reference}`));
  return model ? readableName(model) : nameFromId(reference);
}

/**
 * A model as one line of a `<select>` (an agent's model, Settings' model choices): a profile by
 * its translated name, Adaptive alone, and any other model as "provider · name". The profiles'
 * and Adaptive's entries came as "Profiles · Fast" and "Auto · Automatic" in English, built from
 * the backend's labels (change `parallel-work-clarity`).
 */
function modelOptionLabel(m: ModelView): string {
  const profile = profileOf(m.reference);
  if (profile) return `${PROFILE_LABEL[profile]} (profile)`;
  if (m.vendor === 'auto') return AUTO_LABEL;
  // The app's own two groups are translated; a provider's name is a name.
  const group = groupLabel(m);
  return `${m.vendor === 'agentcli' || m.vendor === 'acp' ? (translate(group) ?? group) : group} · ${readableName(m)}`;
}

/** A version's date as a person reads it, `latest` for the alias, or null for the undated id. */
function versionLabel(m: ModelView): string | null {
  const { stamp } = versionOf(m.id);
  if (!stamp || stamp === 'latest') return stamp;
  const [year, month, day] = [stamp.slice(0, 4), stamp.slice(4, 6), stamp.slice(6)];
  return day === '00' ? `${year}-${month}` : `${year}-${month}-${day}`;
}

/**
 * The models as the lines of a `<select>`, no two alike: GPT-4o, its `-latest` and each dated
 * snapshot share a name, so the ones that repeat say their version, and what is still the same
 * after that (a gateway may serve one model twice) says its id.
 */
export function modelOptions(models: readonly ModelView[], chosen?: string | null): { value: string; label: string; selected: boolean }[] {
  const repeated = (labels: string[]) => {
    const count = new Map<string, number>();
    for (const label of labels) count.set(label, (count.get(label) ?? 0) + 1);
    return (label: string) => (count.get(label) ?? 0) > 1;
  };
  const names = models.map(modelOptionLabel);
  const sameName = repeated(names);
  const dated = models.map((m, i) => {
    const name = names[i] ?? m.id;
    const version = sameName(name) ? versionLabel(m) : null;
    return version ? `${name} (${version})` : name;
  });
  const sameVersion = repeated(dated);
  return models.map((m, i) => {
    const label = dated[i] ?? m.id;
    return { value: m.reference, label: sameVersion(label) ? `${label} · ${m.id}` : label, selected: m.reference === chosen };
  });
}

/**
 * A model's group heading. The backend names the agent programs' group in English; the same
 * text here puts it in the interface's translations (it showed as "AGENT PROGRAMS", U2-03).
 */
function groupLabel(m: ModelView): string {
  return m.vendor === 'agentcli' ? 'Agent programs' : m.providerLabel;
}

/**
 * The full list: profiles left out (they are the menu's first page), duplicates by reference
 * dropped, versions folded per provider, filtered by `query`, and the group and row of `active`
 * first. The models in `yours` (references: what the person set up) make a group of their own at
 * the top, each on the version set up. Rows are sorted by name with numeric collation, in English
 * so the order does not move with the interface language.
 */
export function modelGroups(models: readonly ModelView[], active: string | null, query: string, yours: ReadonlySet<string> = new Set()): ModelGroup[] {
  const seen = new Set<string>();
  const byGroup = new Map<string, Map<string, ModelView[]>>();
  for (const m of models) {
    if (profileOf(m.reference)) continue;
    const ref = m.reference.toLowerCase();
    if (seen.has(ref)) continue;
    seen.add(ref);
    const group = groupLabel(m);
    const families = byGroup.get(group) ?? new Map<string, ModelView[]>();
    byGroup.set(group, families);
    const base = versionOf(m.id).base.toLowerCase();
    families.set(base, [...(families.get(base) ?? []), m]);
  }

  const q = query.trim().toLowerCase();
  const matches = (m: ModelView) => !q || `${readableName(m)} ${m.name} ${m.id} ${m.providerLabel}`.toLowerCase().includes(q);
  const groups: ModelGroup[] = [];
  const own: ModelRow[] = [];
  const holdsActive = (r: ModelRow) => r.primary.reference === active || r.versions.some((v) => v.reference === active);
  const byName = (a: ModelRow, b: ModelRow) => Number(holdsActive(b)) - Number(holdsActive(a)) || a.title.localeCompare(b.title, 'en', { numeric: true });
  for (const [label, families] of byGroup) {
    const rows: ModelRow[] = [];
    for (const members of families.values()) {
      const mine = (m: ModelView) => Number(yours.has(m.reference));
      const [primary, ...versions] = [...members].sort((a, b) => mine(b) - mine(a) || byRank(rank(versionOf(b.id).stamp), rank(versionOf(a.id).stamp)));
      // A family exists only once it has a member.
      if (!primary) continue;
      const primaryMatches = matches(primary);
      const versionMatches = versions.some(matches);
      if (!primaryMatches && !versionMatches) continue;
      const open = versions.some((v) => v.reference === active) || (Boolean(q) && !primaryMatches);
      (yours.has(primary.reference) ? own : rows).push({ title: readableName(primary), ...(primary.name === primary.id && primary.id.includes('/') ? { id: primary.id } : {}), primary, versions, open });
    }
    if (rows.length) groups.push({ label, rows: rows.sort(byName) });
  }
  const activeFirst = (g: ModelGroup) => Number(g.rows.some(holdsActive));
  groups.sort((a, b) => activeFirst(b) - activeFirst(a));
  return own.length ? [{ label: 'Your models', rows: own.sort(byName) }, ...groups] : groups;
}
