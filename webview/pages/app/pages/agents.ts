/** The Agents pillar: the workforce overview, an agent's page, and the agent editor. */
import { statusChip } from '../ui/status';
import { modelOptionLabel } from '../core/model-list';
import { api, newId, type Agent, type AgentSpend } from '../core/api';
import type { Classification, ConversationSummary } from '../core/generated/ipc';
import { loadRecordedRunOutputs, openRecordedOutput, recordedChatRuns } from './agent-runs';
import {
  AgentRecordedVisitStore,
  agentRecordedFocusKey,
  agentRecordedToggleKey,
  clearAgentRecordedReturn,
  groupRecordedAgentRuns,
  MAX_AGENT_RUN_CHATS,
  rememberAgentRecordedActivation,
  toggleAgentRecordedRun,
  type AgentRecordedChat,
  type AgentRecordedReturnTarget,
  type AgentRecordedRun,
} from './agent-runs-recorded-model';
import { routineOutputKey } from './recorded-output-strip';
import type { RoutineOutputView } from './recorded-results-model';
import { CLASSIFICATION_LABEL, CLASSIFICATIONS } from '../canvas/classification';
import { wantOrigin } from '../canvas/gallery-model';
import { libraryView } from '../core/library';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { modal, toast } from '../ui/overlay';
import { compactCount } from '../core/format';
import { historyButton } from '../canvas/versions';
import { changed, navigate, state } from '../core/state';
import { openProject } from '../core/project-page';
import { ownerOf, grouped, listScope, projectLabel, projectRuns } from '../core/project-owners';
import { projectFilter } from '../ui/project-switcher';
import { TasksPage } from './tasks';
import { agentMachineRows, agentPanel } from './agentpanel';
import { agentMachine } from './agent-machine';
import { agentDrop, pickAgentFiles } from './agent-files';
import { button, modalHeader, switchInput } from '../ui/ui';
import { agentWizard, LABELS, readiness, setUp } from './agent-wizard';
import { DEFAULT_TOOLS, type WizardPreset } from './agent-wizard-model';
import { toolSuggestions } from './agent-suggestions';
import { agentSchedules } from './agent-schedules';
import { agentState, missingRequirements, spendLabel, spendNote, spentValue, STATE_LABEL } from './agent-status';
import { localTemplate } from './agent-templates';
import { agentName, agentTasksNote, avatar, orgChart, pinnedAgents, reloadAgents, togglePinnedAgent } from './agent-list';
import { call, invoke, reported, shown } from '../core/call';
import { plural } from '../core/plural';
import { TOOL_CHOICES } from './agent-tool-choices';
import { avatarEditor } from '../ui/agent-avatar';
import { avatarPrefix } from '../ui/avatar-text';

/** Every agent under `id`, at every level. */
function reportsUnder(agents: Agent[], id: string): Set<string> {
  const out = new Set<string>();
  const walk = (boss: string) => {
    for (const a of agents) {
      if (a.reportsTo === boss && !out.has(a.id) && a.id !== id) {
        out.add(a.id);
        walk(a.id);
      }
    }
  };
  walk(id);
  return out;
}

/** New agent: the three-step wizard (R6.7), with the full form one click away under "Advanced". */
export function newAgent(template?: Agent, projectId?: string): Promise<void> {
  return agentWizard((preset, saved) => void editAgent(null, preset, undefined, saved), template, projectId);
}

export function editAgent(existing: Agent | null, preset?: WizardPreset, onCreated?: (id: string) => Promise<void>, savedWizard?: () => void): Promise<void> {
  return modal((close) => {
    const base = existing ?? preset?.agent;
    const projects = state.projects.map(({ id, name }) => ({ id, name, box: h('input', { type: 'checkbox', checked: base?.projectIds?.includes(id) }) }));
    const name = h('input', { class: 'input', value: base?.name ?? '', placeholder: 'Researcher' });
    const avatarInput = avatarEditor(base);
    const titleInput = h('input', { class: 'input', value: base?.title ?? '', placeholder: '3D Artist', maxlength: 60 });
    // Its place in the organization: any agent but itself and those under it.
    const under = existing ? reportsUnder(state.agents, existing.id) : new Set<string>();
    const reportsTo = h(
      'select',
      { class: 'input' },
      h('option', { value: '' }, 'Nobody (top level)'),
      ...state.agents.filter((a) => a.id !== existing?.id && !under.has(a.id)).map((a) => h('option', { value: a.id, selected: (existing?.reportsTo ?? '') === a.id }, a.title ? `${a.name} · ${a.title}` : a.name))
    );
    const description = h('input', { class: 'input', value: base?.description ?? '', placeholder: 'Describe this agent in one line' });
    const instructions = h('textarea', { class: 'input textarea', rows: 7, placeholder: 'Who the agent is, how it works and what it must never do.' });
    instructions.value = base?.instructions ?? '';
    const model = h(
      'select',
      { class: 'input' },
      h('option', { value: '' }, onCreated || (existing && ownerOf('agentIds', existing.id)) ? 'Default' : 'The model chosen in the composer'),
      base?.model && !state.models.some((m) => m.reference === base.model) ? h('option', { value: base.model, selected: true }, base.model) : null,
      state.models.map((m) => h('option', { value: m.reference, selected: base?.model === m.reference }, modelOptionLabel(m)))
    );
    // A policy per tool, as open.bot's: allowed, ask first, or blocked.
    const chosen = new Set(base?.tools ?? []);
    const asking = new Set(base?.askTools ?? []);
    const allTools = h('input', { type: 'checkbox', class: 'switch', checked: chosen.size === 0 });
    const toolGrid = h('div', { class: 'tool-grid' });
    const suggestions = toolSuggestions(description, TOOL_CHOICES, Boolean(base?.machine || preset?.machine), (id) => {
      chosen.add(id);
      renderTools();
    });
    const level = (id: string): 'allowed' | 'ask' | 'blocked' => (asking.has(id) ? 'ask' : allTools.checked || chosen.has(id) ? 'allowed' : 'blocked');
    const renderTools = () => {
      suggestions.update(level);
      clear(
        toolGrid,
        TOOL_CHOICES.map((t) => {
          const now = level(t.id);
          const cycle = () => {
            // Allowed → Ask first → Blocked (only when choosing tools) → Allowed.
            if (now === 'allowed') {
              asking.add(t.id);
              chosen.add(t.id);
            } else if (now === 'ask' && !allTools.checked) {
              asking.delete(t.id);
              chosen.delete(t.id);
            } else {
              asking.delete(t.id);
              chosen.add(t.id);
            }
            renderTools();
          };
          return h(
            'button',
            { class: `tool-toggle ${now}${now !== 'blocked' ? ' on' : ''}`, title: now === 'ask' ? 'Asks before every use' : now === 'blocked' ? 'Not available to this agent' : 'Allowed', on: { click: cycle } },
            icon(now === 'allowed' ? 'check' : now === 'ask' ? 'hand' : 'close', 14),
            t.label
          );
        })
      );
    };
    allTools.addEventListener('change', renderTools);
    renderTools();
    const think = h('input', { type: 'checkbox', class: 'switch', checked: base?.think ?? false });
    const codeNetwork = h('input', { type: 'checkbox', class: 'switch', checked: base?.codeNetwork ?? false });
    const manages = h('input', { type: 'checkbox', class: 'switch', checked: base?.canManageAgents ?? false });
    // What its runs leave in Artifacts (R6.8): the report always; its files when asked.
    const keepFiles = h('input', { type: 'checkbox', class: 'switch', checked: base?.keepRunFiles ?? false });
    const resultsClass = h(
      'select',
      { class: 'input', 'aria-label': 'Classification of its results' },
      h('option', { value: '' }, 'As for new artifacts'),
      CLASSIFICATIONS.map((c) => h('option', { value: c, selected: base?.resultsClassification === c }, CLASSIFICATION_LABEL[c]))
    );
    const fallback = h(
      'select',
      { class: 'input' },
      h('option', { value: '' }, 'None'),
      state.models.map((m) => h('option', { value: m.reference, selected: base?.fallbackModel === m.reference }, modelOptionLabel(m)))
    );
    const budget = h('input', { class: 'input', type: 'number', min: '0', step: '0.5', value: base?.monthlyBudget ? String(base.monthlyBudget) : '', placeholder: 'No limit' });
    // Conversation starters, one a line, shown on the agent's new-chat page.
    const reminder = h('input', { class: 'input', value: base?.reminder ?? '', placeholder: 'Always answer in Portuguese; never give legal advice' });
    const starters = h('textarea', { class: 'input textarea', rows: 3, placeholder: "Summarise this week's notes\nDraft a reply to the last email" });
    starters.value = (base?.starters ?? []).join('\n');
    // Its own reference material: libraries it searches before answering.
    const pickedLibraries = new Set(base?.libraries ?? []);
    const libraryList = h('div', { class: 'tool-grid' }, h('small', { class: 'muted' }, 'Loading libraries…'));
    void invoke<{ id: string; name: string; documents: unknown[] }[]>('chat_list_libraries')
      .then((libs) =>
        clear(
          libraryList,
          libs.length
            ? libs.map((l) => {
                const b = h('button', { class: `tool-toggle${pickedLibraries.has(l.id) ? ' allowed on' : ' blocked'}`, title: `${l.documents.length} documents` }, icon(pickedLibraries.has(l.id) ? 'check' : 'library', 14), l.name);
                b.addEventListener('click', () => {
                  if (pickedLibraries.has(l.id)) pickedLibraries.delete(l.id);
                  else pickedLibraries.add(l.id);
                  const on = pickedLibraries.has(l.id);
                  b.className = `tool-toggle${on ? ' allowed on' : ' blocked'}`;
                  b.replaceChildren(icon(on ? 'check' : 'library', 14), l.name);
                });
                return b;
              })
            : h('small', { class: 'muted' }, 'Create a library under Libraries to give this agent reference material.')
        )
      )
      .catch(() => clear(libraryList));
    // Vault secrets it may use (Settings → Agents and automation → Vault); "everywhere" ones need no pick.
    const pickedSecrets = new Set(base?.secrets ?? []);
    const secretList = h('div', { class: 'tool-grid' }, h('small', { class: 'muted' }, 'Loading the vault…'));
    void invoke<{ name: string; description: string; everywhere: boolean }[]>('chat_vault_list')
      .then((all) =>
        clear(
          secretList,
          all.length
            ? all.map((s) => {
                if (s.everywhere) return h('span', { class: 'tool-toggle allowed on', title: 'Every chat and agent can use this one' }, icon('check', 14), `${s.name} (everywhere)`);
                const paint = (b: HTMLElement) => {
                  const on = pickedSecrets.has(s.name);
                  b.className = `tool-toggle${on ? ' allowed on' : ' blocked'}`;
                  b.replaceChildren(icon(on ? 'check' : 'key', 14), s.name);
                };
                const b = h('button', { title: s.description || s.name });
                paint(b);
                b.addEventListener('click', () => {
                  if (pickedSecrets.has(s.name)) pickedSecrets.delete(s.name);
                  else pickedSecrets.add(s.name);
                  paint(b);
                });
                return b;
              })
            : h('small', { class: 'muted' }, 'The vault is empty. Add API tokens under Settings → Agents and automation → Vault, then pick the ones this agent may use.')
        )
      )
      .catch(() => clear(secretList));
    // A group (LobeHub): other agents as members, and how they work on each request.
    const pickedMembers: string[] = [...(base?.members ?? [])];
    const memberList = h('div', { class: 'tool-grid' });
    const paintMembers = () =>
      clear(
        memberList,
        state.agents.filter((a) => a.id !== existing?.id && !a.members?.length).length
          ? state.agents
              .filter((a) => a.id !== existing?.id && !a.members?.length)
              .map((a) => {
                const at = pickedMembers.indexOf(a.id);
                return h(
                  'button',
                  {
                    class: `tool-toggle${at >= 0 ? ' allowed on' : ' blocked'}`,
                    title: a.description,
                    on: {
                      click: () => {
                        if (at >= 0) pickedMembers.splice(at, 1);
                        else pickedMembers.push(a.id);
                        paintMembers();
                      },
                    },
                  },
                  at >= 0 ? h('span', { class: 'member-order' }, String(at + 1)) : icon('plus', 14),
                  `${avatarPrefix(a.avatar)}${a.name}`
                );
              })
          : h('small', { class: 'muted' }, 'Make two or more agents first; a group hands each request to them.')
      );
    paintMembers();
    const groupMode = h(
      'select',
      { class: 'input' },
      [
        ['parallel', 'All at once, each on its own'],
        ['sequential', 'One after another, building on each other'],
        ['debate', 'Debate: answer, then respond to each other'],
      ].map(([v, l]) => h('option', { value: v, selected: (base?.groupMode || 'parallel') === v }, l))
    );
    // When it runs: its scheduled tasks, or the schedule the wizard found for a new agent.
    const plan = agentSchedules(existing, preset ?? null);
    const schedules = plan.el;
    const error = h('p', { class: 'error-text' });
    const save = async () => {
      try {
        const id = existing?.id ?? preset?.agent.id ?? newId();
        state.agents = await api.saveAgent({
          id,
          projectIds: projects.filter((p) => p.box.checked).map((p) => p.id),
          name: name.value.trim(),
          title: titleInput.value.trim(),
          avatar: avatarInput.value.trim(),
          description: description.value.trim(),
          instructions: instructions.value.trim(),
          model: model.value || null,
          tools: allTools.checked ? [] : chosen.size ? [...chosen] : [...DEFAULT_TOOLS],
          askTools: [...asking],
          skills: base?.skills ?? [],
          think: think.checked,
          fallbackModel: fallback.value || null,
          monthlyBudget: Number(budget.value) > 0 ? Number(budget.value) : null,
          starters: starters.value
            .split('\n')
            .map((l) => l.trim())
            .filter(Boolean)
            .slice(0, 8),
          reminder: reminder.value.trim(),
          libraries: [...pickedLibraries],
          secrets: [...pickedSecrets],
          members: pickedMembers.filter((id) => state.agents.some((a) => a.id === id)),
          groupMode: pickedMembers.length ? groupMode.value : '',
          codeNetwork: codeNetwork.checked,
          canManageAgents: manages.checked,
          keepRunFiles: keepFiles.checked,
          resultsClassification: (resultsClass.value || undefined) as Classification | undefined,
          reportsTo: reportsTo.value || undefined,
          createdAt: existing?.createdAt ?? new Date().toISOString(),
        });
        const saved = state.agents.find((a) => a.id === id);
        if (saved && onCreated) await onCreated(id);
        if (saved) await plan.savePending(saved);
        changed();
        toast(existing ? 'Agent saved.' : `${name.value.trim()} joined your workforce.`);
        close();
        savedWizard?.();
      } catch (e) {
        error.textContent = String(e);
      }
    };
    const remove = existing
      ? h(
          'button',
          {
            class: 'btn btn-danger',
            on: {
              click: async () => {
                const choice = await confirmDeleteAgent(existing);
                if (!choice) return;
                state.agents = await api.deleteAgent(existing.id, choice.keepTasks);
                changed();
                close();
                navigate({ kind: 'page', page: 'agents' });
              },
            },
          },
          'Delete'
        )
      : null;
    return h(
      'div',
      { class: 'dialog-small wide agent-editor' },
      modalHeader(existing ? `Edit ${existing.name}` : 'New agent', close, { flush: true }),
      // What everyone needs (report 03 n.º 18); the rest is under "Advanced".
      h('div', { class: 'freq-row' }, h('div', { class: 'grow' }, h('label', { class: 'field-label' }, 'Name'), name), h('div', {}, h('label', { class: 'field-label' }, 'Avatar'), avatarInput.el)),
      h('label', { class: 'field-label' }, 'What it does'),
      description,
      suggestions.el,
      h('label', { class: 'field-label' }, 'Instructions'),
      instructions,
      projects.length
        ? h(
            'details',
            {},
            h('summary', {}, 'Projects'),
            projects.map(({ name, box }) => h('label', { class: 'wizard-when' }, box, h('span', { class: 'no-translate' }, name)))
          )
        : null,
      h('div', { class: 'setting-row' }, h('div', {}, h('strong', {}, 'All tools'), h('small', { class: 'muted' }, 'Click a tool to cycle: allowed, ask first, blocked. Turn off to block what you do not pick.')), allTools),
      toolGrid,
      h('label', { class: 'field-label' }, 'When it runs'),
      schedules,
      h(
        'details',
        { class: 'agent-advanced' },
        h('summary', {}, 'Advanced'),
        h('label', { class: 'field-label', title: 'Its role in the team, shown next to its name. It sets its responsibilities: the agent takes on what the role owns.' }, 'Title'),
        titleInput,
        h('label', { class: 'field-label', title: 'Its manager in your organization of agents' }, 'Reports to'),
        reportsTo,
        h(
          'div',
          { class: 'freq-row' },
          h('div', { class: 'grow' }, h('label', { class: 'field-label' }, 'Model'), model),
          h('div', { class: 'grow' }, h('label', { class: 'field-label', title: 'Used when the main model fails: a provider down, a plan out of credit' }, 'Backup model'), fallback)
        ),
        h('label', { class: 'field-label' }, 'Monthly budget (US dollars)'),
        budget,
        h('div', { class: 'setting-row' }, h('div', {}, h('strong', {}, 'Think longer'), h('small', { class: 'muted' }, 'Use extended reasoning by default, where the model supports it.')), think),
        h(
          'div',
          { class: 'setting-row' },
          h('div', {}, h('strong', {}, 'Internet for its code'), h('small', { class: 'muted' }, 'Its code keeps its own files and packages across its chats. Allow the network there to install packages (pip, npm) or download data.')),
          codeNetwork
        ),
        h(
          'div',
          { class: 'setting-row' },
          h(
            'div',
            {},
            h('strong', {}, 'Builds its own team'),
            h(
              'small',
              { class: 'muted' },
              'A manager agent: it can create agents under it, each with a name, personality, rules, model and tools of its own, then change or remove them. It can only give tools it has, and only change agents under it.'
            )
          ),
          manages
        ),
        h(
          'div',
          { class: 'setting-row' },
          h('div', {}, h('strong', {}, 'Keep the files its runs write'), h('small', { class: 'muted' }, 'Each run of its tasks saves a report in Artifacts. Turn this on to also keep the text files a run writes there.')),
          keepFiles
        ),
        h('label', { class: 'field-label', title: 'Confidential and Restricted results stay on this computer: only a model here reads them.' }, 'Classification of its results'),
        resultsClass,
        h('label', { class: 'field-label', title: 'Added to your newest message on every request, so long chats do not drift from it' }, 'Reminder on every turn'),
        reminder,
        h('label', { class: 'field-label' }, 'Chat starters (one a line)'),
        starters,
        h('label', { class: 'field-label', title: 'The agent searches these before answering and cites what it uses' }, 'Libraries'),
        libraryList,
        h('label', { class: 'field-label', title: 'Given to its shell commands, code and your own tools as environment variables; the model sees only the names' }, 'Secrets from the vault'),
        secretList,
        h('label', { class: 'field-label', title: 'Pick members to make this agent a group: it hands each request to them, in the order picked, then answers from what they report' }, 'Group members (optional)'),
        memberList,
        h('label', { class: 'field-label' }, 'How the members work'),
        groupMode
      ),
      error,
      h(
        'div',
        { class: 'dialog-actions' },
        remove,
        existing
          ? historyButton('agents', existing.id, (v) => {
              const text = (k: string) => (typeof v[k] === 'string' ? (v[k] as string) : '');
              name.value = text('name');
              avatarInput.value = text('avatar');
              description.value = text('description');
              instructions.value = text('instructions');
              starters.value = Array.isArray(v.starters) ? (v.starters as string[]).join('\n') : '';
              think.checked = v.think === true;
            })
          : null,
        h('span', { class: 'spacer' }),
        h(
          'button',
          {
            class: 'btn btn-secondary',
            on: {
              click: () => {
                preset?.back?.(description.value, instructions.value);
                close();
              },
            },
          },
          savedWizard ? 'Back' : 'Cancel'
        ),
        h('button', { class: 'btn btn-primary', on: { click: () => void save() } }, existing ? 'Save' : 'Create agent')
      )
    );
  }, false);
}

/**
 * Asks before deleting an agent. Its scheduled tasks go with it by default (they would run as an
 * agent that no longer exists); a checkbox keeps them, the owner's rule for a choice with two
 * valid answers. Its machine always goes with it (R6.3), and the dialog says so. `null` when
 * cancelled.
 */
async function confirmDeleteAgent(agent: Agent): Promise<{ keepTasks: boolean } | null> {
  const tasks = (await api.tasks().catch(() => [])).filter((t) => t.agentId === agent.id).length;
  const keep = h('input', { type: 'checkbox' });
  let ok = false;
  await modal(
    (close) =>
      h(
        'div',
        { class: 'dialog-small' },
        h('h2', {}, 'Delete agent?'),
        h('p', { class: 'muted' }, `${agent.name} and its settings will be removed. Its chats stay.`),
        tasks ? h('p', { class: 'muted' }, agentTasksNote(tasks)) : null,
        agent.machine ? h('p', { class: 'muted' }, 'Its machine and the files in it are destroyed too.') : null,
        tasks ? h('label', { class: 'agent-delete-keep' }, keep, h('span', {}, 'Keep its routines')) : null,
        h(
          'div',
          { class: 'dialog-actions' },
          h('button', { class: 'btn btn-secondary', on: { click: close } }, 'Cancel'),
          h(
            'button',
            {
              class: 'btn btn-danger',
              on: {
                click: () => {
                  ok = true;
                  close();
                },
              },
            },
            'Delete'
          )
        )
      ),
    false
  );
  return ok ? { keepTasks: keep.checked } : null;
}

/** The workforce: every agent, what each is doing, and ready-made ones to add. */
export class AgentsPage {
  readonly el = h('div', { class: 'page' });
  readonly key = listScope() ? `page:agents:${listScope()}` : 'page:agents';
  private grid = h('div', { class: 'agent-grid' });
  private templates = h('div', { class: 'agent-grid' });
  /** The organization chart: who reports to whom, with titles. Hidden while nobody reports to anyone. */
  private chart = h('div', { class: 'org-chart' });
  private chartSection = h('section', { class: 'org-section' }, h('div', { class: 'section-title' }, 'Organization'), this.chart);
  private spend: Record<string, AgentSpend> = {};

  constructor() {
    const create = h('button', { class: 'btn btn-primary' }, icon('plus', 16), 'New agent');
    create.addEventListener('click', () => void newAgent());
    // Agents travel as one file: settings, notebook and their own skills.
    const importBtn = h('button', { class: 'btn btn-secondary' }, icon('upload', 15), 'Import');
    importBtn.addEventListener('click', async () => {
      try {
        const name = await call<string | null>('chat_import_agent');
        if (name) {
          await reported(reloadAgents());
          toast(`Added ${name}.`);
        }
      } catch {
        // Already shown.
      }
    });
    // The orchestrator (Osaurus): new chats go to the agent that fits them.
    const routing = switchInput(
      false,
      (on) =>
        void call<boolean>('chat_agent_routing', { enabled: on })
          .then((now) => toast(now ? 'New chats now go to the agent that fits them best.' : 'New chats stay with the general assistant.'))
          .catch(shown)
    );
    void invoke<boolean>('chat_agent_routing', { enabled: null })
      .then((on) => {
        routing.checked = on;
      })
      .catch(() => undefined);
    this.el.append(
      h(
        'header',
        { class: 'page-header' },
        h('div', {}, h('h1', {}, 'Your agents'), h('p', { class: 'muted' }, 'A workforce of assistants with their own instructions, tools and routines. Chat with one, or give it routines that run on their own.')),
        h('div', { class: 'page-actions' }, importBtn, create)
      ),
      h(
        'div',
        { class: 'setting-row routing-row' },
        h('div', {}, h('strong', {}, 'Route new chats to agents'), h('small', { class: 'muted' }, 'When a new chat clearly fits one of your agents, it goes to that agent, and the chat says so. A quick question to the fast model decides.')),
        routing
      ),
      projectFilter(),
      this.chartSection,
      this.grid,
      h('div', { class: 'section-title' }, 'Add a ready-made agent'),
      this.templates
    );
    void api.agentTemplates().then((templates) => {
      clear(
        this.templates,
        templates
          .map(localTemplate)
          .map((t) =>
            h(
              'button',
              { class: 'agent-card template', on: { click: () => void newAgent(t) } },
              h('div', { class: 'agent-card-head' }, avatar(t, 'large'), h('div', {}, h('strong', {}, t.name), h('small', { class: 'muted' }, t.description))),
              h('span', { class: 'btn btn-link btn-sm' }, icon('plus', 14), 'Add')
            )
          )
      );
    });
    void reloadAgents();
    void api.agentSpend().then((spend) => {
      this.spend = spend;
      this.update();
    });
    this.update();
  }

  update() {
    const buckets = grouped(orgOrder(state.agents), 'agentIds', listScope());
    const visible = buckets.flatMap(([, items]) => items);
    if (!visible.length) {
      this.chartSection.hidden = true;
      clear(this.grid, h('div', { class: 'empty-state wide' }, h('div', { class: 'empty-icon' }, icon('sparkle', 22)), h('h3', {}, 'No agents yet'), h('p', { class: 'muted' }, 'Create an agent or choose one below.')));
      return;
    }
    const byId = new Map(visible.map((a) => [a.id, a]));
    const tree = orgChart(visible, agentDrop);
    this.chartSection.hidden = !tree;
    clear(this.chart, tree);
    clear(
      this.grid,
      buckets.flatMap(([p, items]) => [
        h('h2', { class: 'section-title wide' }, projectLabel(p)),
        ...items.map((agent) => {
          const runs = (p ? projectRuns(p, state.conversations) : state.conversations).filter((c) => c.agentId === agent.id);
          const busy = runs.some((c) => state.live.has(c.id) && !state.live.get(c.id)?.error);
          const waiting = runs.some((c) => state.live.get(c.id)?.question || state.approvals.some((r) => r.conversation_id === c.id)) || state.scheduledTasks.some((t) => t.agentId === agent.id && t.needsYou);
          const status = agentState(agent, busy, state.scheduledTasks);
          const unread = runs.filter((c) => c.unread).length;
          const boss = agent.reportsTo ? byId.get(agent.reportsTo) : undefined;
          const team = visible.filter((a) => a.reportsTo === agent.id).length;
          return h(
            'button',
            { class: 'agent-card', 'data-return-row': agent.id, on: { ...agentDrop(agent.id), click: () => navigate({ kind: 'agent', id: agent.id }) } },
            h(
              'div',
              { class: 'agent-card-head' },
              avatar(agent, 'large'),
              h(
                'div',
                {},
                h('strong', {}, ...agentName(agent), agent.members?.length ? h('span', { class: 'tag' }, `Group · ${agent.members.length}`) : null, agent.canManageAgents ? h('span', { class: 'tag' }, `Manages ${team}`) : null),
                h('small', { class: 'muted' }, agent.description || 'No description'),
                boss ? h('small', { class: 'muted agent-reports-to' }, icon('forward', 12), `Reports to ${boss.title ? `${boss.name} · ${boss.title}` : boss.name}`) : null
              )
            ),
            h(
              'div',
              { class: 'agent-card-foot' },
              waiting ? statusChip('needsYou') : status.kind === 'ready' ? h('span', { class: 'status-badge' }, STATE_LABEL.ready) : statusChip(status.kind),
              status.next ? h('span', { class: 'muted' }, h('span', {}, 'Next run:'), ' ', h('span', {}, status.next)) : null,
              h('span', { class: 'muted' }, plural(runs.length, { one: '{0} chat', other: '{0} chats' })),
              spendLabel(this.spend[agent.id], agent) ? h('span', { class: 'muted' }, spendLabel(this.spend[agent.id], agent)) : null,
              unread ? h('span', { class: 'badge' }, `${unread} new`) : null
            )
          );
        }),
      ])
    );
  }
}

/** Agents as an organization chart reads: each manager followed by the agents under it. */
export function orgOrder(agents: Agent[]): Agent[] {
  const ids = new Set(agents.map((a) => a.id));
  const under = (id: string | null) => agents.filter((a) => (id === null ? !a.reportsTo || !ids.has(a.reportsTo) : a.reportsTo === id)).sort((a, b) => a.createdAt.localeCompare(b.createdAt));
  const out: Agent[] = [];
  const seen = new Set<string>();
  const walk = (list: Agent[]) => {
    for (const a of list) {
      if (seen.has(a.id)) continue;
      seen.add(a.id);
      out.push(a);
      walk(under(a.id));
    }
  };
  walk(under(null));
  // Anything left (a loop in a hand-edited file) still shows.
  return out.concat(agents.filter((a) => !seen.has(a.id)));
}

const agentRecordedVisits = new AgentRecordedVisitStore();

function agentRunBar(root: ParentNode, runKey: string): HTMLElement | null {
  for (const bar of root.querySelectorAll<HTMLElement>('[data-recorded-run-key]')) {
    if (bar.dataset.recordedRunKey === runKey) return bar;
  }
  return null;
}

function agentChatRow(root: ParentNode, chatId: string): HTMLButtonElement | null {
  for (const row of root.querySelectorAll<HTMLButtonElement>('[data-chat-row]')) {
    if (row.dataset.chatRow === chatId) return row;
  }
  return null;
}

function restoreAgentRecordedFocus(root: ParentNode, target: AgentRecordedReturnTarget): boolean {
  const bar = agentRunBar(root, target.runKey);
  if (bar) {
    const buttons = [...bar.querySelectorAll<HTMLButtonElement>('button[data-result-key]')];
    const key = agentRecordedFocusKey(target.resultKey, buttons.map((button) => button.dataset.resultKey!).filter(Boolean), agentRecordedToggleKey(target.runKey));
    const button = key ? buttons.find((candidate) => candidate.dataset.resultKey === key) : null;
    if (button) {
      button.focus({ preventScroll: true });
      return true;
    }
  }
  const row = agentChatRow(root, target.chatId);
  if (!row) return false;
  row.focus({ preventScroll: true });
  return true;
}

function agentRecordedFocusSnapshot(active: Element | null, root: HTMLElement): AgentRecordedReturnTarget | null {
  if (!(active instanceof HTMLElement) || !root.contains(active)) return null;
  const bar = active.closest<HTMLElement>('[data-recorded-run-key]');
  const runKey = bar?.dataset.recordedRunKey;
  const chatId = bar?.dataset.chatId;
  const resultKey = active.dataset.resultKey;
  return bar && runKey && chatId && resultKey ? { runKey, chatId, resultKey } : null;
}

/** One agent: start a conversation with it, see its runs, and manage its tasks. */
export class AgentPage {
  readonly el = h('div', { class: 'page agent-page' });
  readonly key: string;
  /** The exact history object owns expansion and return focus for this page. */
  readonly historyEntry = state.view;
  private disposed = false;
  private visitState = agentRecordedVisits.get(this.historyEntry);
  private returnFocus = this.savedAgentReturnFocus();
  private returnFocusTimer: ReturnType<typeof setTimeout> | null = null;
  private returnFocusListening = false;
  private readonly returnFocusListener = () => this.cancelAgentReturnFocus(true);
  private runs = h('div', { class: 'run-list' });
  private head = h('header', { class: 'page-header' });
  private stats = h('div', { class: 'agent-stats' });
  private requirements = h('div', { class: 'page-actions' });
  private requirementsKey = '';

  private async checkRequirements(agent: Agent) {
    const missing = missingRequirements(agent, await readiness());
    clear(
      this.requirements,
      missing.map((c) =>
        h(
          'button',
          {
            class: 'btn btn-secondary btn-sm',
            on: {
              click: async () => {
                await setUp(c);
                await this.checkRequirements(agent);
              },
            },
          },
          icon(LABELS[c].icon, 15),
          LABELS[c].name,
          ' · ',
          'Connect'
        )
      )
    );
    this.requirements.hidden = !missing.length;
  }
  private spend: AgentSpend | undefined;
  /** Recorded invocations for the current bounded chat set, grouped by chat. */
  private recordedChats: AgentRecordedChat[] = [];
  private recordedChatKey = '';
  private recordedRequest = 0;
  private recordedStatus: 'idle' | 'loading' | 'ready' | 'error' = 'idle';

  constructor(
    private id: string,
    private onChat: (agentId: string) => void
  ) {
    this.key = `agent:${id}`;
    const tasks = new TasksPage(id, (all) => {
      state.scheduledTasks = all;
      this.update();
    });
    tasks.el.classList.add('embedded');
    this.el.append(this.head, this.requirements, this.stats, agentMachine(id, agentMachineRows(id)), agentPanel(id, { machineRows: false }), h('div', { class: 'section-title' }, 'Recent chats'), this.runs, tasks.el);
    void api.agentSpend().then((spend) => {
      this.spend = spend[id];
      this.update();
    });
    this.update();
  }

  dispose() {
    this.saveAgentVisit();
    this.disposed = true;
    this.cancelAgentReturnFocus(false);
    this.recordedRequest += 1;
  }

  private saveAgentVisit() {
    agentRecordedVisits.set(this.historyEntry, this.visitState);
  }

  private savedAgentReturnFocus(): AgentRecordedReturnTarget | null {
    const target = this.visitState.returnTarget;
    return target ? { ...target } : null;
  }

  private armAgentReturnFocus() {
    if (!this.returnFocus || this.returnFocusListening || this.disposed) return;
    document.addEventListener('keydown', this.returnFocusListener, true);
    document.addEventListener('pointerdown', this.returnFocusListener, true);
    this.returnFocusListening = true;
  }

  private disarmAgentReturnFocus() {
    if (!this.returnFocusListening) return;
    document.removeEventListener('keydown', this.returnFocusListener, true);
    document.removeEventListener('pointerdown', this.returnFocusListener, true);
    this.returnFocusListening = false;
  }

  private clearAgentReturnFocusTimer() {
    if (this.returnFocusTimer === null) return;
    clearTimeout(this.returnFocusTimer);
    this.returnFocusTimer = null;
  }

  private cancelAgentReturnFocus(clearSaved: boolean) {
    this.returnFocus = null;
    this.clearAgentReturnFocusTimer();
    this.disarmAgentReturnFocus();
    if (clearSaved && this.visitState.returnTarget) {
      this.visitState = clearAgentRecordedReturn(this.visitState);
      this.saveAgentVisit();
    }
  }

  private noteAgentRecordedActivation(run: AgentRecordedRun, view: RoutineOutputView) {
    this.cancelAgentReturnFocus(false);
    this.visitState = rememberAgentRecordedActivation(this.visitState, run.key, run.identity.chatId, routineOutputKey(view.output));
    this.saveAgentVisit();
    openRecordedOutput(run, view);
  }

  private toggleRecordedRun(run: AgentRecordedRun) {
    this.cancelAgentReturnFocus(false);
    this.visitState = toggleAgentRecordedRun(this.visitState, run.key);
    this.saveAgentVisit();
  }

  private scheduleAgentReturnFocus() {
    if (!this.returnFocus || this.disposed) return;
    this.armAgentReturnFocus();
    if (this.returnFocusTimer !== null) return;
    this.returnFocusTimer = setTimeout(() => {
      this.returnFocusTimer = setTimeout(() => {
        this.returnFocusTimer = null;
        this.restoreAgentReturnFocus();
      }, 0);
    }, 0);
  }

  private restoreAgentReturnFocus() {
    const target = this.returnFocus;
    if (!target || this.disposed || this.historyEntry !== state.view) return;
    if (this.recordedStatus === 'idle' || this.recordedStatus === 'loading') return;
    if (this.recordedStatus === 'error' || !this.el.isConnected) {
      if (!this.el.isConnected && this.recordedStatus !== 'error') {
        this.scheduleAgentReturnFocus();
        return;
      }
      this.returnFocus = null;
      this.disarmAgentReturnFocus();
      return;
    }
    restoreAgentRecordedFocus(this.runs, target);
    this.returnFocus = null;
    this.disarmAgentReturnFocus();
  }

  /** Load once per visible chat set and ignore responses from an older set. */
  private syncRecordedRuns(runs: readonly ConversationSummary[]) {
    const key = JSON.stringify([this.id, runs.map((chat) => ({ id: chat.id, confidential: chat.confidential })).sort((a, b) => (a.id < b.id ? -1 : a.id > b.id ? 1 : 0))]);
    if (key === this.recordedChatKey) return;
    this.recordedChatKey = key;
    const request = ++this.recordedRequest;
    this.recordedChats = [];
    if (!runs.length) {
      this.recordedStatus = 'ready';
      return;
    }
    this.recordedStatus = 'loading';
    void loadRecordedRunOutputs(this.id, runs)
      .then((results) => {
        if (request !== this.recordedRequest || key !== this.recordedChatKey) return;
        this.recordedChats = groupRecordedAgentRuns(this.id, runs, results);
        this.recordedStatus = 'ready';
        this.update();
      })
      .catch(() => {
        if (request !== this.recordedRequest || key !== this.recordedChatKey) return;
        this.recordedChats = [];
        this.recordedStatus = 'error';
        this.update();
      });
  }

  update() {
    if (this.disposed) return;
    const agent = state.agents.find((a) => a.id === this.id);
    if (!agent) {
      clear(this.head, h('h1', {}, 'Agent not found'));
      return;
    }
    const owner = ownerOf('agentIds', agent.id);
    const key = JSON.stringify([agent.tools, !!agent.machine]);
    if (key !== this.requirementsKey) {
      this.requirementsKey = key;
      void this.checkRequirements(agent);
    }
    const schedule = agentState(agent, false, state.scheduledTasks);
    const chat = h('button', { class: 'btn btn-primary', title: `Chat with ${agent.name}` }, icon('chat', 16), 'Chat');
    chat.addEventListener('click', () => {
      if (owner) void import('./project-delegate').then(({ delegate }) => delegate(owner, agent));
      else this.onChat(agent.id);
    });
    // Its runs' reports and files, in the gallery (R6.8).
    const results = h('button', { class: 'btn btn-secondary', title: 'What its runs made: their reports, in Artifacts' }, icon('files', 15), 'Results');
    results.addEventListener('click', () => {
      wantOrigin(`agent:${agent.id}`);
      navigate(libraryView('artifacts'));
    });
    const edit = h('button', { class: 'btn btn-secondary' }, icon('edit', 15), 'Edit');
    edit.addEventListener('click', () => void editAgent(agent));
    const exportBtn = h('button', { class: 'btn btn-secondary', title: 'Save this agent, its notebook and its skills as one file' }, icon('download', 15), 'Export');
    exportBtn.addEventListener(
      'click',
      () =>
        void call<boolean>('chat_export_agent', { id: agent.id })
          .then((saved) => saved && toast('Agent exported.'))
          .catch(shown)
    );
    clear(
      this.head,
      owner ? button({ label: projectLabel(owner), onClick: () => openProject(owner.id, 'agents') }) : null,
      h(
        'div',
        { class: 'agent-title', on: agentDrop(agent.id) },
        avatar(agent, 'large'),
        h(
          'div',
          {},
          h('h1', {}, ...agentName(agent)),
          h('p', {}, agent.description || agent.instructions.split('\n')[0]),
          h('small', { class: 'muted' }, icon('clock', 14), schedule.next ? 'Next run:' : schedule.kind === 'ready' ? 'Only when you ask.' : 'Scheduled', ' ', schedule.next)
        )
      ),
      h(
        'div',
        { class: 'page-actions' },
        results,
        exportBtn,
        h(
          'button',
          {
            class: 'btn btn-secondary',
            title: 'Pinned agents are in the sidebar, one click from a new chat',
            on: {
              click: (e: MouseEvent) => {
                togglePinnedAgent(agent.id);
                (e.currentTarget as HTMLElement).replaceChildren(icon('pin', 15), pinnedAgents().includes(agent.id) ? 'Unpin' : 'Pin');
                changed();
              },
            },
          },
          icon('pin', 15),
          pinnedAgents().includes(agent.id) ? 'Unpin' : 'Pin'
        ),
        edit,
        h('button', { class: 'btn btn-secondary', on: { click: () => pickAgentFiles(agent.id) } }, icon('file', 15), 'Use with…'),
        chat
      )
    );
    const stat = (value: string, label: string, note = '') =>
      h('div', { class: 'agent-stat', title: note || undefined }, h('strong', {}, value), h('small', { class: 'muted' }, label), note ? h('small', { class: 'muted agent-stat-note' }, note) : null);
    const s = this.spend;
    clear(
      this.stats,
      stat(String(s?.runs ?? 0), 'chats this month'),
      stat(compactCount(s?.tokens ?? 0), 'tokens this month'),
      stat(spentValue(s), agent.monthlyBudget ? `of $${agent.monthlyBudget.toFixed(2)} budget` : 'spent this month', spendNote(s)),
      agent.model
        ? stat(agent.model.split('/').pop()!, agent.fallbackModel ? `model · backup ${agent.fallbackModel.split('/').pop()}` : 'model')
        : stat('Chat’s model', agent.fallbackModel ? `backup ${agent.fallbackModel.split('/').pop()}` : 'the one chosen in the chat')
    );
    const runs = (owner ? projectRuns(owner, state.conversations) : state.conversations).filter((c) => c.agentId === this.id).slice(0, MAX_AGENT_RUN_CHATS);
    this.syncRecordedRuns(runs);
    const recordedByChat = new Map(this.recordedChats.map((group) => [group.chatId, group.runs]));
    const focused = document.activeElement;
    const runFocus = agentRecordedFocusSnapshot(focused, this.runs);
    if (runFocus) this.cancelAgentReturnFocus(false);
    const rows = runs.flatMap((chat) =>
      recordedChatRuns(chat, recordedByChat.get(chat.id) ?? [], {
        expanded: new Set(this.visitState.expanded),
        onToggle: (run) => this.toggleRecordedRun(run),
        onOpen: (run, view) => this.noteAgentRecordedActivation(run, view),
      })
    );
    const recordedNote = this.recordedStatus === 'loading' ? h('p', { class: 'muted empty-line' }, 'Loading…') : this.recordedStatus === 'error' ? h('p', { class: 'muted empty-line' }, 'Activity history unavailable') : null;
    clear(this.runs, runs.length ? [...rows, recordedNote] : h('p', { class: 'muted empty-line' }, `No chats with ${agent.name} yet.`));
    if (runFocus) restoreAgentRecordedFocus(this.runs, runFocus);
    this.scheduleAgentReturnFocus();
  }
}
