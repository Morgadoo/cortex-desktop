/**
 * Versions of what Cortex keeps for you, all in the artifact store (R8.9): agents, workflows and
 * tools in their editors ("Load" puts a version into the open editor, and saving it keeps the one
 * it replaces), and the Biblioteca's memories and pages ("Restore" brings one back in place).
 */

import { clear, h } from '../ui/h';
import { translate } from '../core/i18n';
import { icon } from '../ui/icons';
import { modal, toast } from '../ui/overlay';
import { modalHeader } from '../ui/ui';
import { call, invoke } from '../core/call';
import { showAdvanced } from '../core/prefs';
import { dateTime } from '../core/locale';

type Kind = 'agents' | 'workflows' | 'tools';
interface Version {
  id: string;
  /** When it was saved (RFC 3339). */
  at: string;
  value: Record<string, unknown>;
}

/** When a version was saved, as a local date and time. */
function when(at: string): string {
  const d = new Date(at);
  return Number.isNaN(d.getTime()) ? at : dateTime(d);
}

/** The fields worth reading in a version, as text. */
function preview(value: Record<string, unknown>): string {
  const parts: string[] = [];
  for (const key of ['name', 'description', 'instructions', 'steps', 'starters', 'code']) {
    const v = value[key];
    if (typeof v === 'string' && v.trim()) parts.push(`${key}: ${v.trim()}`);
    if (Array.isArray(v) && v.length) parts.push(`${key}:\n${v.map((x) => `  • ${String(x)}`).join('\n')}`);
  }
  return parts.join('\n\n');
}

/** "Show changes": what changed from a version to the next one (or to the item as it is now). */
function changesButton(kind: string, id: string, version: string): HTMLElement {
  return h(
    'button',
    {
      class: 'btn btn-ghost btn-sm',
      on: {
        click: async () => {
          try {
            const diff = await call<string>('chat_version_diff', { kind, id, version, current: null });
            void modal((close) =>
              h('div', { class: 'dialog-small wide' }, modalHeader('What changed after this version', close, { flush: true }), h('pre', { class: 'version-body' }, diff || (translate('Nothing changed.') ?? 'Nothing changed.')))
            );
          } catch {
            // Already shown.
          }
        },
      },
    },
    'Show changes'
  );
}

/** The dialog listing an item's versions; `row` draws each one. */
function versionsDialog(kind: string, id: string, empty: string, row: (v: Version, close: () => void) => HTMLElement): void {
  void modal((close) => {
    const list = h('div', { class: 'version-list' }, h('p', { class: 'muted' }, 'Loading…'));
    void invoke<Version[]>('chat_versions', { kind, id })
      .then((versions) => clear(list, versions.length ? versions.map((v) => row(v, close)) : h('p', { class: 'muted' }, empty)))
      .catch((e) => clear(list, h('p', { class: 'error-text' }, String(e))));
    return h('div', { class: 'dialog-small wide' }, modalHeader('Earlier versions', close, { flush: true }), list);
  });
}

/** A Versions button for an editor; `load` fills the editor with the chosen version. */
export function historyButton(kind: Kind, id: string, load: (value: Record<string, unknown>) => void, extra?: { label: string; run: (value: Record<string, unknown>) => void }): HTMLElement {
  const button = h('button', { class: 'btn btn-ghost btn-sm', title: 'Earlier versions, kept each time you save a change' }, icon('clock', 14), 'Versions');
  button.addEventListener('click', () =>
    versionsDialog(kind, id, 'Save a change to keep a copy of this version.', (v, close) =>
      h(
        'details',
        { class: 'version' },
        h('summary', {}, icon('clock', 14), h('span', { class: 'grow' }, `Saved ${when(v.at)}`)),
        h('pre', { class: 'version-body' }, preview(v.value) || JSON.stringify(v.value, null, 2)),
        h(
          'div',
          { class: 'dialog-actions' },
          extra
            ? h(
                'button',
                {
                  class: 'btn btn-ghost btn-sm',
                  on: {
                    click: () => {
                      extra.run(v.value);
                      close();
                    },
                  },
                },
                extra.label
              )
            : null,
          changesButton(kind, id, v.id),
          h(
            'button',
            {
              class: 'btn btn-secondary btn-sm',
              on: {
                click: () => {
                  load(v.value);
                  close();
                  toast('Loaded into the editor. Save to bring it back; the current version is kept.');
                },
              },
            },
            'Load this version'
          )
        )
      )
    )
  );
  return button;
}

/**
 * A Versions button that restores in place: for what has no editor to load into (the memory list,
 * knowledge pages, instructions, a notebook). `target()` is read when it is clicked; `restored` runs
 * after a version comes back. The version it replaces is kept, so a restore can be undone too.
 * Each row is a date and "Restore"; the content and "Show changes" only with advanced options.
 */
export function restoreButton(target: () => { kind: 'memories' | 'knowledge' | 'instructions' | 'notebooks'; id: string }, restored: () => void): HTMLElement {
  const button = h('button', { class: 'btn btn-secondary', title: 'Earlier versions, kept each time something changes' }, icon('clock', 14), 'Versions');
  button.addEventListener('click', () => {
    const { kind, id } = target();
    const advanced = showAdvanced.get();
    versionsDialog(kind, id, 'Your first change will save a copy of this version.', (v, close) => {
      const restore = h(
        'button',
        {
          class: 'btn btn-secondary btn-sm',
          on: {
            click: async () => {
              try {
                await call('chat_restore_version', { kind, id, version: v.id });
                restored();
                close();
                toast('Restored. The version it replaced is kept.');
              } catch {
                // Already shown.
              }
            },
          },
        },
        'Restore'
      );
      const date = h('span', { class: 'grow' }, `Saved ${when(v.at)}`);
      if (!advanced) return h('div', { class: 'version version-row' }, icon('clock', 14), date, restore);
      return h(
        'details',
        { class: 'version' },
        h('summary', {}, icon('clock', 14), date),
        h('pre', { class: 'version-body' }, JSON.stringify(v.value, null, 2)),
        h('div', { class: 'dialog-actions' }, changesButton(kind, id, v.id), restore)
      );
    });
  });
  return button;
}
