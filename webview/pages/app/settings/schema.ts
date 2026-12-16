/**
 * The settings schema as the window reads it: the dialog's sections and every setting its search
 * finds, declared once in Rust (`src-tauri/src/settings/schema.rs`) and generated into
 * `core/generated/settings.ts`. No DOM here, so the lookups and the search are unit-tested.
 */
import type { SectionDef, SettingDef, SettingsSection } from '../core/generated/ipc';
import { SETTINGS_SCHEMA } from '../core/generated/settings';

/** The sections in navigation order, each with its group heading. */
export const SECTIONS: readonly SectionDef[] = SETTINGS_SCHEMA.sections;

/** Every setting, in the order the search lists them. */
export const SETTINGS: readonly SettingDef[] = SETTINGS_SCHEMA.settings;

export function sectionDef(id: SettingsSection): SectionDef {
  // The schema's tests guarantee every section a setting names is declared.
  return SECTIONS.find((s) => s.id === id)!;
}

/** The settings whose label and keywords hold every word typed, in schema order; none for an empty query. */
export function searchSettings(query: string): SettingDef[] {
  const words = query.trim().toLowerCase().split(/\s+/).filter(Boolean);
  if (!words.length) return [];
  return SETTINGS.filter((s) => {
    const text = `${s.label} ${s.keywords}`.toLowerCase();
    return words.every((w) => text.includes(w));
  });
}
