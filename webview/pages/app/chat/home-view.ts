/**
 * The home screen. A plain new chat opens Hoje: the greeting and today's date, the message box, then
 * what needs the person, today, the active projects and recent results (`pages/today.ts`); a new
 * profile gets its first steps and four suggestions there. A project's or an agent's new chat keeps
 * its own title and starters; set-up replaces the message box when no model exists; for Code, the
 * Código home (`code-home.ts`) around a quick session in a folder.
 */
import { api } from '../core/api';
import { agentPanel } from '../pages/agentpanel';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { projectIcon } from '../ui/project-icon';
import { repoLabel } from '../core/repo-label';
import { greeting } from '../core/clock';
import { sentence, translate } from '../core/i18n';
import { state } from '../core/state';
import { openConnections } from '../core/connections';
import { openSettings } from '../settings/index';
import { button } from '../ui/ui';
import { textPref, workdir } from '../core/prefs';
import { dateLine, TodayPanel } from '../pages/today';
import { openWelcome } from '../pages/welcome';
import { confirmDialog, toast } from '../ui/overlay';
import { viewCache } from './views';
import { reported, shown } from '../core/call';
import { repositoryOf } from './workdir';
import { temporaryNext, setTemporaryNext, worktree } from './send';
import { composer } from './composer/current';
import { codeHome } from './code-home';
import { avatarText } from '../ui/avatar-text';
import { offerConnections } from './connect-banner';

/** Puts a message from Hoje (a suggestion, a reminder's example) in the box, in the interface language, as the button reads. */
function fill(text: string) {
  composer.setText(translate(text) ?? text);
  composer.focus();
}

/** Connectors the banner above the composer suggests, shown in turn. */
const BANNER_APPS = ['M', 'S', 'G', 'N'];
const connectBanner = textPref('connectBannerDismissed');

/**
 * With no model nothing could answer, so the home screen offers set-up in place of the message
 * box (report 04 Q9): the welcome's service step checks a key before saving it and offers models
 * on this computer; Settings → Model covers local servers and the other services.
 */
function setUpPanel(): HTMLElement {
  return h(
    'div',
    { class: 'home-setup' },
    icon('key', 22),
    h('h2', {}, 'Choose a service to start'),
    h('p', { class: 'muted' }, 'Cortex needs a model to answer: a service you have a key for, or one that runs on this computer.'),
    h(
      'div',
      { class: 'home-setup-actions' },
      button({ variant: 'primary', label: 'Set up a model', onClick: () => openWelcome('service') }),
      button({ variant: 'link', label: 'Open Settings → Model', onClick: () => void openSettings('model', 'providers-and-api-keys') })
    )
  );
}

function worktreeOptions() {
  const select = h(
    'select',
    { class: 'input small', 'aria-label': 'Worktree' },
    h('option', { value: 'auto' }, 'Automatic'),
    h('option', { value: 'on' }, 'In a new worktree, on its own branch'),
    h('option', { value: 'off' }, 'In the current folder')
  );
  select.value = worktree.get();
  select.addEventListener('change', () => worktree.set(select.value === 'on' || select.value === 'off' ? select.value : 'auto'));
  return h(
    'details',
    { class: 'code-options' },
    h('summary', {}, 'Advanced'),
    h('label', { class: 'worktree-toggle', title: 'The Code chat becomes a task: a git worktree in Cortex’s own folder, on a branch of its own, so the main checkout stays as it is' }, 'Worktree', select)
  );
}

export class HomeView {
  readonly el = h('div', { class: 'home' });
  readonly key: string;
  constructor(
    private projectId: string | null,
    private agentId: string | null = null,
    /** The Code pillar's new session: pick the folder it works in. */
    private code = false
  ) {
    this.key = `home:${projectId ?? ''}:${agentId ?? ''}:${code ? 'code' : ''}${state.view.kind === 'home' ? (state.view.scope ?? '') : ''}`;
    this.build();
  }

  build() {
    this.noModels = state.models.length === 0;
    // Nothing could answer: set-up takes the message box's place (an agent's panel stays).
    const noModels = this.noModels;
    const project = state.projects.find((p) => p.id === this.projectId);
    const agent = state.agents.find((a) => a.id === this.agentId);
    const code = this.code && !agent;
    const repo = code && state.repos.find((r) => r.path === state.workdir);
    const label = repo ? repoLabel(repo, state.projects) : null;
    const title = code
      ? h(
          'h1',
          { class: 'greeting' },
          sentence(
            'What do you want to build in {0}?',
            h('button', { class: 'folder-pick', on: { click: () => void pickWorkdir() } }, projectIcon(label?.icon ?? '', 26), label?.name ?? (state.workdir ? (state.workdir.split(/[\\/]/).pop() ?? state.workdir) : 'Choose a folder'))
          )
        )
      : agent
        ? h('h1', { class: 'greeting' }, project ? h('small', {}, project.name, ' → ') : null, `What should ${agent.name} do?`)
        : h('h1', { class: 'greeting' }, project?.icon ? projectIcon(project.icon, 26) : null, project ? `New chat in ${project.name}` : greeting(state.instructions.name));
    const worktreeToggle = code && state.workdir ? worktreeOptions() : null;
    composer.attach(null, code ? 'What do you want to build?' : 'Type / for quick access', this.agentId);
    const dismiss = h('button', { class: 'icon-btn small', title: 'Dismiss' }, icon('close', 16));
    dismiss.addEventListener('click', () => {
      connectBanner.set('1');
      banner?.remove();
    });
    const banner =
      !code && !agent && !project && !noModels && connectBanner.get() !== '1'
        ? h(
            'div',
            { class: 'composer-banner connect' },
            h('span', { class: 'banner-app' }, BANNER_APPS[new Date().getMinutes() % BANNER_APPS.length]),
            h('span', { class: 'grow' }, 'Chats are better with your apps connected'),
            button({ variant: 'link', label: 'Connect', class: 'strong', onClick: () => openConnections() }),
            dismiss
          )
        : null;
    // An agent's own conversation starters: one click asks it.
    const starters = agent?.starters?.length
      ? h(
          'div',
          { class: 'suggestions' },
          agent.starters.map((text) =>
            h(
              'button',
              {
                class: 'suggestion',
                on: {
                  click: () => {
                    composer.setText(text);
                    void composer.submit();
                  },
                },
              },
              icon('sparkle', 17),
              text
            )
          )
        )
      : null;
    // Hoje only on the plain new chat: a project's new chat is about that project.
    const hoje = !code && !agent && !project;
    if (hoje) this.today ??= new TodayPanel(fill);
    const suggestions = code || agent ? starters : hoje ? this.today!.el : null;
    const ghost = h(
      'button',
      { class: `temp-toggle icon-only${temporaryNext ? ' on' : ''}`, title: temporaryNext ? 'Temporary chat: on (not saved to history)' : 'Temporary chat' },
      icon('chatDashed', 20),
      temporaryNext ? h('span', {}, 'Temporary') : null
    );
    ghost.addEventListener('click', () => {
      setTemporaryNext(!temporaryNext);
      this.build();
    });
    if (code) {
      // The Código home: its actions, repositories and tasks, then this quick session, then the external agents.
      this.el.classList.add('code-home');
      clear(this.el, codeHome([title, noModels ? setUpPanel() : h('div', { class: 'composer-wrap' }, composer.el), noModels ? null : worktreeToggle].filter((e): e is HTMLElement => e !== null)));
      setTimeout(() => composer.focus());
      return;
    }
    this.el.classList.remove('code-home');
    // Hoje grows below the message box, so it starts at the top instead of the middle.
    this.el.classList.toggle('hoje', hoje && !noModels);
    clear(
      this.el,
      ghost,
      h(
        'div',
        { class: 'home-inner' },
        agent ? h('span', { class: 'agent-avatar large' }, avatarText(agent.avatar, agent.name)) : h('div', { class: 'brand-mark' }),
        title,
        hoje ? h('p', { class: 'home-date' }, dateLine()) : null,
        noModels ? setUpPanel() : null,
        !noModels || (agent && composer.attachments.length) ? h('div', { class: 'composer-wrap' }, composer.el) : null,
        noModels ? null : suggestions,
        agent ? agentPanel(agent.id) : null
      )
    );
    if (banner) {
      const wrap = composer.el.parentElement!;
      const chats = state.conversations.filter((c) => !c.agentId && !c.workdir && !c.taskId);
      void offerConnections(
        connectBanner,
        chats.length,
        async () => (await api.connectors()).some((m) => m.enabled && m.readiness.state === 'ready'),
        () => wrap.isConnected
      ).then((show) => {
        if (show) wrap.prepend(banner);
      });
    }
    if (state.view.kind !== 'home' || !state.view.activityDay) setTimeout(() => composer.focus());
  }

  dispose() {
    this.today?.dispose();
  }

  update() {
    // The models load after the first render; redraw once whether a provider exists is known.
    if ((state.models.length === 0) !== this.noModels) this.build();
    else this.today?.update();
    composer.renderBar();
  }

  private today: TodayPanel | null = null;

  private noModels = state.models.length === 0;
}

/**
 * A hue for an avatar: emoji with a colour of their own get it (🍊 orange, 🌿 green…), anything
 * else a steady hue from its characters, so each agent keeps its colour.
 */
export function avatarHue(avatar: string): number {
  const known: [RegExp, number][] = [
    [/[🍎🍓🍒🌹❤️🔥🚒🐞🦀]/u, 4],
    [/[🍊🧡🦊🎃🏀🥕]/u, 28],
    [/[🍋🌻⭐💛🐝🌟☀️]/u, 48],
    [/[🌿🍀🌱💚🐸🥝🌲🌵]/u, 135],
    [/[🐳💧🌊💙🧊🦋🫐]/u, 205],
    [/[🍇🔮💜🦄☂️]/u, 275],
    [/[🌸🎀🩷🐷🌷]/u, 330],
  ];
  for (const [re, hue] of known) if (re.test(avatar)) return hue;
  let hash = 0;
  for (const ch of avatar) hash = (hash * 31 + ch.codePointAt(0)!) >>> 0;
  return hash % 360;
}

async function pickWorkdir() {
  const picked = await api.pickDirectory();
  if (!picked) return;
  const repository = repositoryOf(picked);
  const dir = repository ?? picked;
  if (repository) toast(`A .git folder holds Git’s own files, so the Code chat will work in ${repository} instead.`);
  const settings = await api.appSettings();
  if (!settings.code_folders.includes(dir)) {
    // Asked once per folder: from then on, each Code chat started in it gets it for itself.
    const allowed = await confirmDialog(
      'Use this folder for Code chats?',
      `A Code chat you start in ${dir} will be able to read and change its files and run commands there. Only that chat gets this access, not your other chats.`,
      'Allow',
      false
    );
    if (!allowed) return;
  }
  // The backend accepts only a folder just chosen in the picker. It no longer opens the folder,
  // or writing and commands, to every chat.
  const approved = await reported(api.approveCodeFolder(dir)).catch(shown);
  if (!approved) return;
  state.workdir = approved;
  workdir.set(approved);
  viewCache.home?.build();
}
