/**
 * The routines the Agendado page suggests, by the place the person chose in the welcome (audit
 * M7): someone who said "Personal" saw only AI-industry news. Each place gets everyday routines
 * of its own; with no place chosen, the personal ones, since the app is personal first. Only the
 * suggestions change: a routine the person makes from one is theirs to edit.
 */
import type { Frequency } from '../core/generated/ipc';
import type { Place } from '../core/welcome';

export interface RoutineSuggestion {
  title: string;
  prompt: string;
  frequency: Frequency;
}

/** Monday to Friday, as the routine editor counts days (0 is Monday). */
const WEEKDAYS = [0, 1, 2, 3, 4];

const PERSONAL: readonly RoutineSuggestion[] = [
  {
    title: 'Morning summary',
    prompt: 'Give me a short summary for the start of my day: my tasks and reminders for today, my calendar if one is set up, and anything due soon. Five lines at most.',
    frequency: { kind: 'weekly', days: WEEKDAYS, time: '07:30' },
  },
  {
    title: 'Bills and deadlines this week',
    prompt: 'List the bills, payments and deadlines I have this week from my tasks and notes, with the day each is due, the overdue ones first. Say so plainly when there are none.',
    frequency: { kind: 'weekly', days: [0], time: '09:00' },
  },
  {
    title: 'Plan the week',
    prompt: 'Help me plan the week ahead: my open tasks and each project’s next step, what is due, and a simple plan day by day. Keep it short.',
    frequency: { kind: 'weekly', days: [6], time: '18:00' },
  },
  {
    title: 'Local weather',
    prompt: 'Tell me today’s weather where I live, in two lines: temperature, rain and wind, and whether I need a coat or an umbrella. If you do not know where I live, say so and ask me to tell you in a chat.',
    frequency: { kind: 'daily', time: '07:00' },
  },
  {
    title: 'Something to read',
    prompt: 'Suggest one good long read for this evening on a subject I care about, from what you know of me: the title, the link and why it is worth my time, in three lines.',
    frequency: { kind: 'weekly', days: [4], time: '19:00' },
  },
];

const WORK: readonly RoutineSuggestion[] = [
  {
    title: 'Morning summary',
    prompt: 'Give me a short summary for the start of my day: my tasks and reminders for today, my calendar if one is set up, and anything due soon. Five lines at most.',
    frequency: { kind: 'weekly', days: WEEKDAYS, time: '08:30' },
  },
  {
    title: 'Plan the week',
    prompt: 'Help me plan the week ahead: my open tasks and each project’s next step, what is due, and a simple plan day by day. Keep it short.',
    frequency: { kind: 'weekly', days: [0], time: '08:00' },
  },
  {
    title: 'Weekly AI industry news summary',
    prompt: 'Send me a summary of the most important AI industry news from the past week: model releases, funding, regulation and notable research. Five bullets with dates and sources.',
    frequency: { kind: 'weekly', days: [0], time: '05:30' },
  },
  {
    title: 'Weekly economy and market trends',
    prompt: 'Send me a weekly summary of the main economic and market trends: indices, rates, energy prices and notable company news, with sources.',
    frequency: { kind: 'weekly', days: [0], time: '08:15' },
  },
];

const STUDY: readonly RoutineSuggestion[] = [
  {
    title: 'Plan the week',
    prompt: 'Help me plan the week ahead: my open tasks and each project’s next step, what is due, and a simple plan day by day. Keep it short.',
    frequency: { kind: 'weekly', days: [6], time: '18:00' },
  },
  {
    title: 'Deadlines this week',
    prompt: 'List my assignments, exams and other deadlines this week from my tasks and notes, with the day each is due, the nearest first. Say so plainly when there are none.',
    frequency: { kind: 'weekly', days: [0], time: '09:00' },
  },
  {
    title: 'Review what I learned',
    prompt: 'Ask me five short questions on what I studied this week, from my notes and chats, then give me the answers. Keep it to one screen.',
    frequency: { kind: 'weekly', days: [4], time: '18:00' },
  },
  {
    title: 'Something to read',
    prompt: 'Suggest one good long read for this evening on a subject I care about, from what you know of me: the title, the link and why it is worth my time, in three lines.',
    frequency: { kind: 'weekly', days: [4], time: '19:00' },
  },
];

const BY_PLACE: Record<Place, readonly RoutineSuggestion[]> = { personal: PERSONAL, work: WORK, study: STUDY };

/**
 * The routines to suggest for `place`, less those the person already has (by title, in the
 * language they were made in or in English).
 */
export function routineSuggestions(place: Place | '', have: readonly string[] = [], translate: (text: string) => string = (t) => t): RoutineSuggestion[] {
  const titles = new Set(have);
  return (place ? BY_PLACE[place] : PERSONAL).filter((s) => !titles.has(s.title) && !titles.has(translate(s.title)));
}
