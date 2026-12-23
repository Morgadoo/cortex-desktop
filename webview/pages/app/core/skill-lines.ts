/**
 * What a skill does, in one line for a person. A built-in skill's own description is a rule for
 * the model ("Use when the user…", `automation/skills.rs`) and in English, so the lists show these
 * instead, translated like any other interface text. A person's own skill keeps what they wrote.
 */
import type { Skill } from './generated/ipc';
import { translate } from './i18n';

const LINES: Record<string, string> = {
  'build-knowledge-from-connectors': 'Let the assistant learn about you from your connected apps.',
  'challenge-my-thinking': 'Test an idea or a plan: its weak points and what is missing.',
  'create-skill-from-knowledge': 'Turn something you often do into a skill.',
  'data-analysis': 'Explore a spreadsheet, a CSV file or a table, with charts.',
  'deep-research': 'Research a question in many sources and get a report.',
  'discover-knowledge': 'See what the assistant remembers about you.',
  'doc-coauthoring': 'Write a proposal or a decision document together, step by step.',
  'document-review': 'Check a document for gaps, mistakes and contradictions.',
  'getting-started': 'See what the assistant can do and set it up.',
  'internal-comms': 'Write status reports, team updates and newsletters.',
  'meeting-prep': 'Prepare a meeting: the context, the agenda and what to ask.',
  'research-synthesis': 'Bring several sources together in one short text.',
  'sanitize-my-knowledge': 'Tidy up what the assistant remembers about you.',
  'set-up-my-knowledge': 'Tell the assistant about you, so that it remembers.',
  'skill-creator': 'Turn a way of working into a skill you can use again.',
  'stakeholder-translator': 'Rewrite a text for other readers.',
  'structured-extraction': 'Take tables and fields out of emails, PDFs or text.',
  'summarize-document': 'Sum up a document, a web page or a long text.',
  'video-analysis': 'Understand a video from its link or file, with the times.',
  'write-email': 'Write or improve an email or a message.',
};

type Described = Pick<Skill, 'name' | 'description' | 'origin'>;

export function skillLine(skill: Described): string {
  return (skill.origin === 'builtin' && LINES[skill.name]) || skill.description;
}

/** What a search in a list of skills looks in: the name, the description and the line as read. */
export function skillSearchText(skill: Described): string {
  const line = skillLine(skill);
  return `${skill.name} ${skill.description} ${translate(line) ?? line}`.toLowerCase();
}
