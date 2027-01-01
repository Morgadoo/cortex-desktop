/**
 * The cards a turn waits on: a question for the user, and tool calls to approve. An approval card
 * is drawn only in its own conversation's view (`approval-scope.ts`); other views show a pointer
 * to the chat that waits.
 */
import { api } from '../core/api';
import { h } from '../ui/h';
import { icon } from '../ui/icons';
import { button } from '../ui/ui';
import { plural } from '../core/plural';
import { changed, navigate, state, type LiveTurn } from '../core/state';
import { toolLabel } from './tool-labels';
import { approvalFields, approvalTarget, approvalTitle, changeFolder, codePreview, namedFiles, domainsOf, type Asker } from './approval-title';
import { approvalsFor, waitingElsewhere } from './approval-scope';
import { askedAgain, reasonLines } from './approval-reasons';

/** The living card of each question: a new drawing takes it, with what is typed in it. */
const questions = new WeakMap<object, HTMLElement>();

export function renderQuestion(conversationId: string, q: NonNullable<LiveTurn['question']>): HTMLElement {
  const card = questions.get(q) ?? drawQuestion(conversationId, q);
  questions.set(q, card);
  const at = card.contains(document.activeElement) ? (document.activeElement as HTMLElement) : card.isConnected ? null : card.querySelector('textarea');
  // Never from under an app being used: a game that captured the mouse would leave the keys, and
  // the Esc that releases it, to the chat.
  setTimeout(() => {
    if (!document.activeElement?.matches('iframe.app-frame')) at?.focus();
  });
  return card;
}

function drawQuestion(conversationId: string, q: NonNullable<LiveTurn['question']>): HTMLElement {
  const answer = (text: string) => {
    void api.answer(q.callId, text);
    const live = state.live.get(conversationId);
    if (live) live.question = null;
    changed();
  };
  const skip = () => answer('(The user skipped this question. Choose what fits best yourself, say what you chose, and go on without asking it again.)');
  // Only the agent handles credentials. This card sends a method index or cancels.
  if (q.callId.startsWith('acp-auth:')) {
    return h(
      'div',
      { class: 'question-card' },
      h('div', { class: 'question-head' }, h('strong', {}, 'Sign in', ` · ${q.question}`)),
      ...q.options.map((option, i) => h('button', { class: 'question-option', on: { click: () => answer(String(i)) } }, option)),
      h('button', { class: 'btn btn-ghost btn-sm', on: { click: () => answer('cancel') } }, 'Cancel')
    );
  }
  // A text area, not an input: a pasted answer keeps its line breaks (an input drops them).
  // Enter sends, Shift+Enter starts a new line, as in the composer.
  const input = h('textarea', { class: 'question-input', placeholder: 'Type your answer…', rows: 1 });
  input.addEventListener('input', () => {
    input.style.height = 'auto';
    input.style.height = `${input.scrollHeight}px`;
  });
  input.addEventListener('keydown', (e) => {
    if (e.key !== 'Enter' || e.shiftKey || e.isComposing) return;
    e.preventDefault();
    if (input.value.trim()) answer(input.value.trim());
  });
  const card = h(
    'div',
    { class: 'question-card' },
    h(
      'div',
      { class: 'question-head' },
      h('strong', { class: 'no-translate' }, q.question),
      h('button', { class: 'icon-btn small', title: 'Dismiss', on: { click: () => answer('(The user dismissed the question; continue with your best judgement.)') } }, icon('close', 16))
    ),
    ...q.options.map((option, i) => h('button', { class: 'question-option', on: { click: () => answer(option) } }, h('span', { class: 'num' }, String(i + 1)), h('span', { class: 'no-translate' }, option), icon('send', 15))),
    h('div', { class: 'question-option free' }, h('span', { class: 'num' }, String(q.options.length + 1)), input),
    // Skip (Grok's "Ignorar"): the assistant decides by itself and goes on. The same as Esc.
    h('div', { class: 'question-foot' }, button({ label: 'Skip', title: 'Let the assistant choose and go on (Esc)', variant: 'subtle', size: 'sm', onClick: skip }))
  );
  card.addEventListener('keydown', (e) => {
    if (e.key === 'Escape') return void skip();
    if (e.target === input) return;
    const n = Number(e.key);
    if (n >= 1 && n <= q.options.length) answer(q.options[n - 1]!);
  });
  return card;
}

function approvalCode(code: string, language: string): HTMLElement {
  const preview = codePreview(code);
  const block = (text: string) => h('pre', { class: 'step-pre' }, h('code', { 'data-syntax': language, 'data-prefix': text.startsWith('$ ') ? 2 : undefined }, text));
  if (preview === code) return block(code);
  return h('div', { class: 'approval-code' }, h('details', {}, h('summary', {}, 'Show everything'), block(code)), block(preview));
}

/**
 * The first approval waiting in the view of `conversationId` (null: a view of no conversation).
 * Its answer names that view's conversation, never the request's, so the backend refuses it if
 * the card was somehow drawn in the wrong chat.
 */
export function renderApprovals(conversationId: string | null, unowned = true, fromMessageBox = false): HTMLElement | null {
  const request = approvalsFor(state.approvals, conversationId, unowned)[0];
  if (!request) return null;
  const fullName = request.connector_id ? `${request.connector_id}__${request.tool_name}` : request.tool_name;
  const tool = toolLabel(fullName);
  // An agent machine's proxy refused a domain (R6.12): the card names it and offers to allow it.
  const domains = fullName === 'machine__allow_domain' ? domainsOf(request.input) : null;
  const domain = domains ? (domains[0] ?? '') : null;
  const asking = approvalTitle(request, askerOf(request.conversation_id));
  const folder = changeFolder(request);
  const target = domains || folder || fullName === 'email__send_email' ? '' : approvalTarget(request.input);
  const files = request.connector_id === 'filesystem' ? namedFiles(request.input) : null;
  const respond = async (approved: boolean, always = false) => {
    // Read before the buttons are disabled, which drops the focus.
    const byKeyboard = card.contains(document.activeElement);
    for (const b of card.querySelectorAll('button')) b.disabled = true;
    try {
      await api.respondApproval(request.request_id, conversationId, approved, always);
    } catch {
      // Already shown; the request still waits for its own chat.
      for (const b of card.querySelectorAll('button')) b.disabled = false;
      return;
    }
    state.approvals = state.approvals.filter((a) => a.request_id !== request.request_id);
    changed();
    // Answered with the keyboard: back to the message box, not to the top of the page.
    if (byKeyboard) document.querySelector<HTMLTextAreaElement>('textarea.composer-input')?.focus();
  };
  const reasons = reasonLines(request).map((line) => (line.style === 'note' ? h('p', { class: 'muted' }, line.text) : h('p', { class: 'approval-risk' }, icon('shield', 14), line.text)));
  const card = h(
    'div',
    { class: 'approval-card', 'data-conversation': request.conversation_id ?? '', 'data-request': request.request_id },
    h('div', { class: 'approval-head' }, icon(tool.icon, 18), h('strong', {}, asking), target ? h('span', { class: 'muted' }, target) : null),
    ...reasons,
    folder ? h('code', { class: 'no-translate' }, folder.path) : null,
    folder
      ? h(
          'p',
          { class: 'muted' },
          folder.undoesCommands
            ? 'You can undo what each request changes. To make the folder read only again, use its box in the message box.'
            : 'Cortex can undo what it changes itself. It cannot save the whole folder, so it asks before it runs a command there. To make the folder read only again, use its box in the message box.'
        )
      : null,
    files
      ? h(
          'div',
          {},
          h(
            'ul',
            { class: 'approval-domains' },
            files.shown.map((name) => h('li', {}, h('code', { class: 'no-translate' }, name)))
          ),
          files.more ? h('p', { class: 'muted' }, plural(files.more, { one: 'and {0} more file', other: 'and {0} more files' })) : null
        )
      : null,
    domains && domains.length > 1
      ? h(
          'div',
          {},
          h(
            'ul',
            { class: 'approval-domains' },
            domains.map((d) => h('li', {}, h('code', {}, d)))
          ),
          h('p', { class: 'muted' }, 'They are not on the agent’s approved domains. If you allow them, the agent’s machine can load them and send them whatever the agent types there.')
        )
      : domain !== null
        ? h('p', { class: 'muted' }, 'It is not on the agent’s approved domains. If you allow it, the agent’s machine can load it and send it whatever the agent types there.')
        : fullName === 'terminal__start' || fullName === 'bash__run'
          ? approvalCode(`$ ${String((request.input as { command?: unknown }).command ?? '')}`, 'bash')
          : request.tool_name === 'run_code' && typeof (request.input as { code?: unknown }).code === 'string'
            ? approvalCode((request.input as { code: string }).code, String((request.input as { language?: unknown }).language ?? 'python'))
            : request.tool_name === 'make_animation' && typeof (request.input as { source?: unknown }).source === 'string'
              ? approvalCode((request.input as { source: string }).source, (request.input as { engine?: unknown }).engine === 'manim' ? 'python' : 'html')
              : h(
                  'details',
                  {},
                  h('summary', {}, 'Details'),
                  approvalFields(request.input).map(([label, value]) => h('div', {}, h('strong', {}, label), h('pre', { class: 'step-pre' }, value)))
                ),
    h(
      'div',
      { class: 'dialog-actions' },
      fromMessageBox ? h('small', { class: 'muted' }, 'Shift+Tab from the empty message box comes here') : null,
      h('button', { class: 'btn btn-secondary', on: { click: () => void respond(false) } }, 'Decline'),
      // A call that asks every time has nothing to keep, and any yes to working without isolation,
      // or to going on after what the chat read, already covers the next commands.
      request.once_only || request.chat || askedAgain(request) ? null : h('button', { class: 'btn btn-secondary', on: { click: () => void respond(true, true) } }, 'Always allow'),
      h(
        'button',
        { class: 'btn btn-primary', on: { click: () => void respond(true) } },
        request.chat || folder ? 'Allow in this chat' : domains && domains.length > 1 ? plural(domains.length, { one: 'Allow this site', other: 'Allow these {0} sites' }) : domain !== null ? 'Allow this domain' : 'Continue'
      )
    )
  );
  return card;
}

/** The agent the asking chat runs as, if any. */
function askerOf(conversationId: string | null): Asker | null {
  const agentId = state.conversations.find((c) => c.id === conversationId)?.agentId;
  const agent = agentId ? state.agents.find((a) => a.id === agentId) : undefined;
  return agent ? { name: agent.name, machine: Boolean(agent.machine) } : null;
}

/** A chat's title for the pointer: its own words, never translated. */
function chatTitle(id: string): string {
  return state.conversations.find((c) => c.id === id)?.title || 'Untitled chat';
}

/**
 * While other conversations wait for an approval, a line in this view that says which, with a
 * way to go there: the card itself is drawn only in its own chat.
 */
export function approvalPointer(conversationId: string | null): HTMLElement | null {
  const ids = waitingElsewhere(state.approvals, conversationId);
  const first = ids[0];
  if (!first) return null;
  const title = chatTitle(first);
  const text = plural(ids.length, { one: '{1} needs you: it is waiting for your approval.', other: '{0} chats need you, starting with {1}: they are waiting for your approval.' }, title);
  return h('div', { class: 'approval-pointer', role: 'status' }, icon('shield', 15), h('span', { class: 'grow' }, text), h('button', { class: 'link-btn', title: title, on: { click: () => navigate({ kind: 'chat', id: first }) } }, 'Open'));
}
