/** Explicit project delegation. The normal chat queue and worktree approval still own execution. */
import { api, newId, type Project } from '../core/api';
import { reported, shown, attempted, invoke } from '../core/call';
import { CODE_FAILURES } from '../chat/code-failures';
import type { Agent, CodeTask } from '../core/generated/ipc';
import { projectTargets, projectLabel } from '../core/project-owners';
import { openProject } from '../core/project-page';
import { state, navigate, openCreatedTask } from '../core/state';
import { repositoryModel, resolveExecution } from '../chat/project-execution';
import { availableAgents, runBySelect } from '../chat/task-agent';
import { refreshConversations } from '../chat/send';
import { openSettings } from '../settings/index';
import { h } from '../ui/h';
import { modal } from '../ui/overlay';
import { button, field } from '../ui/ui';
import { fromText } from './agent-wizard-model';
import { editAgent } from './agent-actions';

export function newRole(p: Project, created: (id: string) => Promise<void>) {
  const examples = [
    { name: 'Developer', model: 'profile/smart', tools: ['filesystem', 'bash'] },
    { name: String('Web researcher'), model: 'profile/balanced', tools: ['web_search', 'browser'] },
    { name: String('Reviewer'), model: 'profile/smart', tools: ['update_plan'] },
  ];
  void modal((close) =>
    h(
      'div',
      { class: 'dialog-small task-new-dialog' },
      h('h2', {}, projectLabel(p)),
      examples.map((e) =>
        button({
          label: e.name,
          onClick: () => {
            close();
            const agent = { ...fromText(e.name, new Date().toISOString()), ...e, title: e.name, id: newId() };
            void editAgent(null, { agent, when: null, prompt: '' }, created);
          },
        })
      )
    )
  );
}

export async function delegate(p: Project, role: Agent, brief?: string, projectTaskId?: string, review?: { task: CodeTask; revision: string }) {
  const { choices, selected } = projectTargets(p, state.repos);
  const [profiles, adapters] = await Promise.all([api.modelProfiles().catch(() => null), availableAgents()]);
  const models = state.models;
  let busy = false;
  await modal(
    (close) => {
      const request = h('textarea', { class: 'input textarea', rows: 4, 'aria-label': 'Request', placeholder: 'What should the agent do?' });
      request.value = brief ?? '';
      const code = h('input', { type: 'checkbox', checked: !review && (brief !== undefined || role.title === 'Developer') });
      const repo = h(
        'select',
        { class: 'input', 'aria-label': 'Which repository?' },
        h('option', { value: '' }, 'Which repository?'),
        choices.map((r) => h('option', { value: r.id, title: r.path }, choices.some((other) => other !== r && other.name === r.name) ? `${r.name} · ${r.id.slice(0, 8)}` : r.name))
      );
      repo.value = selected;
      const model = h(
        'select',
        { class: 'input' },
        h('option', { value: '' }, 'Default'),
        models.filter((m) => m.tools && !['acp', 'agentcli', 'auto'].includes(m.vendor)).map((m) => h('option', { value: m.reference }, m.name))
      );
      const runner = runBySelect(adapters, null);
      const effective = () => {
        const target = review?.task.repoId ?? (code.checked ? repo.value : '');
        const fallback = (target && repositoryModel(p.id, target).get()) || state.defaultModel;
        return !role.machine && !role.members?.length && profiles && resolveExecution(model.value, role.model, fallback, profiles, models, runner.value);
      };
      const preview = h('p', { role: 'status' });
      const provider = h('span');
      const settings = button({ label: 'Open Settings → Model', onClick: () => void openSettings('model', 'providers-and-api-keys') });
      const link = button({
        label: 'Add a repository',
        onClick: () => {
          close();
          openProject(p.id, 'code');
        },
      });
      const submit = button({ label: 'Send', variant: 'primary', onClick: () => void start() });
      const update = () => {
        const ref = effective();
        provider.textContent = ref ? ref.split('/')[0]! : 'Default';
        preview.textContent = ref ? ['Cortex', ref].join(' · ') : 'This agent or model cannot limit access to this project.';
        for (const input of [request, code, repo, model, runner]) input.disabled = busy;
        settings.hidden = !!ref;
        repo.hidden = !code.checked;
        link.hidden = !code.checked || !!choices.length;
        submit.disabled = busy || !ref || !request.value.trim() || (code.checked && !repo.value);
      };
      let task: CodeTask | undefined;
      const start = async () => {
        const ref = effective();
        if (!ref || busy || submit.disabled) return;
        busy = true;
        update();
        const text = request.value.trim();
        try {
          if (code.checked && (!task || task.repoId !== repo.value))
            task = await attempted(invoke<CodeTask>('chat_task_create', { repoId: repo.value, projectId: p.id, roleId: role.id, title: text.split('\n')[0]!.slice(0, 60) }), CODE_FAILURES.createTask);
          const target = code.checked ? task : undefined;
          const conversationId = target?.conversations[0] ?? newId();
          await reported(
            api.send({ conversationId, projectTaskId, projectReview: review ? [review.task.id, review.revision] : undefined, projectId: p.id, agentId: role.id, text, model: ref, speed: role.think ? 'think' : state.speed, approval: 'ask' })
          );
          close();
          if (target) openCreatedTask(target);
          else navigate({ kind: 'chat', id: conversationId });
          void refreshConversations();
        } catch {
          busy = false;
          update();
        }
      };
      for (const control of [request, code, repo, model, runner]) control.addEventListener('input', update);
      update();
      return h(
        'div',
        { class: 'dialog-small task-new-dialog' },
        h('h2', {}, [projectLabel(p), role.name].join(' → ')),
        request,
        review ? h('p', {}, [choices.find((r) => r.id === review.task.repoId)?.name, review.task.title, review.task.branch, review.revision].join(' · ')) : h('label', {}, code, 'Use a separate folder'),
        repo,
        link,
        h('details', {}, h('summary', {}, 'Show advanced options'), field('Model', model), field('Run by', runner), field('Provider', provider)),
        preview,
        settings,
        h(
          'div',
          { class: 'dialog-actions' },
          button({
            label: 'Cancel',
            onClick: () => {
              if (!busy) close();
            },
          }),
          submit
        )
      );
    },
    false,
    () => !busy
  ).catch(shown);
}
