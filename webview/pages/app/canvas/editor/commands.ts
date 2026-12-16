/**
 * The document editor's toolbar as one table: what each button is called, what it shows, which
 * shortcut does the same, what it runs in the editor and how its "on" state is read. The page
 * draws the toolbar from it and the frame runs it, so the two cannot disagree.
 *
 * Only types come from Tiptap here, so the page can import the table without loading Tiptap.
 * Shortcuts are Tiptap's own (its `Mod` is Ctrl, ⌘ on macOS), plus Ctrl+K and Ctrl+S, which the
 * frame handles.
 */
import type { Editor } from '@tiptap/core';

export const COMMAND_IDS = [
  'undo',
  'redo',
  'h1',
  'h2',
  'h3',
  'bold',
  'italic',
  'strike',
  'code',
  'link',
  'bullet',
  'number',
  'task',
  'quote',
  'codeblock',
  'table',
  'rule',
  'add-row',
  'add-column',
  'delete-row',
  'delete-column',
  'delete-table',
] as const;

export type CommandId = (typeof COMMAND_IDS)[number];

/** Buttons are grouped; `table` tools show only while the cursor is in a table. */
export type CommandGroup = 'history' | 'heading' | 'inline' | 'block' | 'insert' | 'table';

export interface Command {
  id: CommandId;
  group: CommandGroup;
  /** The button's name, with its shortcut, as its tooltip and accessible name. */
  title: string;
  /** What the button shows: a few characters, unless it has an icon. */
  text: string;
  /** An icon of the page's set (`ui/icons.ts`), shown instead of `text`. */
  icon?: string;
  /** Runs it; `href` is the link address for `link` ('' removes the link). */
  run: (editor: Editor, href?: string) => boolean;
  /** Whether the selection already has it (the button shows pressed). */
  active?: (editor: Editor) => boolean;
}

/** A command chain that gives the editor back the keyboard; a headless editor (the tests) has nothing to focus. */
const chain = (editor: Editor) => (editor.isEditable && editor.options.element ? editor.chain().focus() : editor.chain());

export const COMMANDS: Command[] = [
  { id: 'undo', group: 'history', title: 'Undo (Ctrl+Z)', text: '↶', icon: 'undo', run: (e) => chain(e).undo().run() },
  { id: 'redo', group: 'history', title: 'Redo (Ctrl+Shift+Z)', text: '↷', icon: 'redo', run: (e) => chain(e).redo().run() },
  { id: 'h1', group: 'heading', title: 'Heading 1', text: 'H1', run: (e) => chain(e).toggleHeading({ level: 1 }).run(), active: (e) => e.isActive('heading', { level: 1 }) },
  { id: 'h2', group: 'heading', title: 'Heading 2', text: 'H2', run: (e) => chain(e).toggleHeading({ level: 2 }).run(), active: (e) => e.isActive('heading', { level: 2 }) },
  { id: 'h3', group: 'heading', title: 'Heading 3', text: 'H3', run: (e) => chain(e).toggleHeading({ level: 3 }).run(), active: (e) => e.isActive('heading', { level: 3 }) },
  { id: 'bold', group: 'inline', title: 'Bold (Ctrl+B)', text: 'B', run: (e) => chain(e).toggleBold().run(), active: (e) => e.isActive('bold') },
  { id: 'italic', group: 'inline', title: 'Italic (Ctrl+I)', text: 'I', run: (e) => chain(e).toggleItalic().run(), active: (e) => e.isActive('italic') },
  { id: 'strike', group: 'inline', title: 'Strikethrough (Ctrl+Shift+S)', text: 'S', run: (e) => chain(e).toggleStrike().run(), active: (e) => e.isActive('strike') },
  { id: 'code', group: 'inline', title: 'Inline code (Ctrl+E)', text: '</>', run: (e) => chain(e).toggleCode().run(), active: (e) => e.isActive('code') },
  {
    id: 'link',
    group: 'inline',
    title: 'Link (Ctrl+K)',
    text: '🔗',
    icon: 'link',
    run: (e, href = '') => {
      // A link covers the whole link under the cursor, or the selection; with no selection, the address itself becomes the text.
      const c = chain(e).extendMarkRange('link');
      if (!href) return c.unsetLink().run();
      if (e.state.selection.empty && !e.isActive('link')) return c.insertContent({ type: 'text', text: href, marks: [{ type: 'link', attrs: { href } }] }).run();
      return c.setLink({ href }).run();
    },
    active: (e) => e.isActive('link'),
  },
  { id: 'bullet', group: 'block', title: 'Bulleted list', text: '•', icon: 'list', run: (e) => chain(e).toggleBulletList().run(), active: (e) => e.isActive('bulletList') },
  { id: 'number', group: 'block', title: 'Numbered list', text: '1.', icon: 'listOrdered', run: (e) => chain(e).toggleOrderedList().run(), active: (e) => e.isActive('orderedList') },
  { id: 'task', group: 'block', title: 'Checklist', text: '☐', icon: 'checklist', run: (e) => chain(e).toggleTaskList().run(), active: (e) => e.isActive('taskList') },
  { id: 'quote', group: 'block', title: 'Quote', text: '❝', icon: 'quote', run: (e) => chain(e).toggleBlockquote().run(), active: (e) => e.isActive('blockquote') },
  { id: 'codeblock', group: 'block', title: 'Code block', text: '{ }', run: (e) => chain(e).toggleCodeBlock().run(), active: (e) => e.isActive('codeBlock') },
  { id: 'table', group: 'insert', title: 'Table', text: '▦', icon: 'table', run: (e) => chain(e).insertTable({ rows: 3, cols: 2, withHeaderRow: true }).run() },
  { id: 'rule', group: 'insert', title: 'Horizontal line', text: '―', icon: 'rule', run: (e) => chain(e).setHorizontalRule().run() },
  { id: 'add-row', group: 'table', title: 'Add a row', text: '+ ▤', icon: 'rowAdd', run: (e) => chain(e).addRowAfter().run() },
  { id: 'add-column', group: 'table', title: 'Add a column', text: '+ ▥', icon: 'columnAdd', run: (e) => chain(e).addColumnAfter().run() },
  { id: 'delete-row', group: 'table', title: 'Delete the row', text: '− ▤', icon: 'rowDelete', run: (e) => chain(e).deleteRow().run() },
  { id: 'delete-column', group: 'table', title: 'Delete the column', text: '− ▥', icon: 'columnDelete', run: (e) => chain(e).deleteColumn().run() },
  { id: 'delete-table', group: 'table', title: 'Delete the table', text: '✕ ▦', icon: 'trash', run: (e) => chain(e).deleteTable().run() },
];

/** The command `id`. */
export function command(id: CommandId): Command {
  return COMMANDS.find((c) => c.id === id)!;
}

/** Which commands are on, and which cannot run, at the editor's selection: what the toolbar shows. */
export function toolbarState(editor: Editor): { active: CommandId[]; disabled: CommandId[]; inTable: boolean; link: string } {
  const active = COMMANDS.filter((c) => c.active?.(editor)).map((c) => c.id);
  const can = editor.can();
  const disabled: CommandId[] = [];
  if (!can.undo()) disabled.push('undo');
  if (!can.redo()) disabled.push('redo');
  // Inside a code block marks and other blocks do not apply.
  if (editor.isActive('codeBlock')) disabled.push('bold', 'italic', 'strike', 'code', 'link', 'table');
  const inTable = editor.isActive('table');
  if (inTable) disabled.push('table');
  const link = (editor.getAttributes('link').href as string | undefined) ?? '';
  return { active, disabled, inTable, link };
}
