/**
 * The composer's model button while Privado is on (audit C9): it names the model on this
 * computer that answers (`private-answer.ts`), or says "No local model" and, clicked, says so in
 * one sentence with the download the Privado card offers (UX audit U1-01) and "Turn off Private".
 */
import { shown } from '../../core/call';
import { modelName } from '../../core/models';
import { downloadSize } from '../../core/this-computer';
import { downloadProfileModel } from '../../settings/this-computer';
import { h } from '../../ui/h';
import { icon } from '../../ui/icons';
import { pressed } from '../../ui/kept-row';
import { popover } from '../../ui/overlay';
import { trigger } from '../../ui/ui';
import type { PrivateAnswer } from './private-answer';
import { PRIVATE_CHANGED, setPrivate } from './private-badge';

/** The button for `answer`; `pick` opens the model picker, as the button does with Privado off. */
export function privateModelButton(answer: PrivateAnswer, pick: (anchor: HTMLElement) => void): HTMLButtonElement {
  if (answer.kind === 'here') {
    const btn = trigger({ label: modelName(answer.reference), title: 'Private is on: this model, on this computer, answers.', icon: 'shield', popup: 'menu', class: 'model-btn' });
    btn.onclick = (e) => pick(pressed(e));
    return btn;
  }
  const btn = trigger({ label: 'No local model', title: 'Private is on, and there is no model on this computer yet.', icon: 'shield', popup: 'menu', class: 'model-btn no-local' });
  btn.onclick = (e) => {
    const offer = answer.offer;
    const download = offer
      ? h(
          'button',
          {
            class: 'btn btn-primary btn-sm',
            on: {
              click: () => {
                close();
                void downloadProfileModel(offer.profile, offer.name ?? '', offer.sizeMb)
                  .then((done) => done && window.dispatchEvent(new Event(PRIVATE_CHANGED)))
                  .catch(shown);
              },
            },
          },
          icon('download', 14),
          `Download ${offer.name ?? ''} (${downloadSize(offer.sizeMb)})`
        )
      : null;
    const off = h(
      'button',
      {
        class: 'btn btn-secondary btn-sm',
        on: {
          click: () => {
            close();
            void setPrivate(false).catch(shown);
          },
        },
      },
      'Turn off Private'
    );
    const close = popover(
      pressed(e),
      h(
        'div',
        { class: 'menu private-explain' },
        h('p', { class: 'menu-note' }, 'Private is on, and there is no model on this computer yet. Download one to keep your chats here, or turn off Private.'),
        h('div', { class: 'error-actions' }, download, off)
      ),
      'above',
      { focus: true }
    );
  };
  return btn;
}
