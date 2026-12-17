/** Ligações → Apps: calendars and contacts the assistant reads. Moved from Settings (R2.8). */
import { clear, h } from '../../ui/h';
import { icon } from '../../ui/icons';
import { toast } from '../../ui/overlay';
import { button, card } from '../../ui/ui';
import { call, invoke } from '../../core/call';

interface CalendarSource {
  name: string;
  location: string;
}

/** Whether a calendar is set up: what the agent wizard shows as "Ready" for Calendar (R6.7). */
export async function hasCalendar(): Promise<boolean> {
  const settings = await invoke<{ calendars: CalendarSource[] }>('chat_calendar_sources').catch(() => ({ calendars: [] }));
  return settings.calendars.length > 0;
}

/**
 * Calendars and contacts (Osaurus): private ICS links or .ics files, and .vcf contact files,
 * that the assistant reads with calendar_events and find_contact.
 */
export async function calendarCard(): Promise<HTMLElement> {
  let settings = await invoke<{ calendars: CalendarSource[]; contacts: CalendarSource[] }>('chat_calendar_sources').catch(() => ({ calendars: [], contacts: [] }));
  const list = h('div', { class: 'hook-list' });
  const save = async (next: typeof settings) => {
    try {
      const report = await call<string[]>('chat_set_calendar_sources', { settings: next });
      settings = next;
      render();
      if (report.length) toast(`Read ${report.join(', ')}.`);
    } catch {
      // Already shown.
    }
  };
  const render = () => {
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
  const location = h('input', { class: 'input', placeholder: 'Private ICS link (https:// or webcal://) or a file' });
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
      void save(kind.value === 'calendar' ? { ...settings, calendars: [...settings.calendars, entry] } : { ...settings, contacts: [...settings.contacts, entry] }).then(() => {
        name.value = '';
        location.value = '';
      });
    },
  });
  render();
  return card(
    h('h3', {}, 'Calendars and contacts'),
    h(
      'p',
      { class: 'muted' },
      'Let the assistant read your schedule and look people up. Add a calendar’s private ICS link (Google, Proton, Outlook and iCloud all offer one) or an .ics file, and a .vcf contacts export. It only reads them; links are fetched when it asks.'
    ),
    list,
    h('div', { class: 'calendar-add' }, kind, name, location, browse, add)
  );
}
