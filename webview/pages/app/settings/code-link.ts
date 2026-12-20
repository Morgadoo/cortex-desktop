/**
 * Settings entries whose controls moved to the Código home (report 04 L4): the external agents
 * (ACP) and importing coding sessions. Settings keeps them, so its search still finds them, as a
 * short card that opens the Code home.
 */
import { h } from '../ui/h';
import { button, card } from '../ui/ui';
import { navigate } from '../core/state';
import type { CardContext } from './card';
import { scrollBehavior } from '../ui/motion';

/** A card that says where the setting lives now and opens it; `anchor` is the section to scroll to. */
export function codeLinkCard(ctx: CardContext, title: string, anchor: string | null): HTMLElement {
  return card(
    h('h3', {}, title),
    h('p', { class: 'muted' }, 'This now lives in the Code space, with your repositories and tasks.'),
    h(
      'div',
      { class: 'card-actions start' },
      button({
        variant: 'secondary',
        icon: 'code',
        label: 'Open Code',
        onClick: () => {
          ctx.close();
          navigate({ kind: 'home', code: true });
          if (anchor)
            setTimeout(() => {
              const section = document.getElementById(anchor);
              if (section instanceof HTMLDetailsElement) section.open = true;
              section?.scrollIntoView({ behavior: scrollBehavior(), block: 'start' });
            }, 300);
        },
      })
    )
  );
}
