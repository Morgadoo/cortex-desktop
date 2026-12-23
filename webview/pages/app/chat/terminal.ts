/** The Terminal panel of a coding session: background commands with live output. */
import { clear, h } from '../ui/h';
import { translate } from '../core/i18n';
import { icon } from '../ui/icons';
import { modal } from '../ui/overlay';
import { button, emptyState, iconButton, modalHeader } from '../ui/ui';
import { localSite } from './devsite';
import { call, invoke, reported, shown } from '../core/call';
import { loadEnvironment, portsText } from './task-environment';

interface CommandView {
  id: string;
  command: string;
  startedAt: string;
  status: 'running' | 'exited' | 'stopped';
  exitCode: number | null;
  output: string;
}

export const terminalApi = {
  list: (conversationId: string) => invoke<CommandView[]>('chat_terminal_list', { conversationId }),
  start: (conversationId: string, command: string) => invoke<string>('chat_terminal_start', { conversationId, command }),
  stop: (id: string) => invoke<void>('chat_terminal_stop', { id }),
  clear: (conversationId: string) => invoke<void>('chat_terminal_clear', { conversationId }),
};

export function openTerminal(conversationId: string, folder: string) {
  void modal((close) => {
    const list = h('div', { class: 'term-list' });
    const input = h('input', { class: 'input mono', placeholder: 'npm run dev, cargo watch -x test, python -m http.server…' });
    let selected: string | null = null;
    let timer = 0;
    const outputs = new Map<string, HTMLPreElement>();
    const render = async () => {
      const commands = await terminalApi.list(conversationId).catch(() => []);
      if (!document.body.contains(list)) return void clearInterval(timer);
      if (!commands.length) {
        clear(list, emptyState('terminal', 'Nothing running', 'Start a dev server, a watcher or a long test run. The assistant can start them too, and read their output.'));
        return;
      }
      if (!selected || !commands.some((c) => c.id === selected)) selected = commands[0]!.id;
      clear(
        list,
        commands.map((c) => {
          const status = h('span', { class: `term-status ${c.status}` }, c.status === 'running' ? 'Running' : c.status === 'stopped' ? 'Was stopped' : `Exit code ${c.exitCode ?? '?'}`);
          const stop =
            c.status === 'running'
              ? iconButton({
                  icon: 'stop',
                  title: 'Stop',
                  size: 'sm',
                  onClick: async (e) => {
                    e.stopPropagation();
                    await reported(terminalApi.stop(c.id)).catch(shown);
                    void render();
                  },
                })
              : null;
          const pre = outputs.get(c.id) ?? h('pre', { class: 'term-output' });
          outputs.set(c.id, pre);
          const atBottom = pre.scrollHeight - pre.scrollTop - pre.clientHeight < 30;
          pre.textContent = c.output || (translate('(no output yet)') ?? '(no output yet)');
          if (atBottom) pre.scrollTop = pre.scrollHeight;
          const open = c.id === selected;
          // A dev server's address in the output (Open WebUI's site preview): open it beside the chat.
          const site = c.status === 'running' ? localSite(c.output) : null;
          const preview = site
            ? iconButton({
                icon: 'globe',
                title: `Preview ${site}`,
                size: 'sm',
                onClick: (e) => {
                  e.stopPropagation();
                  void call('chat_open_preview', { url: site }).catch(shown);
                },
              })
            : null;
          return h(
            'section',
            { class: `term-item${open ? ' open' : ''}` },
            h(
              'button',
              {
                class: 'term-head',
                on: {
                  click: () => {
                    selected = open ? null : c.id;
                    void render();
                  },
                },
              },
              icon('terminal', 15),
              h('code', {}, c.command),
              h('span', { class: 'spacer' }),
              preview,
              status,
              stop
            ),
            open ? pre : null
          );
        })
      );
    };
    const run = async () => {
      const command = input.value.trim();
      if (!command) return;
      try {
        selected = await reported(terminalApi.start(conversationId, command));
        input.value = '';
        void render();
      } catch {
        // Already shown.
      }
    };
    input.addEventListener('keydown', (e) => {
      if (e.key === 'Enter') void run();
    });
    timer = window.setInterval(() => void render(), 1000);
    void render();
    // A code task's ports, which its commands get as PORT and CORTEX_PORT_<NAME>.
    const ports = h('code', { class: 'muted term-ports no-translate' });
    void loadEnvironment(conversationId).then((v) => {
      if (v?.variables.length) ports.textContent = portsText(v);
    });
    const clearDone = button({
      variant: 'subtle',
      size: 'sm',
      label: 'Clear finished',
      onClick: async () => {
        await terminalApi.clear(conversationId);
        void render();
      },
    });
    return h(
      'div',
      { class: 'term-modal' },
      modalHeader(
        h('div', { class: 'modal-title' }, h('h2', {}, 'Terminal'), h('span', { class: 'muted' }, folder), ports),
        () => {
          clearInterval(timer);
          close();
        },
        { actions: [clearDone] }
      ),
      h('div', { class: 'term-run' }, h('span', { class: 'term-prompt' }, '$'), input, button({ variant: 'primary', size: 'sm', label: 'Run in background', onClick: () => void run() })),
      list
    );
  }, true);
}
