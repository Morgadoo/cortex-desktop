/** What `/` in the message box lists: the app's own commands, then the skills used most. */
import { translate } from '../../core/i18n';
import type { Skill } from '../../core/generated/ipc';
import { skillLine } from '../../core/skill-lines';

interface SlashCommand {
  name: string;
  desc: string;
  icon: string;
  /** Needs a chat that already exists. */
  inChat?: boolean;
  /** Needs something attached to the message. */
  attached?: boolean;
}

const SLASH_COMMANDS: SlashCommand[] = [
  { name: 'new', desc: 'Start a new chat', icon: 'plus' },
  { name: 'temporary', desc: 'Start a chat that is not saved', icon: 'chatDashed' },
  { name: 'model', desc: 'Choose the model', icon: 'sparkle' },
  { name: 'voice', desc: 'Talk hands-free', icon: 'wave' },
  { name: 'clear', desc: 'Remove the attachments from the composer', icon: 'close', attached: true },
  { name: 'fork', desc: 'Branch this chat into a new one', icon: 'branch', inChat: true },
  { name: 'context', desc: 'See what fills the context window', icon: 'book', inChat: true },
  { name: 'settings', desc: 'Model settings for this chat', icon: 'settings', inChat: true },
  { name: 'export', desc: 'Export this chat as Markdown', icon: 'download', inChat: true },
];

const fold = (text: string) => text.normalize('NFD').replace(/\p{M}/gu, '').toLowerCase();

/**
 * What was typed matches the start of the command's name, or of a longer word in the line the
 * person reads ("/mod" and "/escolhe" both find the model), so nobody has to know the English name.
 */
function found(typed: string, name: string, line: string): boolean {
  const wanted = fold(typed);
  if (!wanted || name.startsWith(wanted)) return true;
  return (
    wanted.length > 2 &&
    fold(translate(line) ?? line)
      .split(/[^\p{L}\p{N}]+/u)
      .some((word) => word.startsWith(wanted))
  );
}

export function slashCommands(typed: string, now: { inChat: boolean; attached: boolean }): SlashCommand[] {
  return SLASH_COMMANDS.filter((c) => (!c.inChat || now.inChat) && (!c.attached || now.attached) && found(typed, c.name, c.desc));
}

/** The skills that are on, the ones used most first: the menu learns from use. */
export function slashSkills(typed: string, skills: Skill[], uses: Record<string, number>): Skill[] {
  return skills.filter((s) => s.enabled && found(typed, s.name, skillLine(s))).sort((a, b) => (uses[b.name] ?? 0) - (uses[a.name] ?? 0));
}
