/** Agent identity uses the same validated palette and glyphs as project tiles. */
import type { Agent } from '../core/generated/ipc';
import { projectIcon, iconPicker } from './project-icon';
import { h } from './h';
import { avatarPrefix } from './avatar-text';
import { isIconName } from './icons';

const templates: Record<string, string> = { '🔎': 'search:blue', '🔍': 'search:teal', '📰': 'book:orange', '🗂️': 'files:teal', '✍️': 'pencil:rose', '📅': 'calendar:violet', '📊': 'chart:green', '🌍': 'globe:blue' };
export function agentMark(agent: Partial<Agent>) {
  const value = agent.avatar ?? '';
  if (value.startsWith('glyph:') && isIconName(value.split(':')[1] ?? '')) return value;
  if (value.startsWith('emoji:')) return avatarPrefix(value.slice(6)).trim() || 'glyph:sparkle:violet';
  if (Object.prototype.hasOwnProperty.call(templates, value)) return ['glyph', templates[value]].join(':');
  const purpose = [agent.title, agent.name, agent.description, ...(agent.tools ?? [])].join(' ');
  if (/code|bash|program|terminal/i.test(purpose)) return 'glyph:terminal:green';
  if (/image|video|design|artista/i.test(purpose)) return 'glyph:palette:rose';
  if (/calendar|agenda|schedule/i.test(purpose)) return 'glyph:calendar:orange';
  if (/research|search|pesquis|investig|browser/i.test(purpose)) return 'glyph:search:blue';
  if (/writ|escrev|email|draft/i.test(purpose)) return 'glyph:pencil:teal';
  return 'glyph:sparkle:violet';
}
export function avatar(agent: Agent, size: 'small' | 'large' = 'small') {
  const mark = projectIcon(agentMark(agent), size === 'large' ? 25 : 14);
  mark.classList.add('agent-avatar', size);
  mark.title = agent.name;
  return mark;
}

export function avatarEditor(base?: Agent) {
  let value = base?.avatar ?? '';
  const el = h('div', { class: 'agent-icon-editor' });
  const emoji = h('input', { class: 'input avatar-input', placeholder: 'Emoji', 'aria-label': 'Emoji', maxlength: 4 });
  const draw = () => {
    emoji.value = value.startsWith('emoji:') ? value.slice(6) : value.startsWith('glyph:') ? '' : value;
    const picker = iconPicker(agentMark({ ...base, avatar: value }), (next) => {
      value = next;
      draw();
    });
    el.replaceChildren(picker, emoji);
  };
  emoji.addEventListener('change', () => {
    value = emoji.value.trim() ? `emoji:${emoji.value.trim()}` : '';
    draw();
  });
  draw();
  return {
    el,
    get value() {
      return value;
    },
    set value(next: string) {
      value = next;
      draw();
    },
  };
}
