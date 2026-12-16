/** The home screen: greeting, suggestions, the connect banner and the folder for a Code session. */
import { api } from '../core/api';
import { agentPanel } from '../pages/agentpanel';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { greeting } from '../core/clock';
import { sentence } from '../core/i18n';
import { state } from '../core/state';
import { openConnections } from '../core/connections';
import { openSettings } from '../settings/index';
import { button } from '../ui/ui';
import { textPref, workdir } from '../core/prefs';
import { PLACE_SUGGESTION, workPlace } from '../core/welcome';
import { confirmDialog, toast } from '../ui/overlay';
import { viewCache } from './views';
import { reported, shown } from '../core/call';
import { repositoryOf } from './workdir';
import { temporaryNext, setTemporaryNext, setWorktreeNext, worktreeNext } from './send';
import { composer } from './composer/current';

const SUGGESTIONS: { icon: string; text: string; page?: boolean; more?: boolean; image?: boolean }[] = [
  { icon: 'image', text: 'Create an image', image: true },
  { icon: 'skill', text: 'Set up and discover what this assistant can do' },
  { icon: 'globe', text: 'What is the current state of the AI industry?' },
  { icon: 'plug', text: 'Connect your apps for better answers', page: true },
  { icon: 'sparkle', text: 'Explain a concept like I am new to it', more: true },
  { icon: 'file', text: 'Look through my documents folder and tell me what is there', more: true },
  { icon: 'terminal', text: 'Analyze a CSV file and chart what matters', more: true },
  { icon: 'apps', text: 'Build me a small app: a pomodoro timer', more: true },
  { icon: 'clock', text: 'Every weekday at 9:00, brief me on AI news', more: true },
];

/** Connectors the banner above the composer suggests, shown in turn. */
const BANNER_APPS = ['M', 'S', 'G', 'N'];
const connectBanner = textPref('connectBannerDismissed');
let bannerDismissed = connectBanner.get() === '1';
let showMoreSuggestions = false;

/** The suggestions shown, led by one for where the person works (the welcome's first step). */
function homeSuggestions(): typeof SUGGESTIONS {
  const place = workPlace.get();
  const lead = place ? [{ icon: 'sparkle', text: PLACE_SUGGESTION[place] }] : [];
  return [...lead, ...SUGGESTIONS.filter((s) => showMoreSuggestions || !s.more)];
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
    this.key = `home:${projectId ?? ''}:${agentId ?? ''}:${code ? 'code' : ''}`;
    this.build();
  }

  build() {
    this.noModels = state.models.length === 0;
    const project = state.projects.find((p) => p.id === this.projectId);
    const agent = state.agents.find((a) => a.id === this.agentId);
    const code = this.code && !agent;
    const title = code
      ? h(
          'h1',
          { class: 'greeting' },
          sentence('Ready for a session in {0}?', h('button', { class: 'folder-pick', on: { click: () => void pickWorkdir() } }, icon('folder', 26), state.workdir ? (state.workdir.split(/[\\/]/).pop() ?? state.workdir) : 'Choose a folder'))
        )
      : agent
        ? h('h1', { class: 'greeting' }, `What should ${agent.name} do?`)
        : h('h1', { class: 'greeting' }, project?.icon ? `${project.icon} ` : null, project ? `New chat in ${project.name}` : greeting(state.instructions.name));
    // Code sessions can each get their own git worktree (Vibe's worktrees).
    const worktreeToggle =
      code && state.workdir
        ? h(
            'label',
            { class: 'worktree-toggle', title: 'The session works in a git worktree beside the repository, on a branch of its own, so the main checkout stays as it is' },
            (() => {
              const box = h('input', { type: 'checkbox', checked: worktreeNext() });
              box.addEventListener('change', () => setWorktreeNext(box.checked));
              return box;
            })(),
            h('span', {}, 'In a new worktree, on its own branch')
          )
        : null;
    composer.attach(null, code ? 'What do you want to build?' : 'Type / for quick access');
    const dismiss = h('button', { class: 'icon-btn small', title: 'Dismiss' }, icon('close', 16));
    dismiss.addEventListener('click', () => {
      bannerDismissed = true;
      connectBanner.set('1');
      this.build();
    });
    const banner =
      state.models.length === 0
        ? h(
            'div',
            { class: 'composer-banner' },
            icon('key', 16),
            h('span', {}, 'Add an API key or a local server to start chatting'),
            button({ variant: 'link', label: 'Add provider', onClick: () => void openSettings('model', 'providers-and-api-keys') })
          )
        : !code && !agent && !bannerDismissed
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
    const suggestions =
      code || agent
        ? starters
        : h(
            'div',
            { class: 'suggestions' },
            homeSuggestions().map((s) =>
              h(
                'button',
                {
                  class: 'suggestion',
                  on: {
                    click: () => (s.page ? openConnections() : s.image ? (composer.setImage({ shape: 'square', count: 1, template: null }), composer.focus()) : (composer.setText(s.text), composer.focus())),
                  },
                },
                icon(s.icon, 17),
                s.text.replace(/: $/, '')
              )
            ),
            showMoreSuggestions
              ? null
              : h(
                  'button',
                  {
                    class: 'suggestion',
                    on: {
                      click: () => {
                        showMoreSuggestions = true;
                        this.build();
                      },
                    },
                  },
                  icon('more', 17),
                  'Discover more'
                )
          );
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
    clear(
      this.el,
      code ? null : ghost,
      h(
        'div',
        { class: 'home-inner' },
        agent ? h('span', { class: 'agent-avatar large' }, agent.avatar || agent.name.charAt(0)) : h('div', { class: 'brand-mark' }),
        title,
        h('div', { class: 'composer-wrap' }, banner, composer.el),
        worktreeToggle,
        suggestions,
        agent ? agentPanel(agent.id) : null
      )
    );
    setTimeout(() => composer.focus());
  }

  update() {
    // The models load after the first render; redraw once whether a provider exists is known.
    if ((state.models.length === 0) !== this.noModels) this.build();
    composer.renderBar();
  }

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
  if (repository) toast(`A .git folder holds Git’s own files, so the session will work in ${repository} instead.`);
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
