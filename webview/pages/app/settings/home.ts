/**
 * Settings → Appearance (advanced): the Hoje start screen's optional sections. "Needs you" is not
 * among them: what waits for the person always shows. Preferences of this window (`core/prefs.ts`).
 */
import { changed } from '../core/state';
import { homeShowsDays, homeShowsProjects, homeShowsResults, homeShowsToday, homeShowsTomorrow } from '../core/prefs';
import type { Pref } from '../core/prefs';
import { h } from '../ui/h';
import { card, switchInput } from '../ui/ui';
import type { Cards } from './card';
import { row } from './row';

function sectionSwitch(label: string, description: string, pref: Pref<boolean>): HTMLElement {
  return row(
    label,
    description,
    switchInput(pref.get(), (v) => {
      pref.set(v);
      changed();
    })
  );
}

function homeSectionsCard(): HTMLElement {
  return card(
    h('h3', {}, 'Start screen'),
    h('p', { class: 'muted' }, 'What the start screen shows under the message box. What needs you always shows.'),
    sectionSwitch('Today', 'Scheduled runs, calendar events and your open tasks, what is due first.', homeShowsToday),
    sectionSwitch('Active projects', 'Your latest projects, each with its latest chat to continue.', homeShowsProjects),
    sectionSwitch('Tomorrow', 'Tomorrow’s routines and the tasks due or reminding tomorrow, when there are any.', homeShowsTomorrow),
    sectionSwitch('Recent results', 'What your agents finished in the last 7 days.', homeShowsResults),
    sectionSwitch('Activity by day', 'Find chats, tasks, merges and runs by date.', homeShowsDays)
  );
}

export const homeCards = {
  'home-sections': homeSectionsCard,
} satisfies Cards;
