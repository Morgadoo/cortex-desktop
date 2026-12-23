// Types for i18n-glossary.mjs, for the TypeScript test that imports it.
export const GLOSSARY_LANGUAGES: string[];
export function forbiddenRegex(entry: { pattern: string; word?: boolean; case?: boolean }): RegExp;
export function glossaryProblems(
  glossary: unknown,
  input: { catalog: string[]; translations: Record<string, Record<string, string>>; skip?: Set<string> }
): string[];
export function settingKeywords(generatedSettingsSource: string): Set<string>;
export function connectionWords(connectionsSource: string): Set<string>;
