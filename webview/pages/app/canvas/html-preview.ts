/** Interactive single-file HTML in an opaque, offline frame without the mini-app bridge. */
import { h } from '../ui/h';
import { icon } from '../ui/icons';
import { iconButton } from '../ui/ui';
import { appUrl } from './app-files';
import { closeSidePanelTab, openSidePanel } from './side-panel';

export function previewHtml(html: string, title = 'HTML') {
  const id = ['html', title].join(':');
  const frame = h('iframe', { class: 'app-frame', sandbox: 'allow-scripts', title, src: appUrl('_preview') });
  frame.addEventListener('load', () => frame.contentWindow?.postMessage(html, '*'), { once: true });
  const close = iconButton({ icon: 'close', title: 'Close', onClick: () => closeSidePanelTab(id) });
  openSidePanel(id, h('div', { class: 'panel-inner' }, h('div', { class: 'panel-head' }, icon('code', 16), h('strong', { class: 'panel-title grow no-translate' }, title), close), h('div', { class: 'panel-body' }, frame)), title);
}

export function htmlCard(title: string, open: () => void) {
  return h('button', { class: 'canvas-card canvas-head html-preview', on: { click: open } }, icon('play', 16), h('strong', { class: 'canvas-title no-translate' }, title), h('span', { class: 'spacer' }), 'Preview');
}
