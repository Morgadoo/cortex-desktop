/**
 * The settings schema as the window reads it: the dialog's sections and every setting its search
 * finds, declared once in Rust (`src-tauri/src/settings/schema.rs`) and generated into
 * `core/generated/settings.ts`, with what each level shows. No DOM here, so the lookups, the
 * levels and the search are unit-tested.
 */
import type { SectionDef, SettingDef, SettingsSection } from '../core/generated/ipc';
import { SETTINGS_SCHEMA, type SettingId } from '../core/generated/settings';
import { fold } from '../core/fold';
import { translate } from '../core/i18n';

export type { SettingId };

/** A setting as the window uses it: its id narrowed to the generated union. */
export type Setting = SettingDef & { id: SettingId };

/** The sections in navigation order, each with its group heading (empty for the basic ones). */
export const SECTIONS: readonly SectionDef[] = SETTINGS_SCHEMA.sections;

/** Every setting, in the order the search lists them and each section draws them. */
export const SETTINGS: readonly Setting[] = SETTINGS_SCHEMA.settings as Setting[];

export function sectionDef(id: SettingsSection): SectionDef {
  // The schema's tests guarantee every section a setting names is declared.
  return SECTIONS.find((s) => s.id === id)!;
}

export function settingDef(id: SettingId): Setting {
  return SETTINGS.find((s) => s.id === id)!;
}

/**
 * The section to open for a link: the one its setting is in, so a link stays right when a setting
 * moves; the section asked for when the link names no setting, or the switch, which has none.
 */
export function openAt(section: SettingsSection, setting?: SettingId): SettingsSection {
  return (setting && settingDef(setting).section) || section;
}

/** The sections the navigation lists: the basic ones, and the advanced ones with the switch on. */
export function visibleSections(advanced: boolean): SectionDef[] {
  return SECTIONS.filter((s) => advanced || s.level === 'basic');
}

/** What a section draws, in schema order: its basic settings, and its advanced ones when shown. */
export function sectionSettings(section: SettingsSection, advanced: boolean): Setting[] {
  return SETTINGS.filter((s) => s.section === section && (advanced || s.level === 'basic'));
}

/** Whether a section holds settings that only show at the advanced level. */
export function hasAdvanced(section: SettingsSection): boolean {
  return SETTINGS.some((s) => s.section === section && s.level === 'advanced');
}

/** What people look for most among the advanced settings, so a closed line names these first. */
const NAMED_FIRST: readonly SettingId[] = ['encrypt-data', 'storage-and-backups', 'activity-log', 'computer-use'];

/**
 * The names the closed line at the foot of a section gives (change `settings-plain-words`): what
 * its advanced settings are about, so nobody has to open it to know. A name that is a sentence
 * ("Turning off Private in a refused message also sends it") is left out. At most four, as a
 * longer list is not read; `more` is how many settings are not named.
 */
export function advancedNames(settings: readonly Pick<Setting, 'id' | 'label'>[]): { names: string[]; more: number } {
  const short = settings.filter((s) => s.label.length <= 30);
  const first = short.filter((s) => NAMED_FIRST.includes(s.id));
  const names = [...first, ...short.filter((s) => !first.includes(s))].slice(0, 4).map((s) => s.label);
  return { names, more: settings.length - names.length };
}

type Translated = (text: string) => string | null;

/** What a search reads of a setting: its label and keywords, in English and as shown. */
function searchText(s: Setting, translated: Translated): string {
  return fold([s.label, s.keywords, translated(s.label), translated(s.keywords)].filter(Boolean).join(' '));
}

/**
 * The settings whose label and keywords, in English or in the interface language, hold every
 * word typed, with or without its accents, in schema order, at every level; none for an empty
 * query. The dialog marks the advanced ones while the switch is off.
 */
export function searchSettings(query: string, translated: Translated = translate): Setting[] {
  const words = fold(query).split(/\s+/).filter(Boolean);
  if (!words.length) return [];
  return SETTINGS.filter((s) => {
    const text = searchText(s, translated);
    return words.every((w) => text.includes(w));
  });
}

/** Two forms of one word ("notificações", "notificação"): the same start, for most of the typed one. */
function alike(typed: string, known: string): boolean {
  let same = 0;
  while (same < typed.length && typed[same] === known[same]) same++;
  return same >= Math.max(4, Math.ceil((typed.length * 2) / 3));
}

/**
 * When no setting holds every word, as with a sentence ("change the size of the letters"): those
 * that hold the most of its words, in any of their forms. Shorter words ("the", "my") say nothing.
 */
export function similarSettings(query: string, translated: Translated = translate): Setting[] {
  const words = fold(query)
    .split(/[^\p{L}\p{N}]+/u)
    .filter((w) => w.length >= 4);
  const scored = SETTINGS.map((s) => {
    const known = searchText(s, translated).split(/[^\p{L}\p{N}]+/u);
    return { s, hits: words.filter((w) => known.some((k) => alike(w, k))).length };
  });
  const best = Math.max(0, ...scored.map((x) => x.hits));
  return best ? scored.filter((x) => x.hits === best).map((x) => x.s) : [];
}
