/** The settings dialog: navigation and search from the settings schema (`./schema`), each section drawn by its own module. */
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { modal } from '../ui/overlay';
import { state } from '../core/state';
import { modalHeader } from '../ui/ui';
import { renderAudio } from './audio';
import { renderAppearance } from './appearance';
import { renderGeneral } from './general';
import { renderPermissions } from './permissions';
import { renderProviders } from './providers';
import { renderProfile } from './profile';
import { SECTIONS, searchSettings, sectionDef } from './schema';
import type { SettingsSection } from '../core/generated/ipc';

/** A section of the dialog; the schema (`./schema`) lists them, with their labels and icons. */
export type Section = SettingsSection;

/** What draws each section; a section added to the schema without one is a type error. */
const RENDER: Record<Section, (content: HTMLElement, close: () => void) => void | Promise<void>> = {
  profile: renderProfile,
  providers: renderProviders,
  audio: renderAudio,
  permissions: renderPermissions,
  general: renderGeneral,
  appearance: renderAppearance,
};

export function openSettings(section: Section = 'profile'): Promise<void> {
  let current = section;
  return modal((close) => {
    const nav = h('nav', { class: 'settings-nav' });
    const body = h('div', { class: 'settings-body' });
    const name = state.instructions.name || 'You';
    // Search: matching settings replace the section list; choosing one opens it there.
    const search = h('input', { class: 'input settings-search', type: 'search', placeholder: 'Search settings' });
    let query = '';
    let focusLabel: string | null = null;
    search.addEventListener('input', () => {
      query = search.value.trim().toLowerCase();
      renderNav();
    });
    search.addEventListener('keydown', (e) => {
      if (e.key === 'Enter') (list.querySelector('.settings-hit') as HTMLButtonElement | null)?.click();
      if (e.key === 'Escape' && query) {
        e.stopPropagation();
        search.value = '';
        query = '';
        renderNav();
      }
    });
    // The profile line and the search box stay; only the list below them changes.
    const list = h('div', { class: 'settings-nav-list' });
    nav.append(h('div', { class: 'settings-user' }, h('span', { class: 'avatar' }, initials(name)), h('div', {}, h('strong', {}, name), h('small', { class: 'muted' }, 'Local profile'))), search, list);
    const renderNav = () => {
      clear(list);
      if (query) {
        const hits = searchSettings(query);
        list.append(h('div', { class: 'nav-heading' }, hits.length ? 'Settings' : 'Nothing found'));
        for (const { label, section } of hits) {
          const where = sectionDef(section);
          list.append(
            h(
              'button',
              {
                class: 'nav-item settings-hit',
                on: {
                  click: () => {
                    current = section;
                    focusLabel = label;
                    void renderBody();
                  },
                },
              },
              icon(where.icon, 16),
              h('span', { class: 'grow' }, label, h('small', { class: 'muted' }, ` · ${where.label}`))
            )
          );
        }
        return;
      }
      let group = '';
      for (const s of SECTIONS) {
        if (s.group !== group) {
          group = s.group;
          list.append(h('div', { class: 'nav-heading' }, group));
        }
        list.append(
          h(
            'button',
            {
              class: `nav-item${s.id === current ? ' active' : ''}`,
              on: {
                click: () => {
                  current = s.id;
                  renderNav();
                  void renderBody();
                },
              },
            },
            icon(s.icon, 16),
            s.label
          )
        );
      }
    };
    const renderBody = async () => {
      const title = sectionDef(current).label;
      clear(body, modalHeader(title, close));
      const content = h('div', { class: 'settings-content' });
      body.append(content);
      try {
        await RENDER[current](content, close);
      } catch (e) {
        content.append(h('p', { class: 'error-text' }, String(e)));
      }
      // From a search: bring the setting into view and flash its card.
      if (focusLabel) {
        const wanted = focusLabel.toLowerCase();
        focusLabel = null;
        const target = [...content.querySelectorAll<HTMLElement>('h3, .setting-row strong')].find((el) => (el.textContent ?? '').toLowerCase().startsWith(wanted.split(' (')[0]!));
        const box = target?.closest<HTMLElement>('.card, .setting-row') ?? target;
        if (box) {
          box.scrollIntoView({ block: 'center' });
          box.classList.add('flash');
          setTimeout(() => box.classList.remove('flash'), 1600);
        }
      }
    };
    renderNav();
    void renderBody();
    return h('div', { class: 'settings' }, nav, body);
  }, true);
}

function initials(name: string): string {
  return (
    name
      .split(/\s+/)
      .filter(Boolean)
      .slice(0, 2)
      .map((w) => w[0]!.toUpperCase())
      .join('') || 'U'
  );
}
