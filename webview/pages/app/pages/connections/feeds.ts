/**
 * Ligações → Web search: the RSS and Atom feeds the assistant reads with `feeds_read` (R8.13),
 * with OPML import and export. A feed is fetched when it is added and when the assistant reads
 * it; never in the background.
 */
import { clear, h } from '../../ui/h';
import { icon } from '../../ui/icons';
import { toast } from '../../ui/overlay';
import { button, card, switchInput } from '../../ui/ui';
import { call, invoke } from '../../core/call';
import { showAdvanced } from '../../core/prefs';
import { saveFile } from '../../core/files';
import { plural } from '../../core/plural';

interface Subscription {
  url: string;
  title: string;
}

interface FeedSettings {
  feeds: Subscription[];
  markOnRead: boolean;
}

/** Opens the system file picker for an OPML file; null when the person cancels. */
function pickOpml(): Promise<File | null> {
  return new Promise((resolve) => {
    const input = h('input', { type: 'file', accept: '.opml,.xml,text/x-opml,text/xml,application/xml', class: 'hidden' });
    // WebKitGTK only reports the choice for an input that is in the document.
    document.body.append(input);
    input.addEventListener('change', () => {
      input.remove();
      resolve(input.files?.[0] ?? null);
    });
    input.addEventListener('cancel', () => {
      input.remove();
      resolve(null);
    });
    input.click();
  });
}

/** The feed subscriptions: add by address, remove, import and export OPML. */
export async function feedsCard(): Promise<HTMLElement> {
  let settings = await invoke<FeedSettings>('chat_feeds').catch(() => ({ feeds: [], markOnRead: false }));
  const list = h('div', { class: 'hook-list' });
  const render = () => {
    clear(
      list,
      settings.feeds.length
        ? settings.feeds.map((f) =>
            h(
              'div',
              { class: 'hook-row' },
              icon('globe', 16),
              h('div', { class: 'hook-text' }, h('strong', {}, f.title), h('code', {}, f.url)),
              h(
                'button',
                {
                  class: 'icon-btn small',
                  title: 'Remove',
                  on: {
                    click: async () => {
                      try {
                        settings = await call<FeedSettings>('chat_remove_feed', { url: f.url });
                        render();
                      } catch {
                        // Already shown.
                      }
                    },
                  },
                },
                icon('trash', 15)
              )
            )
          )
        : h('p', { class: 'muted small' }, 'None yet.')
    );
  };
  const address = h('input', { class: 'input', dir: 'ltr', placeholder: 'Feed address, e.g. https://github.com/owner/project/releases.atom' });
  const add = button({
    variant: 'secondary',
    icon: 'plus',
    label: 'Add',
    onClick: async () => {
      const url = address.value.trim();
      if (!url) return toast('Paste a feed address.', 'error');
      add.disabled = true;
      try {
        settings = await call<FeedSettings>('chat_add_feed', { url });
        address.value = '';
        render();
      } catch {
        // Already shown.
      } finally {
        add.disabled = false;
      }
    },
  });
  const importButton = button({
    variant: 'subtle',
    size: 'sm',
    label: 'Import OPML…',
    onClick: async () => {
      const file = await pickOpml();
      if (!file) return;
      try {
        const result = await call<{ added: number; settings: FeedSettings }>('chat_import_opml', { text: await file.text() });
        settings = result.settings;
        render();
        toast(plural(result.added, { one: 'Added 1 feed.', other: 'Added {0} feeds.' }));
      } catch {
        // Already shown.
      }
    },
  });
  const exportButton = button({
    variant: 'subtle',
    size: 'sm',
    label: 'Export OPML…',
    onClick: async () => {
      try {
        const text = await call<string>('chat_export_opml');
        await saveFile('cortex-feeds.opml', new Blob([text], { type: 'text/x-opml' }));
      } catch {
        // Already shown.
      }
    },
  });
  const markOnRead = showAdvanced.get()
    ? h(
        'label',
        { class: 'row-inline', title: 'Off: items are marked read only when you ask the assistant to.' },
        switchInput(settings.markOnRead, async (on) => {
          try {
            settings = await call<FeedSettings>('chat_set_feed_options', { markOnRead: on });
          } catch {
            // Already shown.
          }
        }),
        h('span', {}, 'Mark items read once the assistant has read them')
      )
    : null;
  render();
  return card(
    h('h3', {}, 'Feeds'),
    h('p', { class: 'muted' }, 'RSS and Atom feeds the assistant can read and summarise for you, in a chat or a routine. A feed is fetched only when you add it and when the assistant reads it.'),
    list,
    h('div', { class: 'row-inline' }, address, add),
    h('div', { class: 'card-actions' }, importButton, exportButton),
    markOnRead
  );
}
