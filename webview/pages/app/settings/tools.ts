/** Settings → Developer: hooks (the user's commands at points of a reply) and the user's own script tools. */
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { failureCard } from '../ui/failure';
import { confirmDialog, modal, toast } from '../ui/overlay';
import { historyButton } from '../canvas/versions';
import { badge, button, card, modalHeader, switchInput } from '../ui/ui';
import { call, invoke } from '../core/call';
import { sentence } from '../core/i18n';
import { PROVIDER_SAVE_MESSAGE } from '../core/provider-save';
import { reviewWaitingTool, type WaitingTool, whyItWaits } from './waiting-tools';

interface HookDef {
  event: 'before_tool' | 'after_tool' | 'turn_end' | 'before_send' | 'after_answer';
  matcher: string;
  command: string;
  enabled: boolean;
  /** The plugin it came with. */
  source?: string;
  /** For message and answer hooks: refuse the text when the hook fails, rather than skip it. */
  stopOnFailure?: boolean;
}

const HOOK_EVENTS: [HookDef['event'], string][] = [
  ['before_tool', 'Before a tool call'],
  ['after_tool', 'After a tool call'],
  ['turn_end', 'When a reply finishes'],
  ['before_send', 'Before a message is sent'],
  ['after_answer', 'Before an answer is kept'],
];

/** Events whose hooks see a text (the message or the answer) and print what it becomes. */
const TEXT_EVENTS: readonly HookDef['event'][] = ['before_send', 'after_answer'];
/** Events with no tool to match. */
const NO_MATCHER: readonly HookDef['event'][] = ['turn_end', ...TEXT_EVENTS];

/**
 * Hooks (Vibe's and Claude Code's): commands of your own at points of a reply. A before-call hook
 * that exits with code 2 blocks the call and tells the model why. Message and answer hooks do what
 * Functions' filters did (R8.3): they print the new text, nothing, or refuse it.
 */
export async function hooksCard(): Promise<HTMLElement> {
  let hooks = await invoke<HookDef[]>('chat_get_hooks').catch(() => [] as HookDef[]);
  const list = h('div', { class: 'hook-list' });
  const save = async () => {
    try {
      await call('chat_save_hooks', { hooks });
    } catch {
      // Already shown.
    }
  };
  const render = () => {
    clear(
      list,
      hooks.length
        ? hooks.map((hook, i) => {
            const toggle = switchInput(hook.enabled, (v) => {
              hook.enabled = v;
              void save();
            });
            const remove = h(
              'button',
              {
                class: 'icon-btn small',
                title: 'Remove',
                on: {
                  click: () => {
                    hooks.splice(i, 1);
                    void save();
                    render();
                  },
                },
              },
              icon('trash', 15)
            );
            return h(
              'div',
              { class: 'hook-row' },
              h(
                'div',
                { class: 'hook-text' },
                h(
                  'strong',
                  {},
                  HOOK_EVENTS.find(([e]) => e === hook.event)?.[1] ?? hook.event,
                  hook.matcher && !NO_MATCHER.includes(hook.event) ? h('small', { class: 'muted' }, ` · ${hook.matcher}`) : null,
                  hook.stopOnFailure && TEXT_EVENTS.includes(hook.event) ? h('small', { class: 'muted' }, ' · Stops if it fails') : null,
                  hook.source ? h('span', { class: 'badge', title: 'Came with this plugin; importing it again replaces these hooks' }, hook.source) : null
                ),
                h('code', {}, hook.command)
              ),
              toggle,
              remove
            );
          })
        : h('p', { class: 'muted small' }, 'No hooks yet.')
    );
  };
  const event = h(
    'select',
    { class: 'input select-sm' },
    HOOK_EVENTS.map(([value, label]) => h('option', { value }, label))
  );
  const matcher = h('input', { class: 'input', placeholder: 'Tools (empty for all), e.g. run_code, mcp-github' });
  const command = h('input', { class: 'input mono', placeholder: 'Command, e.g. ./check.sh (the event comes as JSON on its input)' });
  // Owner's rule: a failing privacy hook may have to stop the text; skipping it stays the default.
  const onFailure = h('select', { class: 'input select-sm', title: 'If it fails', 'aria-label': 'If it fails', hidden: true }, h('option', { value: 'skip' }, 'If it fails: send anyway'), h('option', { value: 'stop' }, 'If it fails: stop'));
  event.addEventListener('change', () => {
    const kind = event.value as HookDef['event'];
    matcher.disabled = NO_MATCHER.includes(kind);
    onFailure.hidden = !TEXT_EVENTS.includes(kind);
  });
  const add = button({
    variant: 'secondary',
    icon: 'plus',
    label: 'Add hook',
    onClick: () => {
      if (!command.value.trim()) return toast('Write the command to run.', 'error');
      const kind = event.value as HookDef['event'];
      hooks = [
        ...hooks,
        {
          event: kind,
          matcher: NO_MATCHER.includes(kind) ? '' : matcher.value.trim(),
          command: command.value.trim(),
          enabled: true,
          stopOnFailure: TEXT_EVENTS.includes(kind) && onFailure.value === 'stop',
        },
      ];
      command.value = '';
      matcher.value = '';
      void save();
      render();
    },
  });
  render();
  return card(
    h('h3', {}, 'Hooks'),
    h(
      'p',
      { class: 'muted' },
      'Your own commands at points of a reply: to check or log tool calls, format code after edits, or notify you when a reply is done. They get the event as JSON on their input and run on this computer, in the chat’s folder. A before-call hook that exits with code 2 blocks the call, and what it printed tells the assistant why; what an after-call hook prints is added to the result.'
    ),
    h('p', { class: 'muted' }, 'A hook is never isolated. If its command runs a file of a project, the assistant can change that file.'),
    h(
      'p',
      { class: 'muted' },
      'A message or answer hook gets the text in the event’s "text" and prints what it becomes: print nothing to keep it, or exit with code 2 (or print {"block": "why"}) to refuse it. Use one to take personal data out of messages or to check answers.'
    ),
    list,
    h('div', { class: 'hook-add' }, event, matcher, onFailure, command, add)
  );
}

interface ScriptToolView {
  name: string;
  description: string;
  parameters: unknown;
  script: string;
  status: 'candidate' | 'active';
  /** Written by the assistant in a chat. */
  fromChat: boolean;
  hosts: string[];
  uncheckedTest: boolean;
  /** Approved before, and off until the person approves it again. */
  waits: WaitingTool | null;
}

const SAMPLE_SCRIPT = `function main(args) {
  return Math.round(args.km * 62.1371) / 100;
}`;

/**
 * Your tools: script tools (R8.3), the assistant's and your own. A tool you write here is tested
 * once with no access and, when the test runs, turned on: you saw the script, so saving approves it.
 */
export async function scriptToolsCard(): Promise<HTMLElement> {
  const list = h('div', {});
  const render = (tools: ScriptToolView[]) =>
    clear(
      list,
      tools.length
        ? tools.map((t) =>
            h(
              'div',
              { class: 'setting-row' },
              h(
                'div',
                {},
                h('strong', {}, t.name),
                t.status === 'candidate' ? h('span', { class: 'badge', title: 'Its test did not run, so it is not offered' }, 'Off') : null,
                t.waits ? badge('Waiting for approval', 'warning') : null,
                t.uncheckedTest ? badge('Test not checked', 'warning') : null,
                t.fromChat ? h('span', { class: 'badge' }, 'From a chat') : null,
                h('small', { class: 'muted' }, ` ${t.description}`),
                t.waits ? h('p', { class: 'hint' }, whyItWaits(t.waits)) : null,
                t.uncheckedTest ? h('p', { class: 'hint' }, UNCHECKED) : null
              ),
              h(
                'div',
                { class: 'row-actions' },
                t.waits ? h('button', { class: 'link-btn', on: { click: () => void reviewWaitingTool(t, t.waits!, refresh) } }, 'Review') : null,
                h('button', { class: 'link-btn', on: { click: () => void editTool(t, refresh) } }, 'Edit'),
                h(
                  'button',
                  {
                    class: 'link-btn',
                    on: {
                      click: async () => {
                        if (await confirmDialog('Retire tool?', `“${t.name}” will no longer be offered to the assistant.`, 'Retire')) {
                          await call('chat_retire_script_tool', { name: t.name }).catch(() => undefined);
                          await refresh();
                        }
                      },
                    },
                  },
                  'Retire'
                )
              )
            )
          )
        : h('p', { class: 'muted' }, 'No tools yet.')
    );
  const refresh = async () => render(await invoke<ScriptToolView[]>('chat_script_tools').catch(() => [] as ScriptToolView[]));
  await refresh();
  const add = h('button', { class: 'btn btn-primary' }, icon('plus', 15), 'New tool');
  add.addEventListener('click', () => void editTool(null, refresh));
  return card(
    h('h3', {}, 'Your tools'),
    h(
      'p',
      { class: 'muted' },
      'Tools written in JavaScript, by you or by the assistant: `function main(args)` gets arguments that match the input schema and returns the result. They run in a sandbox that reaches only the network hosts you list, and each call follows the approval mode. For Python, Bash or programs on this computer, add an MCP server in Connections.'
    ),
    list,
    h('div', { class: 'card-actions' }, add)
  );
}

const replacesTest = (gives: string) => {
  const code = (text: string) => h('code', { class: 'no-translate', dir: 'ltr' }, text);
  const now = gives.split('\n').map((line) => {
    const parts = /^(.*) gave (.*) instead of (.*)$/.exec(line)?.slice(1); // As `failing_checks` says it.
    return parts ? sentence('With {0}, it now gives {1} instead of {2}.', ...parts.map(code)) : [code(line)];
  });
  const why = 'The tool no longer gives the result of an earlier test. Cortex cannot check that nobody changed that test outside Cortex, so it does not rely on it.';
  const choice = 'If you changed the result on purpose, replace the test. If not, keep it and correct the script.';
  return confirmDialog('Replace the earlier test?', [why, ...now, choice], 'Replace the test', false, 'Keep the test');
};

const UNCHECKED = 'Cortex kept an earlier test of this tool, but cannot check that nobody changed it outside Cortex. It does not rely on that test, and asks you before it replaces it.';
const NOT_ON = { what: 'The tool was not turned on', next: 'It is saved, and stays off until it gives that result.' };

function editTool(existing: ScriptToolView | null, onSaved: () => Promise<void>): Promise<void> {
  return modal((close) => {
    const name = h('input', { class: 'input', dir: 'auto', value: existing?.name ?? '', placeholder: 'convert_units', disabled: Boolean(existing) });
    const description = h('input', { class: 'input', dir: 'auto', value: existing?.description ?? '', placeholder: 'What it does and when to use it' });
    const schema = h('textarea', { class: 'input textarea mono', dir: 'ltr', rows: 6 });
    schema.value = JSON.stringify(existing?.parameters ?? { type: 'object', properties: { km: { type: 'number', description: 'Distance in kilometres' } }, required: ['km'] }, null, 2);
    const script = h('textarea', { class: 'input textarea mono', dir: 'ltr', rows: 8 });
    script.value = existing?.script ?? SAMPLE_SCRIPT;
    const hosts = h('input', { class: 'input mono', value: existing?.hosts.join(', ') ?? '', placeholder: 'api.example.com (empty: no network)' });
    const sample = h('input', { class: 'input mono', value: '{"km": 10}' });
    const output = h('pre', { class: 'run-output' });
    const error = h('p', { class: 'error-text' });
    let refused: HTMLElement | null = null;
    const save = async (replace: string | null = null) => {
      let parameters: unknown;
      let testArgs: unknown;
      try {
        parameters = JSON.parse(schema.value);
      } catch {
        error.textContent = 'The input schema is not valid JSON.';
        return;
      }
      try {
        testArgs = JSON.parse(sample.value || '{}');
      } catch {
        error.textContent = 'The test input is not valid JSON.';
        return;
      }
      const tool = {
        name: name.value.trim(),
        description: description.value.trim(),
        parameters,
        script: script.value,
        testArgs,
        replace,
        hosts: hosts.value
          .split(',')
          .map((x) => x.trim())
          .filter(Boolean),
      };
      refused?.remove();
      output.replaceChildren(h('span', { class: 'app-text' }, 'Testing…'));
      sample.after(output);
      try {
        const tested = await invoke<{ on?: string; asks?: string }>('chat_write_script_tool', { tool });
        if (tested.asks) {
          if (await replacesTest(tested.asks)) return void save(tested.asks);
          throw new Error(NOT_ON.next);
        }
        output.textContent = tested.on ?? '';
        error.textContent = '';
        await onSaved();
        toast('Saved and turned on.');
        close();
      } catch (e) {
        refused = failureCard(NOT_ON, String(e).includes('encrypted and locked') ? PROVIDER_SAVE_MESSAGE['keychain-unavailable'] : e);
        output.replaceWith(refused);
        refused.scrollIntoView({ block: 'nearest' });
        await onSaved();
      }
    };
    return h(
      'div',
      { class: 'dialog-small wide' },
      modalHeader(existing ? `Edit ${existing.name}` : 'New tool', close, { flush: true }),
      h('label', { class: 'field-label' }, 'Name'),
      name,
      h('label', { class: 'field-label' }, 'Description'),
      description,
      h('label', { class: 'field-label' }, 'Input schema (JSON)'),
      schema,
      h('label', { class: 'field-label' }, 'Script — `function main(args)` returns the result'),
      script,
      h('label', { class: 'field-label' }, 'Network hosts it may reach, separated by commas'),
      hosts,
      h('label', { class: 'field-label' }, 'Test input'),
      sample,
      error,
      h(
        'div',
        { class: 'dialog-actions' },
        existing
          ? historyButton('tools', `script-${existing.name}`, (v) => {
              description.value = typeof v.description === 'string' ? v.description : '';
              schema.value = JSON.stringify(v.parameters ?? {}, null, 2);
              script.value = typeof v.script === 'string' ? v.script : '';
            })
          : null,
        h('span', { class: 'spacer' }),
        h('button', { class: 'btn btn-secondary', on: { click: close } }, 'Cancel'),
        h('button', { class: 'btn btn-primary', on: { click: () => void save() } }, icon('play', 14), 'Test and save')
      )
    );
  });
}
