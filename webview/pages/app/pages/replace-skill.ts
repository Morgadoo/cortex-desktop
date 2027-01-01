/** The question before an imported skill takes the name of another one. */
import { sentence } from '../core/i18n';
import type { SkillImport } from '../core/generated/ipc';
import { h } from '../ui/h';
import { confirmDialog } from '../ui/overlay';

type Taken = Extract<SkillImport, { kind: 'exists' }>;
const LONGEST = 160;

/** A path or an address; a long one keeps its start, where it is, and its end, which file. */
function place(from: string): HTMLElement {
  const all = [...from];
  const text = all.length > LONGEST ? `${all.slice(0, LONGEST / 2).join('')}…${all.slice(1 - LONGEST / 2).join('')}` : from;
  return h('bdi', { class: 'no-translate', dir: 'ltr', title: from }, text);
}

/** What it says: where the new skill comes from, then what happens to the one that has the name. */
export function replaceLines(found: Taken): (Node | string)[][] {
  const name = (text: string) => h('bdi', { class: 'no-translate' }, text);
  return [
    sentence('The new one comes from {0}', place(found.from)),
    found.keptAs
      ? sentence('You already have a skill named “{0}”. It stays in your skills as “{1}”, turned off, with its files and earlier versions.', name(found.name), name(found.keptAs))
      : sentence('Cortex comes with a skill named “{0}”. The imported one takes its place until you delete it.', name(found.name)),
  ];
}

export const askToReplace = (found: Taken): Promise<boolean> => confirmDialog('Replace this skill?', replaceLines(found), 'Replace', false);
