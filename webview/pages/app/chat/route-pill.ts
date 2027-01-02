/**
 * Draws the reason by a reply Automático routed (`route-reason.ts`) and its "Should have used"
 * popover, whose choice goes to the Decisor's log through `chat_correct_route`.
 */
import type { Conversation, Turn } from '../core/api';
import type { Profile } from '../core/generated/ipc';
import { call, reported } from '../core/call';
import { asShown, onShown } from './shown';
import { h } from '../ui/h';
import { icon } from '../ui/icons';
import { pressed } from '../ui/kept-row';
import { popover, toast } from '../ui/overlay';
import { PROFILE_LABEL } from '../core/profiles';
import { routeView, type RouteView } from './route-reason';

/** The reason pill (advanced) or info button (simple) for `turn`, or null without a route. */
export function routePill(conversation: Conversation, turn: Turn, advanced: boolean, onChange: () => void): HTMLElement | null {
  const view = routeView(turn.route, advanced);
  if (!view) return null;
  const button =
    view.kind === 'pill'
      ? h(
          'button',
          { class: 'route-pill', title: 'Why this model?', 'aria-haspopup': 'dialog' },
          icon('sparkle', 13),
          h('span', { class: 'route-profile' }, view.label),
          h('span', { class: 'route-sep', 'aria-hidden': 'true' }, '—'),
          h('span', { class: 'route-why' }, view.reason),
          // The person's correction, after what Automático chose.
          view.corrected ? h('span', { class: 'route-sep', 'aria-hidden': 'true' }, '→') : null,
          view.corrected ? h('span', { class: 'route-profile route-corrected', title: 'Should have used' }, PROFILE_LABEL[view.corrected]) : null
        )
      : h('button', { class: 'icon-btn small route-info', title: 'Why this model?', 'aria-label': 'Why this model?', 'aria-haspopup': 'dialog' }, icon('info', 15));
  button.onclick = (e) => openReason(pressed(e), conversation, turn, view, onChange);
  return button;
}

function openReason(anchor: HTMLElement, conversation: Conversation, turn: Turn, view: RouteView, onChange: () => void) {
  const pick = async (profile: Profile) => {
    close();
    try {
      await onShown(reported(call<string | null>('chat_correct_route', { id: conversation.id, shown: asShown(turn), profile })));
    } catch {
      return;
    }
    if (turn.route) turn.route.corrected = profile;
    toast('Thanks. Adaptive will learn from this.');
    onChange();
  };
  const close = popover(
    anchor,
    h(
      'div',
      { class: 'menu route-card' },
      h(
        'div',
        { class: 'route-card-head' },
        h('span', { class: 'route-card-title' }, 'Adaptive chose'),
        h('strong', { class: 'route-profile' }, view.label),
        h('span', { class: 'route-sep', 'aria-hidden': 'true' }, '—'),
        h('span', { class: 'route-why' }, view.reason)
      ),
      h('div', { class: 'menu-heading' }, 'Should have used'),
      view.options.map((o) => h('button', { class: `menu-item${o.chosen ? ' selected' : ''}`, 'aria-pressed': String(o.chosen), on: { click: () => void pick(o.profile) } }, h('span', {}, o.label), o.chosen ? icon('check', 15) : null)),
      h('small', { class: 'route-card-note' }, 'Your answer stays on this computer and teaches Adaptive.')
    ),
    'below',
    { focus: true }
  );
}
