/** Session grants for known external agents. Only Rust can resolve the selection. */
import { invoke } from '../core/call';
import { translate } from '../core/i18n';
import { clear, h } from '../ui/h';
import { modal, toast } from '../ui/overlay';
import { button } from '../ui/ui';

const labels = {
  login: 'Agent sign-in',
  anthropic: 'Saved Anthropic key',
  openai: 'Saved OpenAI key',
  gemini: 'Saved Gemini key',
  local: 'Local chat model (llama-server)',
};
type Choice = keyof typeof labels;
type Provider = Exclude<Choice, 'login'>;
type Change = { action: 'prepare'; reference: string; choice: Provider } | { action: 'revoke'; reference: string };
type Preview = { reference: string; choice: Provider; path: string; model: string | null; selection: string };
type Row = { reference: string; choice: Choice; model: string | null; options: Provider[] };

// Also catalog the fixed diagnostics a turn can return to the conversation.
const unavailable = 'Agent provider unavailable. Check access in Code.';
export const agentErrors = ['The agent refused the request.', 'The agent closed before answering.', 'The agent could not pick up where it left off. Send your message again and it starts over with this chat.'];
export const agentSignedOut = (name: string) => `You are not signed in to ${name}. Sign in to it, then send your message again.`;

async function trust({ reference, choice, path, model }: Preview) {
  const provider = translate(labels[choice]) ?? labels[choice];
  const detail = (text: string) => h('code', { dir: 'ltr', style: { display: 'block', 'overflow-wrap': 'anywhere', 'white-space': 'pre-wrap' } }, text);
  let allowed = false;
  await modal((close) => {
    const allow = () => {
      allowed = true;
      close();
    };
    return h(
      'div',
      { class: 'dialog-small' },
      h('h2', {}, `Allow the agent ${reference} to use ${provider}?`),
      detail(path),
      model ? detail(model) : null,
      h('p', {}, 'The agent and its tools can read the key or token. Agent and project settings can change where requests go, even with a local model.'),
      h('p', { class: 'muted' }, 'Access ends when you quit Cortex. Revoking access affects future launches.'),
      h('p', {}, 'Only allow access if you trust this program, its tools and its configuration in every project.'),
      h('div', { class: 'dialog-actions' }, button({ label: 'Cancel', onClick: close }), button({ variant: 'primary', label: 'Trust and allow', onClick: allow }))
    );
  });
  return allowed;
}

export function agentProviders() {
  const list = h('div', { class: 'hook-list' });
  const update = async (change: Change | null) => {
    if (el.inert) return;
    // Making the panel inert and replacing its rows both drop keyboard focus.
    const active = document.activeElement;
    const opener = active instanceof HTMLButtonElement && el.contains(active) ? active : null;
    el.inert = true;
    try {
      let rows: Row[];
      if (change?.action === 'prepare') {
        const preview = await invoke<Preview>('chat_agent_providers', { change });
        const allowed = el.isConnected && (await trust(preview)) && el.isConnected;
        rows = await invoke<Row[]>('chat_agent_providers', { change: { action: allowed ? 'confirm' : 'cancel', selection: preview.selection } });
      } else {
        rows = await invoke<Row[]>('chat_agent_providers', { change });
      }
      clear(list, rows.length ? rows.map(render) : h('p', { class: 'muted small' }, 'No supported agents found.'));
    } catch {
      toast(unavailable, 'error');
    } finally {
      el.inert = false;
      // With animations on, Cancel may still have focus while the dialog fades out.
      const focused = document.activeElement;
      if (opener && el.isConnected && (focused === document.body || focused === opener || focused?.closest('.modal-backdrop.leaving'))) {
        const row = [...list.children].find((item) => item.getAttribute('data-agent') === opener.dataset.agent);
        const controls = [...(row?.querySelectorAll('button') ?? [])];
        const same = controls.find((control) => control.dataset.provider === opener.dataset.provider);
        (same ?? controls[0] ?? reload).focus({ preventScroll: true });
      }
    }
  };
  const render = ({ reference, choice, model, options }: Row) => {
    const control = (next: Provider) => {
      const revoke = choice !== 'login';
      const change: Change = revoke ? { action: 'revoke', reference } : { action: 'prepare', reference, choice: next };
      const action = button({ size: 'sm', label: revoke ? 'Revoke access' : labels[next], onClick: () => void update(change) });
      action.dataset.agent = reference;
      action.dataset.provider = next;
      if (!revoke) action.setAttribute('aria-haspopup', 'dialog');
      return action;
    };
    return h(
      'div',
      { class: 'hook-row', dataset: { agent: reference }, style: { 'flex-wrap': 'wrap' } },
      h(
        'div',
        { class: 'hook-text', style: { 'flex-basis': '12rem' } },
        h('code', {}, reference),
        h('small', {}, labels[choice]),
        model ? h('code', {}, model) : null,
        choice !== 'login' && !options.includes(choice) ? h('small', {}, 'Unavailable') : null
      ),
      choice === 'login' ? options.map(control) : control(choice)
    );
  };
  const refresh = () => update(null);
  const reload = button({ size: 'sm', label: 'Refresh', onClick: () => void refresh() });
  const el = h(
    'div',
    {},
    h('h4', {}, 'Provider access'),
    h('p', { class: 'muted small' }, 'Agents use their own sign-in by default. You can share a compatible saved key or a running local model.'),
    h('p', { class: 'muted small' }, 'Existing logins or configuration files can prevent sharing. A local model needs new permission after its server restarts.'),
    list,
    reload
  );
  void refresh();
  return { el, refresh };
}
