/** Local, opt-in tool suggestions. A delayed result can only update the suggestions row. */
import { api } from '../core/api';
import { clear, h } from '../ui/h';
import { button } from '../ui/ui';
import { suggestedTools } from './agent-wizard-model';

export function toolSuggestions(description: HTMLInputElement, choices: { id: string; label: string }[], machine: boolean, add: (id: string) => void) {
  const el = h('div', { class: 'wizard-more' });
  let ids: readonly string[] = [];
  let blocked: (id: string) => boolean = () => false;
  const draw = () => {
    const tools = choices.filter((t) => ids.includes(t.id) && blocked(t.id));
    el.hidden = !tools.length;
    clear(
      el,
      h('small', { class: 'muted' }, 'Suggested from your description'),
      tools.map((t) => button({ label: t.label, icon: 'plus', size: 'sm', onClick: () => add(t.id) }))
    );
  };
  let timer: ReturnType<typeof setTimeout>;
  const read = () => {
    clearTimeout(timer);
    ids = [];
    draw();
    const text = description.value.trim();
    if (!text) return;
    timer = setTimeout(async () => {
      if (!description.isConnected) return;
      const result = await api.agentNeeds(text, [], false).catch(() => null);
      if (!result || description.value.trim() !== text) return;
      ids = suggestedTools(result.needs, machine);
      draw();
    }, 300);
  };
  description.addEventListener('input', read);
  read();
  return {
    el,
    update(level: (id: string) => string) {
      blocked = (id) => level(id) === 'blocked';
      draw();
    },
  };
}
