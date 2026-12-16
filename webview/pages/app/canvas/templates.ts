/**
 * The built-in templates (R4.7, report 09 §6.6; design D7 of `office-import-templates`): a
 * report, a letter and meeting notes as documents, and a simple five-slide deck. Each is written
 * from short English strings passed through `translate`, so the new artifact is in the person's
 * interface language; the gallery's Create menu offers them and the backend stores the result
 * as an artifact made by the person, with no chat and no model.
 */
import type { ArtifactType } from '../core/generated/ipc';
import { translate } from '../core/i18n';

export type TemplateId = 'report' | 'letter' | 'meeting' | 'deck';

export interface Template {
  id: TemplateId;
  type: Extract<ArtifactType, 'document' | 'slides'>;
  /** The menu entry, and the new artifact's title. */
  label: string;
  icon: string;
  /** The template's Markdown (Marp for the deck), in the interface language. */
  write: () => string;
}

/** A string in the interface language: the catalog's translation, or the English text. */
const t = (text: string): string => translate(text) ?? text;

function report(): string {
  return [
    `# ${t('Report')}`,
    `## ${t('Summary')}`,
    t('Write the main point in two or three sentences.'),
    `## ${t('Background')}`,
    t('Say why this report exists and what it covers.'),
    `## ${t('Findings')}`,
    [`| ${t('Finding')} | ${t('Detail')} |`, '| --- | --- |', `| ${t('First finding')} | ${t('What you saw, with numbers.')} |`, `| ${t('Second finding')} | ${t('What it means.')} |`].join('\n'),
    `## ${t('Recommendations')}`,
    [`- ${t('What to do first')}`, `- ${t('What to do next')}`].join('\n'),
    `## ${t('Next steps')}`,
    [`1. ${t('Who does what, and by when')}`, `2. ${t('When to look at this again')}`].join('\n'),
  ].join('\n\n');
}

function letter(): string {
  return [
    `${t('Your name')}\\\n${t('Your address')}`,
    t('Date'),
    `${t('Recipient’s name')}\\\n${t('Their address')}`,
    `**${t('Subject')}:** ${t('What this letter is about')}`,
    t('Dear recipient,'),
    t('Say why you are writing in the first paragraph.'),
    t('Give the details in the second paragraph.'),
    t('Say what you would like to happen next.'),
    t('Kind regards,'),
    t('Your name'),
  ].join('\n\n');
}

function meeting(): string {
  return [
    `# ${t('Meeting notes')}`,
    `**${t('Date')}:** ${t('When the meeting was')}\\\n**${t('Participants')}:** ${t('Who was there')}`,
    `## ${t('Agenda')}`,
    [`1. ${t('First topic')}`, `2. ${t('Second topic')}`].join('\n'),
    `## ${t('Notes')}`,
    t('What was said about each topic.'),
    `## ${t('Decisions')}`,
    `- ${t('What was decided')}`,
    `## ${t('Action items')}`,
    [`| ${t('Action')} | ${t('Owner')} | ${t('Due')} |`, '| --- | --- | --- |', `| ${t('What to do')} | ${t('Who')} | ${t('When')} |`].join('\n'),
  ].join('\n\n');
}

/** Marp's front matter, built from its keys so the YAML is not taken for interface text. */
const FRONT_MATTER = [
  '---',
  ...[
    ['marp', 'true'],
    ['paginate', 'true'],
  ].map((kv) => kv.join(': ')),
  '---',
].join('\n');

function deck(): string {
  const slides = [
    [`# ${t('Presentation title')}`, `${t('Your name')} · ${t('Date')}`],
    [`## ${t('Agenda')}`, [`1. ${t('The question')}`, `2. ${t('What we found')}`, `3. ${t('What we propose')}`].join('\n')],
    [`## ${t('The question')}`, [`- ${t('What problem are we solving?')}`, `- ${t('Why does it matter now?')}`].join('\n')],
    [`## ${t('What we found')}`, [`- ${t('First point')}`, `- ${t('Second point')}`, `- ${t('Third point')}`].join('\n')],
    [`## ${t('Next steps')}`, t('Thank you. Questions?')],
  ];
  return `${FRONT_MATTER}\n\n${slides.map((s) => s.join('\n\n')).join('\n\n---\n\n')}\n`;
}

/** The templates, in the Create menu's order. */
export const TEMPLATES: readonly Template[] = [
  { id: 'report', type: 'document', label: 'Report', icon: 'file', write: report },
  { id: 'letter', type: 'document', label: 'Letter', icon: 'pencil', write: letter },
  { id: 'meeting', type: 'document', label: 'Meeting notes', icon: 'checklist', write: meeting },
  { id: 'deck', type: 'slides', label: 'Simple presentation', icon: 'monitor', write: deck },
];

/** What the backend is asked to create from template `id`: its type, title and Markdown. */
export function fromTemplate(id: TemplateId): { artifactType: Template['type']; title: string; content: string } {
  const template = TEMPLATES.find((x) => x.id === id) ?? TEMPLATES[0]!;
  return { artifactType: template.type, title: t(template.label), content: template.write() };
}
