/**
 * The settings dialog: navigation, levels and search from the settings schema (`./schema`), each
 * setting drawn by its card (`./cards`). Basic shows seven sections and their basic settings; the
 * rest shows with "Show advanced options" (at the foot of the navigation), for one section when
 * asked, or when the search opens it. Connections are not settings: the search sends someone
 * looking for one to Ligações (`core/connections.ts`).
 */
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { modal } from '../ui/overlay';
import { changed, state } from '../core/state';
import { showAdvanced } from '../core/prefs';
import { translate } from '../core/i18n';
import { button, modalHeader } from '../ui/ui';
import { cardContext, drawCard, drawnApart, drawSettings } from './cards';
import { advancedNames, hasAdvanced, openAt, searchSettings, sectionDef, sectionSettings, settingDef, similarSettings, visibleSections, type Setting, type SettingId } from './schema';
import type { SettingsSection } from '../core/generated/ipc';
import { aboutContainerEngine, CONNECTION_GROUPS, connectionGroupFor, openConnections, openContainerEngine } from '../core/connections';
import { userAvatar } from '../ui/user-avatar';
import { forSpecialists } from './specialists';
import { modelSummary, privacySummary } from './service-summary';

/** A section of the dialog; the schema (`./schema`) lists them, with their labels, icons and levels. */
export type Section = SettingsSection;

/**
 * Opens Settings at `section`; with `focus`, at that setting's card, shown even when it is
 * advanced and the switch is off.
 */
export function openSettings(section: Section = 'profile', focus?: SettingId): Promise<void> {
  let current = openAt(section, focus);
  let focusId: SettingId | null = focus ?? null;
  // Sections whose advanced settings show for this visit while the switch is off.
  const revealed = new Set<Section>();
  // And those whose group for specialists is open.
  const unfolded = new Set<Section>();
  if (focus && settingDef(focus).level === 'advanced') revealed.add(current);
  return modal((close) => {
    const nav = h('nav', { class: 'settings-nav' });
    const body = h('div', { class: 'settings-body' });
    const name = state.instructions.name || 'You';
    const advanced = () => showAdvanced.get();
    // Search: matching settings replace the section list; choosing one opens it there.
    const search = h('input', { class: 'input settings-search', type: 'search', placeholder: 'Search settings' });
    let query = '';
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
    // The profile line and the search box stay; only the list below them changes. The switch
    // sits at the foot, out of the list, as wireframe 04 draws it.
    const list = h('div', { class: 'settings-nav-list' });
    const foot = h('div', { class: 'settings-nav-foot' });
    nav.append(h('div', { class: 'settings-user' }, userAvatar(state.instructions.name), h('div', {}, h('strong', {}, name), h('small', { class: 'muted' }, 'Local profile'))), search, list, foot);

    /** The switch changed (here or from a section's "Always show"): everything is drawn again. */
    const levelChanged = () => {
      if (!advanced()) {
        revealed.clear();
        if (sectionDef(current).level === 'advanced') current = 'profile';
      }
      renderNav();
      renderFoot();
      void renderBody();
    };
    const alwaysShow = () => {
      showAdvanced.set(true);
      // Open chats draw their header again, as when the switch itself is turned on.
      changed();
      levelChanged();
    };
    const renderFoot = () => void drawCard('show-advanced-options', cardContext(levelChanged, close)).then((drawn) => clear(foot, ...[drawn].flat()));

    const renderNav = () => {
      clear(list);
      if (query) {
        const exact = searchSettings(query);
        // Connections are set up in Ligações, not here: someone searching for one is sent there.
        const group = CONNECTION_GROUPS.find((g) => g.id === connectionGroupFor(query));
        const hits = exact.length || group ? exact : similarSettings(query);
        if (hits.length || !group) list.append(h('div', { class: 'nav-heading' }, exact.length ? 'Settings' : hits.length ? 'Similar settings' : 'Nothing found'));
        for (const hit of hits) {
          const where = hit.section ? sectionDef(hit.section) : null;
          list.append(
            h(
              'button',
              {
                class: 'nav-item settings-hit',
                on: {
                  click: () => {
                    if (!hit.section) return flash(foot);
                    current = hit.section;
                    if (hit.level === 'advanced' && !advanced()) revealed.add(current);
                    focusId = hit.id;
                    void renderBody();
                  },
                },
              },
              icon(where?.icon ?? 'settings', 16),
              // The section's name as a text node of its own, so the interface language translates it.
              h('span', { class: 'grow' }, hit.label, where ? h('small', { class: 'muted' }, ' · ', where.label) : null),
              // Found although hidden at this level: say so before it opens.
              hit.level === 'advanced' && !advanced() ? h('span', { class: 'tag' }, 'Advanced') : null
            )
          );
        }
        if (group) {
          list.append(
            h('div', { class: 'nav-heading' }, 'Connections'),
            h(
              'button',
              {
                class: 'nav-item settings-hit',
                on: {
                  click: () => {
                    close();
                    if (aboutContainerEngine(query)) openContainerEngine();
                    else openConnections(group.id);
                  },
                },
              },
              icon('plug', 16),
              h('span', { class: 'grow' }, 'Set up in Connections', h('small', { class: 'muted' }, ' · ', group.label))
            )
          );
        }
        return;
      }
      let group = '';
      for (const s of visibleSections(advanced())) {
        if (s.group !== group) {
          group = s.group;
          if (group) list.append(h('div', { class: 'nav-heading' }, group));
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

    /** Where advanced settings start while the switch is off: a heading and the offer to keep them. */
    const advancedHeading = () => h('div', { class: 'settings-advanced-head' }, h('span', {}, 'Advanced'), button({ variant: 'link', size: 'sm', label: 'Always show advanced options', onClick: alwaysShow }));

    let drawing = 0;
    const renderBody = async () => {
      const token = ++drawing;
      const def = sectionDef(current);
      clear(body, modalHeader(def.label, close));
      const content = h('div', { class: 'settings-content' });
      body.append(content);
      const ctx = cardContext(() => {
        if (token === drawing) void renderBody();
      }, close);
      const section = current;
      const drawFolding = async (into: HTMLElement, settings: Setting[], context: typeof ctx) => {
        await drawSettings(into, ids(settings.filter((s) => !s.specialist)), context);
        const special = settings.filter((s) => s.specialist);
        if (!special.length || token !== drawing) return;
        if (special.some((s) => s.id === focusId)) unfolded.add(section);
        const fold = forSpecialists(
          unfolded.has(section),
          (inside) => drawSettings(inside, ids(special), context),
          (open) => (open ? unfolded.add(section) : unfolded.delete(section))
        );
        into.append(fold.el);
        await fold.ready;
      };
      if (current === 'privacy') content.append(privacySummary());
      if (current === 'model')
        content.append(
          modelSummary(() => {
            current = 'privacy';
            renderNav();
            void renderBody();
          })
        );
      if (def.level === 'advanced') {
        // Opened from the search or a link while the switch is off.
        if (!advanced()) content.append(advancedHeading());
        await drawFolding(content, sectionSettings(current, true), ctx);
      } else {
        await drawSettings(content, ids(sectionSettings(current, false)), ctx);
        if (token !== drawing) return;
        const extra = sectionSettings(current, true).filter((s) => s.level === 'advanced');
        if (extra.length && advanced()) {
          await drawFolding(content, extra, ctx);
        } else if (hasAdvanced(current)) {
          const details = h('details', { open: revealed.has(section) }, advancedLine(extra));
          const cards = h('div', { class: 'settings-more' }, button({ variant: 'link', size: 'sm', label: 'Always show advanced options', onClick: alwaysShow }));
          details.append(cards);
          content.append(details);
          let loaded = false;
          const toggle = async () => {
            if (token !== drawing) return;
            if (!details.open) return void revealed.delete(section);
            revealed.add(section);
            if (loaded) return;
            loaded = true;
            await drawFolding(cards, extra, ctx);
          };
          details.ontoggle = toggle;
          await toggle();
        }
      }
      if (token !== drawing || !focusId) return;
      // From a search or a link: bring the setting into view and flash its card.
      const id = focusId;
      focusId = null;
      const box = content.querySelector<HTMLElement>(`[data-setting="${id}"]`) ?? rowByLabel(content, settingDef(id).label);
      if (box) {
        box.scrollIntoView({ block: 'center' });
        flash(box);
        if (id === 'images-and-voice') box.querySelector<HTMLInputElement>('input')?.focus({ preventScroll: true });
      }
    };
    renderNav();
    renderFoot();
    void renderBody();
    return h('div', { class: 'settings' }, nav, body);
  }, true);
}

/** The closed line at the foot of a section, with the names of what it shows. */
function advancedLine(settings: readonly Setting[]): HTMLElement {
  const { names, more } = advancedNames(settings.filter((s) => drawnApart(s.id) && !s.specialist));
  return h(
    'summary',
    { class: 'settings-more-line' },
    h(
      'span',
      {},
      h('span', {}, 'Show advanced options for this section'),
      h(
        'small',
        { class: 'muted' },
        // Each name a text of its own, so the interface language translates it.
        names.flatMap((name, i) => [i ? ' · ' : null, h('span', {}, name)]),
        more ? [names.length ? ' · ' : null, h('span', {}, `and ${more} more`)] : null
      )
    )
  );
}

/** A setting drawn inside another's card: its heading or row, by its label in English or as shown. */
function rowByLabel(content: HTMLElement, label: string): HTMLElement | null {
  const wanted = [label, translate(label) ?? label].map((l) => l.toLowerCase().split(' (')[0]!);
  const target = [...content.querySelectorAll<HTMLElement>('h3, .setting-row strong')].find((el) => wanted.some((w) => (el.textContent ?? '').toLowerCase().startsWith(w)));
  return target?.closest<HTMLElement>('.card, .setting-row') ?? target ?? null;
}

function ids(settings: readonly { id: SettingId }[]): SettingId[] {
  return settings.map((s) => s.id);
}

function flash(el: HTMLElement) {
  el.classList.add('flash');
  setTimeout(() => el.classList.remove('flash'), 1600);
}
