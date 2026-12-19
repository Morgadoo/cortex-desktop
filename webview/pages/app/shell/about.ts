/**
 * About Cortex: the version, the legal notices (./about-notices) and the licence itself, read
 * here without a network, with links to the source and to Lumo Desktop. The app menu, the
 * account menu's foot and the tray open it.
 */
import { call, shown } from '../core/call';
import { h } from '../ui/h';
import { modal } from '../ui/overlay';
import { button, modalHeader } from '../ui/ui';
import { LEGAL_NOTICES, SOURCE_URL, TRADEMARKS, UPSTREAM_URL } from './about-notices';

/** Opens About, unless it is already open. */
export function openAbout(): void {
  if (document.querySelector('.modal .about')) return;
  void modal((close) => {
    const licence = h('pre', { class: 'about-licence', tabindex: '0', hidden: true });
    const read = button({
      label: 'Read the licence',
      size: 'sm',
      onClick: () => {
        if (!licence.hidden) return void (licence.hidden = true);
        // Fetched on first use: the text is long and most people never open it.
        const shownText = licence.textContent
          ? Promise.resolve()
          : call<string>('about_licence_text').then((text) => {
              licence.textContent = text;
            });
        void shownText.then(() => {
          licence.hidden = false;
          licence.focus();
        }, shown);
      },
    });
    const link = (label: string, href: string) => h('a', { class: 'btn btn-secondary btn-sm', href, target: '_blank', rel: 'noopener noreferrer' }, label);
    return h(
      'div',
      { class: 'dialog-small wide about' },
      modalHeader('About Cortex', close, { flush: true }),
      h('p', { class: 'muted about-small about-version', dir: 'ltr' }, window.cortexBuildLabel ?? `Cortex v${window.cortexVersion ?? ''}`),
      LEGAL_NOTICES.map((line) => h('p', {}, line)),
      h('p', { class: 'muted about-small' }, TRADEMARKS),
      h('div', { class: 'about-actions' }, read, link('Source code', SOURCE_URL), link('Lumo Desktop', UPSTREAM_URL)),
      licence
    );
  });
}
