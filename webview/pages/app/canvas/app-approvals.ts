/**
 * A mini app's tool calls ask on the same card as a chat's (R6.10, design D7), but an app is not
 * a chat: its requests carry the conversation `app:<id>` and are drawn here, in a dialog over
 * whatever is open, one at a time. The answer names that same scope, so the backend's check that
 * a card is answered from its own view still holds.
 */
import { renderApprovals } from '../chat/approvals';
import { APP_SCOPE } from '../chat/approval-scope';
import { state, subscribe } from '../core/state';
import { modal } from '../ui/overlay';
import { h } from '../ui/h';

/** The scope whose card is on screen, while one is. */
let showing: string | null = null;
/** Requests whose dialog the person closed without answering: their timeout declines them. */
const dismissed = new Set<string>();

/** The scope of the first app request waiting, if any. */
function waiting(): string | null {
  return state.approvals.find((a) => a.conversation_id?.startsWith(APP_SCOPE) && !dismissed.has(a.request_id))?.conversation_id ?? null;
}

/** Shows the card of `scope`'s first request; the dialog closes when nothing waits there any more. */
function show(scope: string) {
  showing = scope;
  let stop: () => void = () => {};
  void modal((close) => {
    const body = h('div', { class: 'app-approval' });
    const draw = () => {
      const card = renderApprovals(scope, false);
      if (!card) return close();
      body.replaceChildren(h('h2', {}, 'An app wants to use a connection'), card);
    };
    stop = subscribe(draw);
    draw();
    return body;
  }).then(() => {
    stop();
    showing = null;
    // Closed with a card still waiting: it is declined by its timeout, as a card left in a chat,
    // and not shown again; another request shows next.
    for (const a of state.approvals) if (a.conversation_id === scope) dismissed.add(a.request_id);
    const next = waiting();
    if (next) show(next);
  });
}

/** Starts drawing app requests as they arrive. */
export function watchAppApprovals() {
  subscribe(() => {
    if (showing) return;
    const scope = waiting();
    if (scope) show(scope);
  });
}
