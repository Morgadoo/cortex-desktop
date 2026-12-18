/**
 * Carrying out what the command palette's items do (`PaletteAction`), through the effects the
 * window passes in, so each action, its toast and its Undo are unit-tested. An action with a side
 * effect the screen does not show at once says what it did: "Run now" names the run, Privado and
 * the theme offer Undo, and so does a task added from the query. "Run now" has none: a run that started has already asked the model, and
 * delaying every run to allow Undo would slow the palette's most useful action.
 */
import type { ConnectionGroup } from '../core/connections';
import type { SettingsSection } from '../core/generated/ipc';
import type { SettingId } from '../core/generated/settings';
import type { LibraryTab } from '../core/library';
import type { Pillar } from '../core/pillars';
import type { View } from '../core/state';
import type { Theme } from '../theme/stored-theme';
import type { PaletteAction, PaletteCommand } from './palette-model';

/** What the palette may do to the window, given by `search.ts` (and by tests). */
export interface PaletteEffects {
  navigate(view: View): void;
  openProject(id: string): void;
  openPillar(pillar: Pillar): void;
  openLibrary(tab?: LibraryTab): void;
  openConnections(group?: ConnectionGroup): void;
  openSettings(section: SettingsSection, setting?: SettingId): void;
  openChatAt(id: string, index: number): void;
  newChat(): void;
  newProject(): void;
  newAgent(): void;
  searchAll(): void;
  archived(): void;
  whatsNew(): void;
  toggleAdvanced(): void;
  toggleSidebar(): void;
  toggleWidth(): void;
  runTask(id: string): Promise<void>;
  /** Opens a task list ('' is the person's own); `focusAdd` puts the focus in its new-task field. */
  openTasks(projectId: string, focusAdd: boolean): void;
  /** Adds a task to a list; the new task's id, to undo it. */
  addTask(projectId: string, title: string): Promise<string | null>;
  removeTask(projectId: string, id: string): Promise<void>;
  /** Privado's state now, read from the backend. */
  privateOn(): Promise<boolean>;
  setPrivate(on: boolean): Promise<void>;
  theme(): Theme;
  setTheme(theme: Theme): void;
  toast(message: string): void;
  undoToast(message: string, undo: () => void): void;
}

/** What a theme change says. */
export const THEME_SAID: Record<Theme, string> = {
  light: 'Light theme on.',
  dark: 'Dark theme on.',
  system: 'The theme follows the system.',
};

const THEME_OF: Partial<Record<PaletteCommand, Theme>> = { themeLight: 'light', themeDark: 'dark', themeSystem: 'system' };

async function togglePrivate(fx: PaletteEffects) {
  const was = await fx.privateOn();
  await fx.setPrivate(!was);
  fx.undoToast(was ? 'Private is off.' : 'Private is on: your messages stay on this computer.', () => void fx.setPrivate(was));
}

function setTheme(fx: PaletteEffects, theme: Theme) {
  const was = fx.theme();
  fx.setTheme(theme);
  fx.undoToast(THEME_SAID[theme], () => fx.setTheme(was));
}

async function runCommand(command: PaletteCommand, fx: PaletteEffects): Promise<void> {
  const theme = THEME_OF[command];
  if (theme) return setTheme(fx, theme);
  const plain: Partial<Record<PaletteCommand, () => void>> = {
    newChat: fx.newChat,
    newProject: fx.newProject,
    newAgent: fx.newAgent,
    toggleWidth: fx.toggleWidth,
    toggleAdvanced: fx.toggleAdvanced,
    toggleSidebar: fx.toggleSidebar,
    searchAll: fx.searchAll,
    archived: fx.archived,
    whatsNew: fx.whatsNew,
  };
  if (command === 'togglePrivate') return togglePrivate(fx);
  plain[command]?.call(fx);
}

/** Does what `action` says. Errors from the backend are the caller's to show. */
export async function runPalette(action: PaletteAction, fx: PaletteEffects): Promise<void> {
  switch (action.kind) {
    case 'command':
      return runCommand(action.command, fx);
    case 'chat':
      return fx.navigate({ kind: 'chat', id: action.id });
    case 'chatAt':
      return fx.openChatAt(action.id, action.index);
    case 'openProject':
      return fx.openProject(action.id);
    case 'agent':
      return fx.navigate({ kind: 'agent', id: action.id });
    case 'agentChat':
      return fx.navigate({ kind: 'home', agentId: action.id });
    case 'runTask':
      await fx.runTask(action.id);
      return fx.toast(`Running “${action.title}”. It will appear in your conversations.`);
    case 'openTasks':
      return fx.openTasks(action.projectId, action.focusAdd ?? false);
    case 'addTask': {
      const id = await fx.addTask(action.projectId, action.title);
      const said = action.listName === null ? `Added to your tasks: “${action.title}”.` : `Added to ${action.listName}: “${action.title}”.`;
      return fx.undoToast(said, () => void (id && fx.removeTask(action.projectId, id)));
    }
    case 'pillar':
      return fx.openPillar(action.pillar);
    case 'page':
      return fx.navigate({ kind: 'page', page: action.page });
    case 'library':
      return fx.openLibrary(action.tab);
    case 'connections':
      return fx.openConnections(action.group);
    case 'settings':
      return fx.openSettings(action.section, action.setting);
  }
}
