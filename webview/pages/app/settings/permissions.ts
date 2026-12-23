/** Settings cards on what the assistant may reach (files, the computer, secrets) and the tools it may run. */
import { api, type AppSettings, type ConnectorManifest } from '../core/api';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { confirmDialog, modal, toast } from '../ui/overlay';
import { changed, state } from '../core/state';
import { button, card, modalHeader, switchInput } from '../ui/ui';
import { plural } from '../core/plural';
import { hooksCard, scriptToolsCard } from './tools';
import { taskTurnLimitsRow } from './task-limits';
import { row } from './row';
import { agentNeedsLocalModel, approveFromActivity, approveOutsideRuns, showAdvanced, showOutsideRuns } from '../core/prefs';
import { call, invoke, reported, shown } from '../core/call';
import type { CardContext, Cards } from './card';
import type { Classification, ShellNetwork, ShellPrograms, TaskBackground, TaskSettings, WithoutIsolation } from '../core/generated/ipc';
import { CLASSIFICATION_LABEL, CLASSIFICATIONS } from '../canvas/classification';

/** Computer use: the assistant may see the screen and use the mouse and keyboard. */
/**
 * The agent workbench (workbench.rs): code from the assistant and agents runs in a container with
 * Python, Node.js, media tools and Blender, seeing only its workspace and the agent's own home.
 */
export async function workbenchCard(): Promise<HTMLElement> {
  type Status = { state: 'unavailable'; reason: string } | { state: 'missing' } | { state: 'building' } | { state: 'ready'; gpu: boolean } | { state: 'failed'; error: string };
  type Info = { enabled: boolean; image: string; status: Status };
  const info = await invoke<Info>('chat_workbench_status');
  const codeRunsAllowed = await invoke<boolean>('chat_code_runs_allowed').catch(() => false);
  const status = h('div', { class: 'workbench-status' });
  const actions = h('div', { class: 'card-actions start' });
  const render = () => {
    const s = info.status;
    const line =
      s.state === 'unavailable'
        ? `Not available here: ${s.reason} Code runs in the basic sandbox.`
        : s.state === 'missing'
          ? 'Not built yet. Building downloads Fedora and the tools (about 2 GB) and takes several minutes; until then code runs in the basic sandbox.'
          : s.state === 'building'
            ? 'Building… this takes several minutes. You can keep working.'
            : s.state === 'ready'
              ? s.gpu
                ? 'Ready. Runs can use the NVIDIA GPU.'
                : 'Ready. Runs use the CPU: the GPU is not reachable from containers (the host needs a current NVIDIA CDI spec).'
              : 'The build failed.';
    clear(status, h('p', { class: s.state === 'failed' ? 'error-text' : 'muted' }, line), s.state === 'failed' ? h('pre', { class: 'mono workbench-log' }, s.error) : null);
    const canBuild = s.state === 'missing' || s.state === 'failed';
    clear(
      actions,
      canBuild || s.state === 'building'
        ? button({
            variant: 'secondary',
            icon: 'download',
            label: s.state === 'building' ? 'Building…' : 'Build the workbench',
            disabled: s.state === 'building',
            onClick: async () => {
              info.status = { state: 'building' };
              render();
              try {
                info.status = await invoke<Status>('chat_workbench_build');
                toast(info.status.state === 'ready' ? 'The agent workbench is ready.' : 'The workbench could not be built.', info.status.state === 'ready' ? 'info' : 'error');
              } catch (e) {
                info.status = { state: 'failed', error: String(e) };
              }
              render();
            },
          })
        : null
    );
  };
  render();
  return card(
    h('h3', {}, 'Agent workbench'),
    h(
      'p',
      { class: 'muted' },
      'Code from the assistant and your agents runs in a container of its own: Python with its data libraries, Node.js, ffmpeg, ImageMagick and Blender for 3D. It sees only the chat’s own folder and the agent’s own home, never your files; the network is on only for agents you allow. Needs Podman.'
    ),
    row(
      'Run code in the workbench',
      'When it is built. Off, code runs in the basic sandbox with this computer’s programs.',
      switchInput(info.enabled, (v) => {
        info.enabled = v;
        void call('chat_workbench_set_enabled', { enabled: v })
          .then(() => toast(v ? 'Code runs in the workbench.' : 'Code runs in the basic sandbox.'))
          .catch(shown);
      })
    ),
    row(
      'Run code without asking',
      'In the Ask and Accept edits modes, code from the assistant runs in the sandbox without asking first, as after “Always allow” on a run. Code that would run outside a sandbox always asks.',
      switchInput(codeRunsAllowed, (v) => {
        void call('chat_set_code_runs_allowed', { allowed: v })
          .then(() => toast(v ? 'Code runs without asking.' : 'Code asks before it runs.'))
          .catch(shown);
      })
    ),
    status,
    actions
  );
}

export async function computerCard(): Promise<HTMLElement> {
  type Settings = { enabled: boolean; blockedApps: string[]; onlyApps: string[]; reviewPause?: number | null };
  let current = await invoke<Settings>('chat_computer_settings');
  const save = (next: Partial<Settings>, said: string) => {
    current = { ...current, ...next };
    void call('chat_save_computer_settings', { settings: current })
      .then(() => toast(said))
      .catch(shown);
  };
  const lines = (s: string) =>
    s
      .split('\n')
      .map((l) => l.trim())
      .filter(Boolean);
  const blocked = h('textarea', { class: 'input textarea short', rows: 3, placeholder: 'One per line, e.g.\nBank\n1Password\nKeePassXC' });
  blocked.value = (current.blockedApps ?? []).join('\n');
  blocked.addEventListener('change', () => save({ blockedApps: lines(blocked.value) }, 'Saved.'));
  const only = h('textarea', { class: 'input textarea short', rows: 3, placeholder: 'Empty: any app not blocked. One per line, e.g.\nGIMP\nLibreOffice Calc' });
  only.value = (current.onlyApps ?? []).join('\n');
  only.addEventListener('change', () => save({ onlyApps: lines(only.value) }, 'Saved.'));
  return card(
    h('h3', {}, 'Computer use'),
    row(
      'Allow computer use',
      'Lets the assistant take screenshots and click, type and scroll on this computer. Screenshots are sent to your model. Each action follows the composer’s mode: Ask confirms every click, Auto checks each one against your request. Needs xdotool and ImageMagick on Linux, or cliclick on macOS.',
      switchInput(current.enabled, (v) => save({ enabled: v }, v ? 'Computer use on.' : 'Computer use off.'))
    ),
    h('label', { class: 'field-label' }, 'Never act in these apps'),
    h('p', { class: 'muted small' }, 'Words matched in the title of the window in front. A click or keystroke there is refused, and the assistant asks you to do that step.'),
    blocked,
    h('label', { class: 'field-label' }, 'Only act in these apps'),
    only,
    showAdvanced.get() ? reviewPauseRow(current.reviewPause ?? REVIEW_DEFAULT, (seconds) => save({ reviewPause: seconds }, 'Saved.')) : null
  );
}

/** The review pause's length by default (the backend's `policy::REVIEW_DEFAULT`). */
const REVIEW_DEFAULT = 4;

/** How long an irreversible action in an agent's machine waits, with "Cancel" (R6.6): 3 to 5 s. */
function reviewPauseRow(seconds: number, onChange: (seconds: number) => void): HTMLElement {
  const now = Math.min(5, Math.max(3, seconds));
  const select = h(
    'select',
    { class: 'input', 'aria-label': 'Pause before irreversible actions' },
    [3, 4, 5].map((n) => h('option', { value: String(n), selected: n === now }, plural(n, { one: '{0} second', other: '{0} seconds' })))
  );
  select.addEventListener('change', () => onChange(Number(select.value)));
  return row('Pause before irreversible actions', 'In an agent’s machine, a send, a submit or a payment waits this long with Cancel, and its target is marked on the screen.', select);
}

/**
 * Tools that run without asking even after a conversation, or a scheduled run, has read outside
 * content (`always_allow_tool`). Everything else asks again at that point, so each one here is a
 * deliberate exception.
 */
async function alwaysAllowedCard(): Promise<HTMLElement> {
  let connectors = await reported(api.connectors()).catch(() => [] as ConnectorManifest[]);
  const list = h('div', { class: 'hook-list' });
  const toolTitle = (c: ConnectorManifest, name: string) => c.tools.find((t) => t.name === name)?.title ?? name;
  const reload = async () => {
    connectors = await reported(api.connectors()).catch(() => connectors);
    render();
  };
  const render = () => {
    const allowed = connectors.flatMap((c) => (c.always_allowed ?? []).map((name) => ({ c, name })));
    clear(
      list,
      allowed.length
        ? allowed.map(({ c, name }) =>
            h(
              'div',
              { class: 'hook-row' },
              icon('shield', 16),
              h('div', { class: 'grow' }, h('strong', {}, toolTitle(c, name)), h('small', { class: 'muted', style: 'display:block' }, c.display_name)),
              h(
                'button',
                {
                  class: 'icon-btn small',
                  title: 'Ask again after outside content',
                  on: {
                    click: async () => {
                      try {
                        // Allowed as before, but asking again once outside content was read.
                        await reported(api.setToolPolicy(c.id, name, 'auto_approve'));
                        await reload();
                      } catch {
                        // Already shown.
                      }
                    },
                  },
                },
                icon('close', 14)
              )
            )
          )
        : h('p', { class: 'muted' }, 'None. Every tool asks again once a chat has read outside content.')
    );
  };
  const add = () =>
    void modal((close) => {
      const choices = connectors.filter((c) => c.enabled).flatMap((c) => c.tools.filter((t) => t.policy !== 'disable' && !(c.always_allowed ?? []).includes(t.name)).map((t) => ({ c, t })));
      const pick = h(
        'select',
        { class: 'input', 'aria-label': 'Tool' },
        choices.map(({ c, t }, i) => h('option', { value: String(i) }, `${c.display_name}: ${t.title ?? t.name}`))
      ) as HTMLSelectElement;
      const error = h('p', { class: 'error-text' });
      const allow = async () => {
        const choice = choices[Number(pick.value)];
        if (!choice) return;
        try {
          await api.alwaysAllowTool(choice.c.id, choice.t.name);
          await reload();
          toast(`${choice.t.title ?? choice.t.name} now runs without asking.`);
          close();
        } catch (e) {
          error.textContent = String(e);
        }
      };
      return h(
        'div',
        { class: 'dialog-small' },
        modalHeader('Always allow a tool', close, { flush: true }),
        h(
          'p',
          { class: 'muted' },
          'Emails, web pages and other outside content can carry hidden instructions. Once a chat has read some, Cortex asks before tools act. An always allowed tool runs without asking even then, and in routines. Choose only tools that cannot send your data anywhere or do lasting harm.'
        ),
        choices.length ? pick : h('p', { class: 'muted' }, 'No tool to add: turn on a connection first.'),
        error,
        h('div', { class: 'dialog-actions' }, button({ variant: 'secondary', label: 'Cancel', onClick: close }), choices.length ? button({ variant: 'danger', label: 'Always allow', onClick: () => void allow() }) : null)
      );
    });
  render();
  return card(
    h('h3', {}, 'Always allowed tools'),
    h('p', { class: 'muted' }, 'Tools that run without asking even after a chat or a routine has read outside content.'),
    list,
    h('div', { class: 'card-actions start' }, button({ variant: 'secondary', icon: 'plus', label: 'Always allow a tool', onClick: add }))
  );
}

/** `chat/privacy.json`: the privacy filter, the classification of new artifacts (R5.10), and apps with the model and tools together (R6.10). */
interface PrivacySettings {
  enabled: boolean;
  defaultClassification: Classification;
  appsModelWithConnections: boolean;
  alwaysAllowLivePanels: boolean;
}

/**
 * Saves one privacy setting. The command takes the whole object and fills what is missing with
 * defaults, so the current settings are read first and the change merged into them.
 */
async function savePrivacy(change: Partial<PrivacySettings>): Promise<boolean> {
  try {
    const now = await invoke<PrivacySettings>('chat_get_privacy');
    await call('chat_set_privacy', { settings: { ...now, ...change } });
    return true;
  } catch {
    return false;
  }
}

export function privacyCard(): HTMLElement {
  const toggle = switchInput(false, (v) => void savePrivacy({ enabled: v }).then((done) => done && toast(v ? 'Privacy filter on.' : 'Privacy filter off.')));
  void invoke<PrivacySettings>('chat_get_privacy').then((s) => (toggle.checked = s.enabled));
  return card(
    h('h3', {}, 'Privacy filter'),
    row(
      'Hide personal data from cloud models',
      'Emails, phone numbers, IBANs and card numbers you type are replaced with placeholders before a request leaves this device, and put back in the reply. Local models (Ollama, llama.cpp) are never filtered.',
      toggle
    )
  );
}

/** The classification a new artifact gets (R5.10, advanced): Internal unless the person chose otherwise. */
async function newArtifactsClassificationRow(): Promise<HTMLElement> {
  const saved = await invoke<PrivacySettings>('chat_get_privacy');
  const select = h(
    'select',
    { class: 'input', 'aria-label': 'Classification of new artifacts' },
    CLASSIFICATIONS.map((c) => h('option', { value: c }, CLASSIFICATION_LABEL[c]))
  );
  select.value = saved.defaultClassification;
  select.addEventListener('change', () => {
    const c = CLASSIFICATIONS.find((x) => x === select.value);
    if (!c) return;
    void savePrivacy({ defaultClassification: c }).then((done) => done && toast('Saved.'));
  });
  return row('Classification of new artifacts', 'Confidential and Restricted artifacts stay on this computer: only a model here reads them. You can change an artifact’s classification from its menu.', select);
}

/**
 * Decision B13 (R6.10, advanced): a mini app may use the model and tools together. Off by
 * default; turning it on warns first, since text a Ligação returns can carry someone else's
 * instructions to the model.
 */
async function appsModelWithLigacoesRow(): Promise<HTMLElement> {
  const saved = await invoke<PrivacySettings>('chat_get_privacy');
  const toggle = switchInput(
    saved.appsModelWithConnections,
    (on) => {
      void (async () => {
        if (on) {
          const sure = await confirmDialog(
            'Let apps use the model and tools together?',
            [
              'An app with both can pass what a connection returns to the model.',
              'Text from a connection can carry instructions written by someone else. The model answers without tools, but its answer can be wrong or misleading.',
              'Turn this on only for apps you trust.',
            ],
            'Turn on',
            true
          );
          if (!sure) {
            toggle.checked = false;
            return;
          }
        }
        const done = await savePrivacy({ appsModelWithConnections: on });
        if (done) toast('Saved.');
        else toggle.checked = !on;
      })();
    },
    'Apps may use the model and tools together'
  );
  return row('Apps may use the model and tools together', 'Off: an app that uses a connection cannot also ask the model. A confidential app still never sends to a cloud model.', toggle);
}

/**
 * R6.10, advanced: "Always allow" on a tool also covers its calls from live panels (mini apps and
 * MCP interfaces), so a panel that refreshes stops asking after the chat read outside content.
 */
async function alwaysAllowLivePanelsRow(): Promise<HTMLElement> {
  const saved = await invoke<PrivacySettings>('chat_get_privacy');
  const toggle = switchInput(
    saved.alwaysAllowLivePanels,
    (on) => {
      void (async () => {
        const done = await savePrivacy({ alwaysAllowLivePanels: on });
        if (done) toast('Saved.');
        else toggle.checked = !on;
      })();
    },
    '“Always allow” also covers live panels'
  );
  return row(
    '“Always allow” also covers live panels',
    'Off: a panel that refreshes asks each time after the chat read outside content, as the assistant does. On: a tool you set to always allow runs for panels too. A confidential app still asks.',
    toggle
  );
}

/** The app settings the Files and Terminal cards edit, loaded once per drawing. */
async function appSettings(ctx: CardContext) {
  const settings = await ctx.once('app-settings', () => api.appSettings());
  const persist = async (next: AppSettings) => {
    try {
      await reported(api.saveAppSettings(next));
    } catch {
      // Already shown.
    }
  };
  return { settings, persist };
}

async function filesCard(ctx: CardContext): Promise<HTMLElement> {
  const { settings, persist } = await appSettings(ctx);
  const roots = h('div', { class: 'root-list' });
  const renderRoots = () =>
    clear(
      roots,
      settings.filesystem_allowed_roots.length
        ? settings.filesystem_allowed_roots.map((root) =>
            h(
              'div',
              { class: 'root-row' },
              icon('folder', 16),
              h('span', { class: 'root-path' }, root),
              h(
                'button',
                {
                  class: 'icon-btn small',
                  title: 'Remove',
                  on: {
                    click: async () => {
                      settings.filesystem_allowed_roots = settings.filesystem_allowed_roots.filter((r) => r !== root);
                      renderRoots();
                      await persist(settings);
                    },
                  },
                },
                icon('close', 14)
              )
            )
          )
        : h('p', { class: 'muted' }, 'The assistant cannot see your files until you share a folder.')
    );
  renderRoots();
  const add = h('button', { class: 'btn btn-secondary' }, icon('plus', 16), 'Add folder');
  add.addEventListener('click', async () => {
    const dir = await api.pickDirectory();
    if (dir && !settings.filesystem_allowed_roots.includes(dir)) {
      settings.filesystem_allowed_roots.push(dir);
      renderRoots();
      await persist(settings);
    }
  });

  return card(
    h('h3', {}, 'Files'),
    // The only place the list every chat shares is changed; a chat's own folders are its own.
    h('p', { class: 'muted' }, 'Folders every chat can read'),
    h('p', { class: 'muted small' }, 'To give one chat a folder, use + → Add a folder… in that chat.'),
    roots,
    h('div', { class: 'card-actions start' }, add),
    row(
      'Allow editing files',
      'Lets the assistant create and change files in these folders. Each change still follows the composer’s approval mode.',
      switchInput(settings.filesystem_write_enabled, (v) => {
        settings.filesystem_write_enabled = v;
        void persist(settings);
      })
    )
  );
}

/** How many restore points each code task keeps (R3.6); older ones are deleted. */
async function restorePointsCard(): Promise<HTMLElement> {
  const { keep } = await invoke<{ keep: number }>('chat_checkpoint_settings');
  const choices = [10, 20, 50, 100];
  const select = h(
    'select',
    { class: 'input', 'aria-label': 'Restore points kept per task' },
    choices.map((c) => h('option', { value: String(c) }, String(c)))
  );
  select.value = String(choices.find((c) => c >= keep) ?? 100);
  select.addEventListener('change', () => {
    void call('chat_set_checkpoint_settings', { keep: Number(select.value) })
      .then(() => toast('Saved.'))
      .catch(shown);
  });
  return card(h('h3', {}, 'Restore points'), row('Restore points kept per task', 'A code task gets a restore point before each turn in which the agent edits files, and before going back or reverting. Older ones are deleted.', select));
}

async function terminalCard(ctx: CardContext): Promise<HTMLElement> {
  const { settings, persist } = await appSettings(ctx);
  return card(
    h('h3', {}, 'Terminal'),
    row(
      'Allow shell commands',
      'Lets the assistant run commands on this computer. Every command asks first unless you allow it.',
      switchInput(settings.bash_enabled, (v) => {
        settings.bash_enabled = v;
        void persist(settings);
      })
    )
  );
}

/**
 * Sending messages and paying ask in every approval mode, and a scheduled task never does them on
 * its own (R5.9). Off: the Decisor still asks for them in Full auto and Edits on its own.
 */
async function alwaysAskToSendRow(ctx: CardContext): Promise<HTMLElement> {
  const { settings, persist } = await appSettings(ctx);
  return row(
    'Always ask before sending messages and paying',
    'Sending an email or a message, or paying, asks first in every mode. Routines stop before doing it.',
    switchInput(settings.always_ask_to_send, (v) => {
      settings.always_ask_to_send = v;
      void persist(settings);
    })
  );
}

/**
 * Every built-in tool with every request (audit M4). Off: the tools a chat uses now and then load
 * when the model asks for them, so a plain "Olá" costs less in the cloud and waits less here.
 */
async function sendAllToolsRow(ctx: CardContext): Promise<HTMLElement> {
  const { settings, persist } = await appSettings(ctx);
  return row(
    'Send every tool with each request',
    'Off: the tools a chat uses now and then, such as the canvas or the usage statistics, load when the assistant needs them, so each message costs less. On: every tool goes with every message.',
    switchInput(settings.send_all_tools, (v) => {
      settings.send_all_tools = v;
      void persist(settings);
    })
  );
}

/**
 * Whether "New agent" may ask the local model about a description's unclear hints (R6.7). A
 * preference of this window: the wizard sends it with each request.
 */
function agentNeedsRow(): HTMLElement {
  return row(
    'Understand unclear agent descriptions with the local model',
    'When a new agent’s description only hints at a connection, ask the model already running on this computer. Never the cloud. Off: only the word lists decide.',
    switchInput(agentNeedsLocalModel.get(), (v) => void agentNeedsLocalModel.set(v))
  );
}

/**
 * Whether the Activity list approves simple steps from its row (R6.18). A preference of this
 * window; irreversible steps open their card either way.
 */
function approveFromActivityRow(): HTMLElement {
  return row(
    'Approve simple steps from the Activity list',
    'A step that is easy to undo shows Approve in its row. Off: every step opens its card in its chat. Steps that are hard to undo always open their card.',
    switchInput(approveFromActivity.get(), (v) => void approveFromActivity.set(v))
  );
}

/** These preferences change which terminal controls the window shows. */
function outsideRow(pref: typeof showOutsideRuns, label: string, hint: string): HTMLElement {
  return row(
    label,
    hint,
    switchInput(pref.get(), (v) => {
      pref.set(v);
      changed();
    })
  );
}

/** Concurrent task turns (R3.3); the backend enforces the range. */
async function codeTasksRow(): Promise<HTMLElement> {
  const saved = await invoke<TaskSettings>('chat_task_settings');
  const input = h('input', { class: 'input small', type: 'number', min: '1', max: '10', step: '1', value: String(saved.maxRunning), style: { width: '72px' }, 'aria-label': 'Code tasks running at once' }) as HTMLInputElement;
  input.addEventListener('change', async () => {
    const wanted = Math.round(Number(input.value));
    if (!Number.isFinite(wanted)) return;
    const now = await saveTaskSettings({ maxRunning: wanted });
    if (now) input.value = String(now.maxRunning);
  });
  return row('Code tasks running at once', 'More tasks wait in a queue and start when a running one finishes.', input);
}

/** Saves one change to the code tasks' settings, read fresh so the other fields are kept. */
async function saveTaskSettings(change: Partial<TaskSettings>): Promise<TaskSettings | undefined> {
  const current = await invoke<TaskSettings>('chat_task_settings');
  return call<TaskSettings>('chat_task_set_settings', { settings: { ...current, ...change } }).catch(shown);
}

/** Task network access follows the agent by default (R6.9). */
async function taskCommandsNetworkRow(): Promise<HTMLElement> {
  const saved = await invoke<TaskSettings>('chat_task_settings');
  const labels: Record<ShellNetwork, string> = {
    agent: 'Follow the agent’s setting',
    always: 'Always on',
  };
  const select = h(
    'select',
    { class: 'input', 'aria-label': 'Network for code task commands' },
    (Object.keys(labels) as ShellNetwork[]).map((value) => h('option', { value, selected: value === saved.shellNetwork }, labels[value]))
  ) as HTMLSelectElement;
  select.addEventListener('change', () => {
    void saveTaskSettings({ shellNetwork: select.value as ShellNetwork }).then((now) => now && toast('Saved.'));
  });
  return row('Network for code task commands', 'A code task’s commands run isolated, in a container. By default they reach the internet only when the chat’s agent may.', select);
}

/**
 * The container image a code task's commands run in (R6.9); empty is automatic: the agent
 * workbench's image when it is built, else a plain Fedora pinned by digest.
 */
async function taskCommandsImageRow(): Promise<HTMLElement> {
  const saved = await invoke<TaskSettings>('chat_task_settings');
  const input = h('input', {
    class: 'input',
    type: 'text',
    spellcheck: false,
    value: saved.shellImage,
    placeholder: 'Automatic',
    'aria-label': 'Container image for code task commands',
  }) as HTMLInputElement;
  input.addEventListener('change', () => {
    void saveTaskSettings({ shellImage: input.value.trim() }).then((now) => {
      if (!now) return;
      input.value = now.shellImage;
      toast('Saved.');
    });
  });
  return row(
    'Container image for code task commands',
    'Leave empty to use the agent workbench’s image when it is built, or else a small Fedora image without build tools. Name another to have compilers or other tools; it is downloaded on first use.',
    input
  );
}

/**
 * Whose programs a code task's offline commands use when the only image is the plain Fedora,
 * which has no Python or Node.js: this computer's, under bubblewrap (the default, so tests run),
 * or the image's.
 */
async function taskCommandsProgramsRow(): Promise<HTMLElement> {
  const saved = await invoke<TaskSettings>('chat_task_settings');
  const labels: Record<ShellPrograms, string> = {
    computer: 'This computer’s, when the image has none',
    image: 'Only the container image’s',
  };
  const select = h(
    'select',
    { class: 'input', 'aria-label': 'Programs for code task commands' },
    (Object.keys(labels) as ShellPrograms[]).map((value) => h('option', { value, selected: value === saved.shellPrograms }, labels[value]))
  ) as HTMLSelectElement;
  select.addEventListener('change', () => {
    void saveTaskSettings({ shellPrograms: select.value as ShellPrograms }).then((now) => now && toast('Saved.'));
  });
  return row(
    'Programs for code task commands',
    'Without the agent workbench or an image you named, the container has no Python, Node.js or compilers. By default, offline commands then use this computer’s programs, still isolated: only the task’s folder can change, with no home folder and no network.',
    select
  );
}

/** Host servers can be opened in the browser; sandboxed servers stay offline. */
async function taskBackgroundRow(): Promise<HTMLElement> {
  const saved = await invoke<TaskSettings>('chat_task_settings');
  // Pairs, not a record: the catalog takes a `sandbox:` property for code.
  const choices: [TaskBackground, string][] = [
    ['sandbox', 'In the task’s sandbox'],
    ['computer', 'On this computer'],
  ];
  const select = h(
    'select',
    { class: 'input', 'aria-label': 'Background commands in code tasks' },
    choices.map(([value, label]) => h('option', { value, selected: value === saved.background }, label))
  ) as HTMLSelectElement;
  select.addEventListener('change', () => {
    void saveTaskSettings({ background: select.value as TaskBackground }).then((now) => now && toast('Saved.'));
  });
  return row(
    'Background commands in code tasks',
    'A dev server or a watcher the assistant starts runs in the task’s sandbox: only the task’s folder can change, and there is no network, so you cannot open the server in your browser. On this computer, you can open it in your browser.',
    select
  );
}

async function askMoreRow(): Promise<HTMLElement> {
  const saved = await invoke<TaskSettings>('chat_task_settings');
  return row(
    'Ask more often',
    'In Automatic mode, ask before running commands without a sandbox and editing files in tasks where no sandbox is available.',
    switchInput(saved.askMoreOften, (askMoreOften) => void saveTaskSettings({ askMoreOften }).then((now) => now && toast('Saved.')))
  );
}

/** What Automatic does where nothing can isolate its work (change `automatic-scope`). */
async function withoutIsolationRow(): Promise<HTMLElement> {
  const saved = await invoke<TaskSettings>('chat_task_settings');
  const labels: Record<WithoutIsolation, string> = {
    chat: 'Ask once per chat',
    never: 'Never ask in approved folders',
  };
  const select = h(
    'select',
    { class: 'input', 'aria-label': 'When work cannot be isolated' },
    (Object.keys(labels) as WithoutIsolation[]).map((value) => h('option', { value, selected: value === saved.withoutIsolation }, labels[value]))
  ) as HTMLSelectElement;
  select.addEventListener('change', () => {
    void saveTaskSettings({ withoutIsolation: select.value as WithoutIsolation }).then((now) => now && toast('Saved.'));
  });
  return row(
    'When work cannot be isolated',
    'Where nothing keeps its work apart from the rest of this computer, Automatic asks once in each chat before it changes files or runs commands. You can turn that question off for the folders you approved for Code. What deletes, sends, publishes or pays still asks.',
    select
  );
}

/** The cards of this module and of `tools.ts`, by the schema's setting id (see `cards.ts`). */
export const permissionCards = {
  files: filesCard,
  'privacy-filter': privacyCard,
  'classification-of-new-artifacts': newArtifactsClassificationRow,
  'apps-model-with-ligacoes': appsModelWithLigacoesRow,
  'always-allow-live-panels': alwaysAllowLivePanelsRow,
  terminal: terminalCard,
  'code-tasks-at-once': codeTasksRow,
  'task-commands-network': taskCommandsNetworkRow,
  'task-commands-image': taskCommandsImageRow,
  'task-commands-programs': taskCommandsProgramsRow,
  'code-ask-more': askMoreRow,
  'code-without-isolation': withoutIsolationRow,
  'task-background-commands': taskBackgroundRow,
  'task-turn-limits': taskTurnLimitsRow,
  'always-ask-to-send': alwaysAskToSendRow,
  'send-all-tools': sendAllToolsRow,
  'computer-use': computerCard,
  'always-allowed-tools': alwaysAllowedCard,
  'restore-points': restorePointsCard,
  'agent-workbench': workbenchCard,
  'agent-needs-local-model': agentNeedsRow,
  'approve-from-activity': approveFromActivityRow,
  'show-outside-runs': () =>
    outsideRow(showOutsideRuns, 'Show runs started outside the app', 'Runs you start in a terminal (cortex-desktop -p, cortex-desktop chat) appear live in Activity, where you can follow them. Off: they still run, but are not listed here.'),
  'approve-outside-runs': () => outsideRow(approveOutsideRuns, 'Answer terminal approvals in the app', 'Turn this off to answer only in the terminal.'),
  vault: vaultCard,
  'your-tools': scriptToolsCard,
  hooks: hooksCard,
} satisfies Cards;

interface VaultSecret {
  name: string;
  description: string;
  everywhere: boolean;
}

/**
 * The vault (OpenBot): API tokens and passwords in the OS keychain, given to the agents that may
 * use them as environment variables. The model only ever sees the names.
 */
async function vaultCard(): Promise<HTMLElement> {
  let secrets = await invoke<VaultSecret[]>('chat_vault_list').catch(() => [] as VaultSecret[]);
  const list = h('div', { class: 'hook-list' });
  const users = (name: string) => state.agents.filter((a) => a.secrets?.includes(name)).map((a) => a.name);
  const render = () =>
    clear(
      list,
      secrets.length
        ? secrets.map((s) =>
            h(
              'div',
              { class: 'hook-row' },
              icon('key', 16),
              h(
                'div',
                { class: 'grow' },
                h('strong', {}, s.name),
                h(
                  'small',
                  { class: 'muted', style: 'display:block' },
                  [s.description, s.everywhere ? 'Every chat and agent' : users(s.name).length ? `Agents: ${users(s.name).join(', ')}` : 'No agent has access yet. Allow access in the agent’s settings.'].filter(Boolean).join(' · ')
                )
              ),
              h('button', { class: 'link-btn', on: { click: () => edit(s) } }, 'Edit'),
              h(
                'button',
                {
                  class: 'icon-btn small',
                  title: 'Delete',
                  on: {
                    click: async () => {
                      if (!(await confirmDialog(`Delete ${s.name}?`, 'Its value is removed from the keychain and no agent can use it any more.'))) return;
                      try {
                        secrets = await call<VaultSecret[]>('chat_vault_delete', { name: s.name });
                        state.agents = await reported(api.agents());
                        render();
                      } catch {
                        // Already shown.
                      }
                    },
                  },
                },
                icon('trash', 14)
              )
            )
          )
        : h('p', { class: 'muted' }, 'Nothing stored yet.')
    );
  const edit = (existing?: VaultSecret) =>
    void modal((close) => {
      const name = h('input', { class: 'input', value: existing?.name ?? '', placeholder: 'GITHUB_TOKEN', disabled: !!existing, 'aria-label': 'Name' });
      const description = h('input', { class: 'input', value: existing?.description ?? '', placeholder: 'GitHub token for the work repositories', 'aria-label': 'What it is for (the model sees this)' });
      const value = h('input', { class: 'input', type: 'password', autocomplete: 'off', placeholder: existing ? 'Leave empty to keep the stored value' : 'The token or password', 'aria-label': 'Value' });
      let everywhere = existing?.everywhere ?? false;
      const error = h('p', { class: 'error-text' });
      const save = async () => {
        try {
          secrets = await invoke<VaultSecret[]>('chat_vault_save', {
            secret: { name: name.value.trim().toUpperCase(), description: description.value.trim(), everywhere },
            value: value.value || null,
          });
          render();
          toast(existing ? 'Secret saved.' : `${name.value.trim().toUpperCase()} is in the vault. Pick it in an agent’s settings to let it use it.`);
          close();
        } catch (e) {
          error.textContent = String(e);
        }
      };
      return h(
        'div',
        { class: 'dialog-small' },
        modalHeader(existing ? `Edit ${existing.name}` : 'Add a secret', close, { flush: true }),
        h('label', { class: 'field-label' }, 'Name (the environment variable)'),
        name,
        h('label', { class: 'field-label' }, 'What it is for (the model sees this)'),
        description,
        h('label', { class: 'field-label' }, 'Value (stored in the keychain)'),
        value,
        row(
          'Every chat and agent',
          'Off: only the agents you pick can use it.',
          switchInput(everywhere, (v) => {
            everywhere = v;
          })
        ),
        error,
        h('div', { class: 'dialog-actions' }, button({ variant: 'secondary', label: 'Cancel', onClick: close }), button({ variant: 'primary', label: 'Save', onClick: () => void save() }))
      );
    });
  render();
  return card(
    h('h3', {}, 'Vault'),
    h(
      'p',
      { class: 'muted' },
      'API tokens and passwords for agents, kept in the OS keychain. An agent you allow gets them as environment variables in its shell commands, code and your own tools; the model only sees the names, and any value that shows up in a tool’s output is masked.'
    ),
    list,
    h('div', { class: 'card-actions start' }, button({ variant: 'secondary', icon: 'plus', label: 'Add a secret', onClick: () => edit() }))
  );
}
