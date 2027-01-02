/**
 * An artifact's classification (R5.10): which models may read it. The four levels with their
 * names, the "Classification" entries the artifact panel's menu and the gallery card's menu show
 * (the current level checked), the badge a confidential or restricted artifact carries, and the
 * one call that changes it (`chat_set_artifact_classification`, no new version).
 */
import { call, callQuiet } from '../core/call';
import type { ArtifactType, Classification, EntryClass, ProjectMarks } from '../core/generated/ipc';
import { showAdvanced } from '../core/prefs';
import { h } from '../ui/h';
import { icon } from '../ui/icons';
import { popover } from '../ui/overlay';
import { iconButton } from '../ui/ui';

/** The levels, from the most open to the most closed. */
export const CLASSIFICATIONS: readonly Classification[] = ['public', 'internal', 'confidential', 'restricted'];

/** Each level's name as the interface shows it (translated on the page). */
export const CLASSIFICATION_LABEL: Record<Classification, string> = {
  public: 'Public',
  internal: 'Internal',
  confidential: 'Confidential',
  restricted: 'Restricted',
};

/** Whether the level keeps the artifact on this computer, so it carries a badge. */
export function staysHere(c: Classification | undefined): boolean {
  return c === 'confidential' || c === 'restricted';
}

/**
 * The small badge of a confidential or restricted artifact; nothing for the other levels. `compact`
 * shows the shield alone, named by its tooltip, for a crowded header.
 */
export function classificationBadge(c: Classification | undefined, compact = false): HTMLElement | null {
  if (!c || !staysHere(c)) return null;
  const label = CLASSIFICATION_LABEL[c];
  if (compact) return h('span', { class: `classification-badge compact level-${c}`, title: label, 'aria-label': label, role: 'img' }, icon('shield', 14));
  // Also inside a rendered notebook, whose other text is never translated.
  return h('span', { class: `classification-badge app-text level-${c}`, title: 'Stays on this computer' }, icon('shield', 12), h('span', { class: 'app-text' }, label));
}

/**
 * Whether a menu has the classification: it is for those who asked for advanced options, and for whoever has
 * something already marked, who would otherwise have no way to change it.
 */
export function classifies(current: Classification | undefined): boolean {
  return showAdvanced.get() || (current !== undefined && current !== 'internal');
}

/** Sets artifact `id`'s classification; false when it failed (the error is already shown). */
export async function setClassification(id: string, c: Classification): Promise<boolean> {
  try {
    await call('chat_set_artifact_classification', { id, classification: c });
    return true;
  } catch {
    return false;
  }
}

/**
 * The menu's "Classification" heading and one entry per level, the current one checked.
 * `choose` runs after the menu is closed (`close`).
 */
export function classificationItems(current: Classification | undefined, close: () => void, choose: (c: Classification) => void): HTMLElement[] {
  return [
    h('div', { class: 'menu-heading' }, 'Classification'),
    ...CLASSIFICATIONS.map((c) => {
      const mark = icon('check', 15);
      if (c !== current) mark.style.visibility = 'hidden';
      return h(
        'button',
        {
          class: `menu-item${c === current ? ' selected' : ''}`,
          role: 'menuitemradio',
          'aria-checked': String(c === current),
          on: {
            click: () => {
              close();
              if (c !== current) choose(c);
            },
          },
        },
        mark,
        h('span', {}, CLASSIFICATION_LABEL[c])
      );
    }),
  ];
}

/** The classification of a memory or a knowledge page as it counts now: its own, or its chat's. */
export function entryNow(entry: EntryClass): Classification {
  const own = entry.classification ?? 'internal';
  return entry.byChat && !staysHere(own) ? 'confidential' : own;
}

/** What a message gets of a knowledge page: its text, or for a confidential one where a model here looks it up. */
export function pageAttachment(p: EntryClass & { id: string; title: string; body: string }): { name: string; text: string } {
  if (staysHere(entryNow(p))) return { name: 'Confidential page', text: `Read the knowledge page ${p.id.slice(0, 8)} with knowledge_read.` };
  return { name: `Page: ${p.title || 'Untitled'}`, text: `# ${p.title}\n\n${p.body}` };
}

/** The menu that changes who may read a memory or a knowledge page, and what the choice does. */
export function entryMenu(entry: EntryClass & { id: string }, close: () => void, changed: () => void): HTMLElement {
  const now = entryNow(entry);
  // Raised by its chat, no level is the chosen one: each can be chosen, also after that chat is gone.
  const own = now === (entry.classification ?? 'internal') ? now : undefined;
  const choose = (c: Classification) => void call('chat_classify_entry', { id: entry.id, classification: c }).then(changed, () => undefined);
  const said = own ? 'Confidential and Restricted stay on this computer: only a model here reads them.' : 'Confidential because of the chat it came from. While that chat is confidential, this stays so whatever you choose.';
  return h('div', { class: 'menu' }, classificationItems(own, close, choose), h('p', { class: 'hint' }, said));
}

/** The badge of `now` and the button that opens `menu`, which changes who may read it. */
function control(now: Classification, menu: (close: () => void) => HTMLElement): HTMLElement | null {
  if (!classifies(now)) return null;
  const open = (e: MouseEvent) => {
    e.stopPropagation();
    const close = popover(
      button,
      menu(() => close())
    );
  };
  const button = iconButton({ icon: 'shield', title: 'Who may read it', size: 'sm', onClick: open });
  return h('span', { class: 'entry-classification' }, classificationBadge(now), button);
}

/** The badge of a memory or a knowledge page and the button that changes who may read it. */
export function entryClassification(entry: EntryClass & { id: string }, changed: () => void): HTMLElement | null {
  return control(entryNow(entry), (close) => entryMenu(entry, close, changed));
}

/** What the mark does beside keeping the whole on this computer. */
const MARK_HINT = {
  list: 'A chat that reads a confidential task list becomes confidential, and changes no more tasks.',
  folder: 'What is in a connected folder stays there. Cortex gives a confidential note only to a model on this computer, but a Code task, a command or another program that opens the folder can read it.',
};

/** The marks of a project's notebook, decisions or tasks in their view, as they were last read. */
export class Marks {
  private now: ProjectMarks | undefined;
  private failed = false;

  constructor(
    private readonly projectId: string,
    private readonly kind: Extract<ArtifactType, 'project-notebook' | 'decision' | 'task-list'>,
    private readonly redraw: () => void
  ) {}

  async read(): Promise<void> {
    this.now = await callQuiet<ProjectMarks>('chat_project_marks', { projectId: this.projectId, kind: this.kind });
    this.failed = !this.now;
  }

  /** The line that says the marks could not be read: without it, what has no badge looks open. */
  unread(): HTMLElement | null {
    return this.failed ? h('div', { class: 'project-note', role: 'note' }, icon('shield', 16), h('span', {}, 'Cortex could not check what is confidential here.')) : null;
  }

  /** The control of the whole; nothing before its first save. */
  control(): HTMLElement | null {
    const { id, classification } = this.now ?? {};
    return id && classification ? control(classification, (close) => this.menu(id, classification, close)) : null;
  }

  menu(id: string, now: Classification, close: () => void): HTMLElement {
    const choose = async (c: Classification) => {
      if (!(await setClassification(id, c))) return;
      await this.read();
      this.redraw();
    };
    const hints = ['Confidential and Restricted stay on this computer: only a model here reads them.', this.kind === 'task-list' ? MARK_HINT.list : MARK_HINT.folder];
    return h(
      'div',
      { class: 'menu' },
      classificationItems(now, close, (c) => void choose(c)),
      hints.map((hint) => h('p', { class: 'hint' }, hint))
    );
  }

  /** The badge of an entry, by its heading or id, that is confidential because of its chat. */
  badge(entry: string): HTMLElement | null {
    if (!this.now?.byChat.includes(entry)) return null;
    const badge = classificationBadge('confidential')!;
    badge.title = 'Confidential because of the chat it came from';
    return badge;
  }

  /** The entries that have a badge. */
  get byChat(): readonly string[] {
    return this.now?.byChat ?? [];
  }
}
