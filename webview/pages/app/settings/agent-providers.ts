/** Session grants for known external agents. Only Rust can resolve the selection. */
import { invoke } from '../core/call';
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
const actions = {
  anthropic: 'Use saved Anthropic key',
  openai: 'Use saved OpenAI key',
  gemini: 'Use saved Gemini key',
  local: 'Use the local chat model',
};
const brands = { anthropic: 'Anthropic', openai: 'OpenAI', gemini: 'Gemini' };
type Choice = keyof typeof labels;
type Provider = Exclude<Choice, 'login'>;
type Change = { action: 'prepare'; reference: string; choice: Provider } | { action: 'revoke'; reference: string };
type Preview = { reference: string; name: string; choice: Provider; path: string; model: string | null; selection: string };
type Row = { reference: string; name: string; choice: Choice; model: string | null; options: Provider[] };

// Also catalog the fixed diagnostics a turn can return to the conversation.
const unavailable = 'Agent provider unavailable. Check access in Code.';
export const agentErrors = ['The agent refused the request.', 'The agent closed before answering.', 'The agent could not pick up where it left off. Send your message again and it starts over with this chat.'];
export const agentSignedOut = (name: string) => `You are not signed in to ${name}. Sign in to it, then send your message again.`;

/** What tells an agent's program from its adapter when both are listed under one name. */
const way = (reference: string) => (reference.startsWith('acp/') ? 'Connects through an adapter (ACP)' : 'Runs the program directly');

async function trust({ name, choice, path, model }: Preview, note: string | null) {
  const detail = (label: string, text: string) => h('small', { class: 'muted' }, h('div', {}, label), h('code', { dir: 'ltr' }, text));
  const local = choice === 'local';
  let allowed = false;
  await modal((close) => {
    const allow = () => {
      allowed = true;
      close();
    };
    return h(
      'div',
      { class: 'dialog-small agent-consent' },
      h('h2', {}, local ? `Let ${name} use the model running on this computer?` : `Let ${name} use your saved ${brands[choice]} key?`),
      note ? h('p', { class: 'muted' }, note) : null,
      h('p', {}, local ? `${name} and its tools can read the temporary key for this model.` : `${name} and its tools can read this key.`),
      h('p', {}, local ? 'Settings in the agent or in a project can send requests to another address, even with a local model.' : 'Settings in the agent or in a project can send requests to another address.'),
      h('p', {}, 'Access ends when you quit Cortex. You can revoke it sooner, but that only applies from the next time the agent starts.'),
      h('p', {}, 'Only allow this if you trust this program, its tools and its settings in every project.'),
      model ? detail('Model', model) : null,
      detail('Program on this computer', path),
      h('div', { class: 'dialog-actions' }, button({ label: 'Cancel', onClick: close }), button({ variant: 'primary', label: 'Trust and allow', onClick: allow }))
    );
  });
  return allowed;
}

let lists = 0;

export function agentProviders() {
  const list = h('div', { class: 'hook-list' });
  const id = `agent-provider-${++lists}`;
  let notes = new Map<string, string>();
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
        const allowed = el.isConnected && (await trust(preview, notes.get(preview.reference) ?? null)) && el.isConnected;
        rows = await invoke<Row[]>('chat_agent_providers', { change: { action: allowed ? 'confirm' : 'cancel', selection: preview.selection } });
      } else {
        rows = await invoke<Row[]>('chat_agent_providers', { change });
      }
      const twice = rows.filter((row) => rows.some((other) => other !== row && other.name === row.name));
      notes = new Map(twice.map(({ reference }) => [reference, way(reference)]));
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
  const render = ({ reference, name, choice, model, options }: Row, index: number) => {
    const title = `${id}-${index}`;
    const note = notes.get(reference);
    const control = (next: Provider) => {
      const revoke = choice !== 'login';
      const change: Change = revoke ? { action: 'revoke', reference } : { action: 'prepare', reference, choice: next };
      const action = button({ size: 'sm', label: revoke ? 'Revoke access' : actions[next], onClick: () => void update(change) });
      action.dataset.agent = reference;
      action.dataset.provider = next;
      if (!revoke) action.setAttribute('aria-haspopup', 'dialog');
      // Spoken with the row's name, since several rows can offer the same key.
      action.id = `${title}-${next}`;
      action.setAttribute('aria-labelledby', `${action.id} ${title}`);
      return action;
    };
    return h(
      'div',
      { class: 'hook-row', role: 'group', 'aria-labelledby': title, dataset: { agent: reference }, style: { 'flex-wrap': 'wrap' } },
      h(
        'div',
        { class: 'hook-text', style: { 'flex-basis': '12rem' } },
        h('div', { id: title }, h('strong', { class: 'no-translate' }, name), note ? h('div', {}, h('small', { class: 'muted' }, note)) : null),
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
