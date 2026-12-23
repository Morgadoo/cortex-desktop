/**
 * The agent wizard's state and rules, without DOM or IPC of its own (R6.7): three steps (what it
 * does, what it needs to reach, when it runs), the connections to offer, the schedule, and the
 * agent and task it saves. Nothing is saved before `create` on step 3. Everything that talks to
 * the app is passed in, so the flow is unit-tested.
 *
 * Step 2 also offers the agent its own computer when Podman is ready (change
 * `agent-computer-ux`); choosing it has the machine made once the agent is saved.
 */
import type { Agent, AgentNeeds, Frequency, Task } from '../core/api';

export type Connection = AgentNeeds['needs'][number]['connection'];
export type Step = 1 | 2 | 3;

/** The connections in the order the wizard lists them. */
export const CONNECTIONS: readonly Connection[] = ['email', 'calendar', 'web', 'files'];

export const MACHINE_BOUNDARY = 'Web and Files are unavailable because they run on your computer. The agent can use its own browser and files through its screen.';

/** The tools an agent is given for each connection it needs. */
export const CONNECTION_TOOLS: Record<Connection, readonly string[]> = {
  email: ['email'],
  calendar: ['calendar_events', 'find_contact'],
  web: ['web_search', 'browser'],
  files: ['filesystem'],
};

/**
 * What an agent gets when nothing it needs was found or ticked: tools that work inside the app
 * only (plans, skills, knowledge). An empty list means every tool, terminal and email included,
 * which an agent the wizard made must never get without the person choosing it (U2-02).
 */
export const DEFAULT_TOOLS: readonly string[] = ['update_plan', 'use_skill', 'remember'];

export function suggestedTools(needs: AgentNeeds['needs'], machine: boolean) {
  return needs.flatMap(({ connection }) => (machine && (connection === 'files' || connection === 'web') ? [] : CONNECTION_TOOLS[connection]));
}

/** Shortest description the wizard goes on with (the draft command's own minimum). */
export const MIN_TEXT = 8;

/** How long step 3 waits for the model's draft before saving the agent from the text alone. */
const DRAFT_WAIT_MS = 60_000;

export interface WizardDeps {
  needs(text: string, tools: string[]): Promise<AgentNeeds>;
  /** The model's draft from the text; rejects when there is no model or it fails. */
  draft(text: string): Promise<Agent>;
  /** Which connections are set up now. */
  ready(): Promise<Record<Connection, boolean>>;
  /** Opens a connection's own set-up on top of the wizard; resolves when it is closed. */
  connect(connection: Connection): Promise<void>;
  saveAgent(agent: Agent): Promise<unknown>;
  saveTask(task: Omit<Task, 'schedule' | 'needsYou' | 'needsChoice' | 'folderRefused'>): Promise<unknown>;
  /** Whether Podman is ready for a machine of its own; asked when step 2 opens. */
  podman?(): Promise<boolean>;
  /** Makes the saved agent's machine (the agent page builds it, showing each step). */
  createMachine?(id: string): void;
  newId(): string;
  now(): string;
  draftWaitMs?: number;
}

/** A schedule the wizard offers: none (only when asked), or a recurring frequency. */
export type When = Frequency | null;

/** What "Advanced" hands the full form: the agent, and the schedule and prompt its task gets. */
export interface WizardPreset {
  agent: Agent;
  when: When;
  prompt: string;
  machine?: boolean;
  back?: (description: string, instructions: string) => void;
}

/** The task that runs `prompt` as `agent` on `when`, as the wizard and the full form save it. */
export function scheduleTask(agent: Agent, when: Frequency, prompt: string, id: string, now: string, connections: Connection[] = []): Omit<Task, 'schedule' | 'needsYou' | 'needsChoice' | 'folderRefused'> {
  return {
    id,
    title: agent.name,
    prompt,
    frequency: when,
    // Only what the person chose: a run does not start while one of these is not connected.
    ...(connections.length ? { connections } : {}),
    agentId: agent.id,
    model: null,
    enabled: true,
    allowChanges: false,
    createdAt: now,
    lastRun: null,
    lastConversation: null,
    lastStatus: null,
    nextRun: null,
  };
}

export class AgentWizard {
  taskPrompt = '';
  step: Step = 1;
  text = '';
  /** The ready-made agent chosen on step 1, already in the interface language. */
  template: Agent | null = null;
  needs: AgentNeeds['needs'] = [];
  /** The connections the agent will be given. */
  ticked = new Set<Connection>();
  /** Those the person ticked or connected, as opposed to a guess from the description's words. */
  private chosen = new Set<Connection>();
  ready: Record<Connection, boolean> = { email: false, calendar: false, web: true, files: false };
  /** What the text implied, offered first on step 3. */
  suggested: When = null;
  when: When = null;
  /** The model chosen on step 3; `null` keeps the default. */
  model: string | null = null;
  /** Whether the agent gets its own computer, and whether that can be offered (Podman ready). */
  machine = false;
  podmanReady = false;
  saved = false;
  projectIds: string[] = [];
  private draft: Promise<Agent | null> | null = null;
  private draftText = '';
  private ownText = '';
  private edited: Pick<Agent, 'description' | 'instructions'> | null = null;
  private revision = 0;

  constructor(private deps: WizardDeps) {}

  chooseTemplate(template: Agent | null) {
    if (!this.template) this.ownText = this.text;
    this.template = template;
    this.setText(template?.description ?? this.ownText);
  }

  setText(text: string) {
    if (text !== this.text) {
      this.revision++;
      this.edited = null;
      this.draft = null;
      this.draftText = '';
      this.taskPrompt = '';
      this.needs = [];
      this.suggested = null;
      this.ticked.clear();
      this.chosen.clear();
      this.when = null;
    }
    this.text = text;
    // A template's text edited into something else is the user's own description.
    if (this.template && text.trim() !== this.template.description) this.template = null;
  }

  canGoOn(): boolean {
    return this.step !== 1 || this.text.trim().length >= MIN_TEXT || this.template !== null;
  }

  /** Step 1 → 2 reads what the text needs (and starts the draft); 2 → 3 needs nothing. */
  async next(): Promise<void> {
    if (!this.canGoOn()) return;
    if (this.step === 1) {
      const text = this.text.trim();
      this.taskPrompt = text.replace(
        /^(?:cria(?:-me)?|criar|create|make|set up|crea|crée|erstelle|أنشئ)\s+(?:(?:uma?|an?|un[ae]?|eine[n]?)\s+)?(?:rotina|agente|routine|agent|rutina|agenten|روتين|وكيلا)\s*(?:que|para|to|that|qui|pour|der|um|ل|:|—)\s+/iu,
        ''
      );
      const revision = this.revision;
      const found = await this.deps.needs(text, this.template?.tools ?? []);
      if (revision !== this.revision) return;
      this.needs = found.needs;
      this.ticked = new Set(found.needs.filter((n) => n.sure).map((n) => n.connection));
      this.chosen.clear();
      this.suggested = found.schedule ?? null;
      this.when = this.suggested;
      if (!this.template && text !== this.draftText) {
        this.draftText = text;
        this.draft = this.deps.draft(text).catch(() => null);
      }
      this.ready = await this.deps.ready();
      this.podmanReady = (await this.deps.podman?.().catch(() => false)) ?? false;
      if (revision !== this.revision) return;
      if (!this.podmanReady) this.machine = false;
      this.step = 2;
    } else if (this.step === 2) {
      this.step = 3;
    }
  }

  back() {
    if (this.step > 1) this.step = (this.step - 1) as Step;
  }

  /** Gives the agent its own computer, or takes it back; only offered with Podman ready. */
  toggleMachine() {
    this.machine = this.podmanReady && !this.machine;
  }

  toggle(connection: Connection) {
    if (this.ticked.delete(connection)) this.chosen.delete(connection);
    else {
      this.ticked.add(connection);
      this.chosen.add(connection);
    }
  }

  /** Whether a connection is offered on step 2: needed, suggested or ticked by hand. */
  offered(connection: Connection): boolean {
    return this.ticked.has(connection) || this.needs.some((n) => n.connection === connection);
  }

  available(c: Connection): boolean {
    return !this.machine || (c !== 'web' && c !== 'files');
  }

  /** Ticked connections that are not set up yet. */
  missing(): Connection[] {
    return CONNECTIONS.filter((c) => this.available(c) && this.ticked.has(c) && !this.ready[c]);
  }

  /** "Connect": the connection's set-up, then back on this same step with its state refreshed. */
  async connect(connection: Connection): Promise<void> {
    const at = this.step;
    await this.deps.connect(connection);
    this.ready = await this.deps.ready();
    if (this.ready[connection]) {
      this.ticked.add(connection);
      this.chosen.add(connection);
    }
    this.step = at;
  }

  /**
   * The agent as it would be saved now, from the template, the draft or the text alone, with the
   * ticked connections and the chosen model. Waits up to `waitMs` for a draft still coming; 0
   * takes it only if it is already there.
   */
  async agent(waitMs = this.deps.draftWaitMs ?? DRAFT_WAIT_MS): Promise<Agent> {
    let base = this.template;
    if (!base && this.draft) {
      let timer: ReturnType<typeof setTimeout> | undefined;
      const wait = new Promise<null>((resolve) => (timer = setTimeout(() => resolve(null), waitMs)));
      base = await Promise.race([this.draft, wait]);
      clearTimeout(timer);
    }
    const agent = base ? { ...base } : fromText(this.text.trim(), this.deps.now());
    if (this.edited) Object.assign(agent, this.edited);
    agent.id = this.deps.newId();
    agent.projectIds = [...this.projectIds];
    agent.createdAt = this.deps.now();
    // Machine creation is asynchronous and can fail. Don't grant desktop access in the meantime.
    const tools = [...new Set([...agent.tools, ...[...this.ticked].flatMap((c) => CONNECTION_TOOLS[c])])].filter(
      (name) => !this.machine || !/^(?:web_search|video_evidence|browser_view|browser_act|read_document|(?:browser|filesystem)(?:__.*)?)$/.test(name)
    );
    agent.tools = tools.length ? tools : [...DEFAULT_TOOLS];
    if (this.model) agent.model = this.model;
    return agent;
  }

  /** The full form's starting point under "Advanced": everything chosen so far, nothing saved. */
  async preset(): Promise<WizardPreset> {
    const agent = await this.agent(0);
    return {
      agent,
      when: this.when,
      prompt: this.taskPrompt.trim() || this.text.trim(),
      machine: this.machine,
      back: (description, instructions) => {
        if (description === agent.description && instructions === agent.instructions) return;
        if (description !== agent.description) {
          this.setText(description);
          this.step = 1;
        }
        this.edited = { description, instructions };
      },
    };
  }

  /** Saves the agent, then its schedule as a task that runs the description as it. */
  async create(): Promise<Agent> {
    if (this.step !== 3 || this.saved) throw new Error('The agent is saved on the last step.');
    const agent = await this.agent();
    await this.deps.saveAgent(agent);
    if (this.when)
      await this.deps.saveTask(
        scheduleTask(
          agent,
          this.when,
          this.taskPrompt.trim() || this.text.trim(),
          this.deps.newId(),
          this.deps.now(),
          CONNECTIONS.filter((c) => this.chosen.has(c) && this.available(c))
        )
      );
    this.saved = true;
    if (this.machine && this.podmanReady) this.deps.createMachine?.(agent.id);
    return agent;
  }
}

/** Words a short name does not end on, in the interface's languages: articles, prepositions. */
const TRAILING = new Set([
  'a',
  'an',
  'the',
  'of',
  'for',
  'to',
  'and',
  'or',
  'in',
  'on',
  'at',
  'with',
  'by',
  'de',
  'do',
  'da',
  'dos',
  'das',
  'e',
  'o',
  'os',
  'as',
  'um',
  'uma',
  'para',
  'por',
  'com',
  'em',
  'no',
  'na',
  'nos',
  'nas',
  'que',
  'del',
  'la',
  'el',
  'los',
  'las',
  'y',
  'en',
  'con',
  'le',
  'les',
  'du',
  'des',
  'et',
  'au',
  'aux',
  'pour',
  'par',
  'un',
  'une',
  'der',
  'die',
  'das',
  'den',
  'dem',
  'und',
  'für',
  'mit',
  'von',
  'zu',
  'im',
  'am',
  'ein',
  'eine',
]);

/**
 * A short name from a description (change `agent-computer-ux`): the words before the first
 * colon, comma, semicolon, full stop or dash, at most three, without a trailing article or
 * preposition, capitalised. "Navegador web: usa o Chromium…" is "Navegador web", not
 * "Navegador web: usa".
 */
export function suggestName(text: string): string {
  const head = text.trim().split(/\s*[:;,.!?—–]\s*|\s+-\s+/)[0] ?? '';
  const words = head.split(/\s+/).filter(Boolean).slice(0, 3);
  while (words.length > 1 && TRAILING.has(words[words.length - 1]!.toLowerCase())) words.pop();
  const name = words.join(' ');
  return name.charAt(0).toUpperCase() + name.slice(1);
}

/** An agent from the description alone, when no model drafted one. */
export function fromText(text: string, now: string): Agent {
  const name = suggestName(text);
  const firstSentence = text.split(/(?<=[.!?])\s/)[0] ?? text;
  return {
    id: '',
    name,
    avatar: '🤖',
    description: firstSentence.length > 140 ? `${firstSentence.slice(0, 139)}…` : firstSentence,
    instructions: text,
    model: null,
    tools: [],
    skills: [],
    askTools: [],
    think: false,
    fallbackModel: null,
    monthlyBudget: null,
    starters: [],
    libraries: [],
    secrets: [],
    reminder: '',
    createdAt: now,
  };
}
