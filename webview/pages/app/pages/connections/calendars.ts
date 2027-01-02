/** Ligações → Apps: calendars and contacts the assistant reads. Moved from Settings (R2.8); a row there (`row.ts`), a card in the agent wizard. */
import { clear, h } from '../../ui/h';
import { icon } from '../../ui/icons';
import { toast } from '../../ui/overlay';
import { button, card } from '../../ui/ui';
import { call, invoke } from '../../core/call';
import { plural } from '../../core/plural';
import { connectionRow } from './row';

interface CalendarSource {
  name: string;
  location: string;
}

interface Sources {
  calendars: CalendarSource[];
  contacts: CalendarSource[];
}

const NAME = 'Calendars and contacts';

/** Whether a calendar is set up: what the agent wizard shows as "Ready" for Calendar (R6.7). */
export async function hasCalendar(): Promise<boolean> {
  const settings = await invoke<{ calendars: CalendarSource[] }>('chat_calendar_sources').catch(() => ({ calendars: [] }));
  return settings.calendars.length > 0;
}

/**
 * Calendars and contacts (Osaurus): private ICS links or .ics files, and .vcf contact files,
 * that the assistant reads with calendar_events and find_contact. `changed` hears what is set up,
 * now and after each change.
 */
async function sourcesForm(changed: (now: Sources) => void = () => undefined): Promise<HTMLElement[]> {
  let settings = await invoke<Sources>('chat_calendar_sources').catch(() => ({ calendars: [], contacts: [] }));
  const list = h('div', { class: 'hook-list' });
  /** Whether it was saved: a calendar that cannot be read is not. */
  const save = async (next: typeof settings): Promise<boolean> => {
    try {
      const report = await call<string[]>('chat_set_calendar_sources', { settings: next });
      settings = next;
      render();
      if (report.length) toast(`Read ${report.join(', ')}.`);
      return true;
    } catch {
      // Already shown.
      return false;
    }
  };
  const render = () => {
    changed(settings);
    const rows = [...settings.calendars.map((c, i) => ({ c, kind: 'calendar' as const, i })), ...settings.contacts.map((c, i) => ({ c, kind: 'contacts' as const, i }))];
    clear(
      list,
      rows.length
        ? rows.map(({ c, kind, i }) =>
            h(
              'div',
              { class: 'hook-row' },
              icon(kind === 'calendar' ? 'calendar' : 'user', 16),
              h('div', { class: 'hook-text' }, h('strong', {}, c.name), h('code', {}, c.location.replace(/(https?:\/\/[^/]+\/).{12,}/, '$1…'))),
              h(
                'button',
                {
                  class: 'icon-btn small',
                  title: 'Remove',
                  on: { click: () => void save(kind === 'calendar' ? { ...settings, calendars: settings.calendars.filter((_, j) => j !== i) } : { ...settings, contacts: settings.contacts.filter((_, j) => j !== i) }) },
                },
                icon('trash', 15)
              )
            )
          )
        : h('p', { class: 'muted small' }, 'None yet.')
    );
  };
  const kind = h('select', { class: 'input select-sm' }, h('option', { value: 'calendar' }, 'Calendar'), h('option', { value: 'contacts' }, 'Contacts'));
  const name = h('input', { class: 'input', placeholder: 'Name, e.g. Work' });
  const location = h('input', { class: 'input', dir: 'ltr', placeholder: 'Private ICS link (https:// or webcal://) or a file' });
  const browse = button({
    variant: 'subtle',
    size: 'sm',
    label: 'File…',
    onClick: async () => {
      const path = await invoke<string | null>('chat_pick_calendar_file', { contacts: kind.value === 'contacts' }).catch(() => null);
      if (path) {
        location.value = path;
        if (!name.value)
          name.value = path
            .split(/[\\/]/)
            .pop()!
            .replace(/\.[^.]+$/, '');
      }
    },
  });
  const add = button({
    variant: 'secondary',
    icon: 'plus',
    label: 'Add',
    onClick: () => {
      const entry = { name: name.value.trim() || (kind.value === 'calendar' ? 'Calendar' : 'Contacts'), location: location.value.trim() };
      if (!entry.location) return toast('Paste a link or choose a file.', 'error');
      void save(kind.value === 'calendar' ? { ...settings, calendars: [...settings.calendars, entry] } : { ...settings, contacts: [...settings.contacts, entry] }).then((saved) => {
        if (!saved) return;
        name.value = '';
        location.value = '';
      });
    },
  });
  render();
  return [
    h(
      'p',
      { class: 'muted' },
      'Let the assistant read your schedule and look people up. Add a calendar’s private ICS link (Google, Proton, Outlook and iCloud all offer one) or an .ics file, and a .vcf contacts export. It only reads them; links are fetched when it asks.'
    ),
    list,
    h('div', { class: 'calendar-add' }, kind, name, location, browse, add),
  ];
}

/** The form alone, for the agent wizard's dialog. */
export async function calendarCard(): Promise<HTMLElement> {
  return card(h('h3', {}, NAME), ...(await sourcesForm()));
}

/** The row in Ligações; `count` says how many sources there are. */
export async function calendarRow(count: (sources: number) => void): Promise<HTMLElement> {
  const body = h('div', {});
  const row = connectionRow('calendars', { icon: 'calendar', name: NAME, purpose: 'Your schedule and the people you know. The assistant only reads them.' }, body);
  body.append(
    ...(await sourcesForm((now) => {
      const parts = [
        now.calendars.length ? plural(now.calendars.length, { one: '{0} calendar', other: '{0} calendars' }) : null,
        now.contacts.length ? plural(now.contacts.length, { one: '{0} contact list', other: '{0} contact lists' }) : null,
      ].filter((p) => p !== null);
      row.show({ connected: parts.length ? parts : null });
      count(now.calendars.length + now.contacts.length);
    }))
  );
  return row.el;
}
