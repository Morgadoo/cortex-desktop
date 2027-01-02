/**
 * Site icons and link previews for sources and citations, as Vibe shows them. The page may only
 * load images from itself, so the app fetches each icon and preview once and hands it over as a
 * `data:` URL; until it arrives, the site's first letter stands in.
 */
import { invoke } from '../core/call';
import { blockedSentence, OPEN_PRIVATE_SETTING } from '../core/privado';
import { h } from './h';
import { icon } from './icons';
import { markdownHooks } from './markdown';
import { pageBottom, toast } from './overlay';
import { activity } from './activity';

export interface LinkPreview {
  url: string;
  site: string;
  title: string;
  description: string;
  image: string | null;
  published: string | null;
}

const icons = new Map<string, Promise<string | null>>();
const previews = new Map<string, Promise<LinkPreview | null>>();
/** Why a preview was not fetched, when Privado kept it on this computer. */
const held = new Map<string, string>();

export function hostOf(url: string): string {
  try {
    return new URL(url).hostname.replace(/^www\./, '');
  } catch {
    return url;
  }
}

/** The page at `url`, however its address ends. */
export function pageOf(url: string): string {
  return (URL.canParse(url) ? new URL(url).href : url).replace(/#.*$/, '').replace(/\/$/, '');
}

function iconFor(host: string, source: boolean): Promise<string | null> {
  const key = `${source} ${host}`;
  let pending = icons.get(key);
  if (!pending) {
    pending = invoke<string | null>('chat_favicon', { host, source }).catch(() => null);
    icons.set(key, pending);
  }
  return pending;
}

export function previewFor(url: string): Promise<LinkPreview | null> {
  let pending = previews.get(url);
  if (!pending) {
    pending = invoke<LinkPreview>('chat_link_preview', { url }).catch((e) => {
      const sentence = blockedSentence(e);
      if (sentence) held.set(url, sentence);
      return null;
    });
    previews.set(url, pending);
  }
  return pending;
}

/** The site's icon: its first letter at once, replaced by the favicon when it arrives. Only a
 * `source` of the reply (`chat/source-sites.ts`) is asked for it; for another site, and in Privado,
 * the letter stays unless the icon is kept here already. */
export function siteIcon(url: string, source: boolean, cls = 'site-icon'): HTMLElement {
  const host = hostOf(url);
  const el = h('span', { class: cls, title: host }, host.charAt(0).toUpperCase());
  void iconFor(host, source).then((src) => {
    if (src) el.replaceChildren(h('img', { src, alt: '', draggable: false }));
  });
  return el;
}

let card: HTMLElement | null = null;
let hideTimer = 0;

function hideCard() {
  card?.remove();
  card = null;
}

/** The hover card of a citation: site, copy, preview image, title and description. A page that is no
 * source of the reply is not read: its address could carry what the model knows. */
function showCard(anchor: HTMLAnchorElement, source: boolean, page: boolean) {
  window.clearTimeout(hideTimer);
  hideCard();
  // The reply may have re-rendered while the pointer rested: no card for a link that is gone.
  if (!anchor.isConnected || !anchor.matches(':hover')) return;
  const url = anchor.href;
  const copy = h('button', { class: 'icon-btn tiny', title: 'Copy link' }, icon('copy', 14));
  copy.addEventListener('click', (e) => {
    e.preventDefault();
    void navigator.clipboard.writeText(url);
    toast('Link copied.');
  });
  const body = h('div', { class: 'cite-card-body' }, page ? h('div', { class: 'status-line' }, activity('loading')) : h('p', { class: 'cite-card-text', dir: 'ltr' }, url));
  card = h(
    'div',
    { class: 'cite-card' },
    h('div', { class: 'cite-card-head' }, siteIcon(url, source), h('a', { href: url, target: '_blank', rel: 'noopener noreferrer', class: 'cite-card-site' }, hostOf(url)), h('span', { class: 'spacer' }), copy),
    body
  );
  card.addEventListener('mouseenter', () => window.clearTimeout(hideTimer));
  card.addEventListener('mouseleave', () => (hideTimer = window.setTimeout(hideCard, 200)));
  document.body.append(card);
  const rect = anchor.getBoundingClientRect();
  const width = 360;
  card.style.left = `${Math.max(8, Math.min(rect.left, window.innerWidth - width - 8))}px`;
  const below = rect.bottom + 8;
  card.style.top = `${below}px`;
  const shown = card;
  // Open upwards when the card would leave the window.
  const fit = () => {
    const height = shown.getBoundingClientRect().height;
    if (below + height > pageBottom() - 8) shown.style.top = `${Math.max(8, rect.top - height - 8)}px`;
  };
  if (!page) return fit();
  void previewFor(url).then((p) => {
    if (card !== shown) return;
    const sentence = held.get(url);
    if (!p && sentence) {
      const link = h('button', { class: 'link-btn', type: 'button' }, 'Private settings');
      link.addEventListener('click', () => {
        hideCard();
        window.dispatchEvent(new Event(OPEN_PRIVATE_SETTING));
      });
      body.replaceChildren(h('strong', { class: 'cite-card-title' }, anchor.textContent || hostOf(url)), h('p', { class: 'cite-card-text muted' }, sentence, ' ', link));
      return;
    }
    body.replaceChildren(
      ...(p?.image ? [h('img', { class: 'cite-card-image', src: p.image, alt: '' })] : []),
      h('strong', { class: 'cite-card-title' }, p?.title || anchor.textContent || hostOf(url)),
      ...(p?.description ? [h('p', { class: 'cite-card-text' }, p.description)] : [])
    );
    fit();
  });
}

// A card never outlives a scroll or a click elsewhere.
document.addEventListener('scroll', hideCard, true);
document.addEventListener('mousedown', (e) => {
  if (card && !card.contains(e.target as Node)) hideCard();
});

/** Gives citation links in `root` their favicon and hover card. `sources`: the sites and pages the reply got. */
export function decorateCitations(root: ParentNode, sources?: () => ReadonlySet<string>) {
  let sites: ReadonlySet<string> | undefined;
  for (const a of root.querySelectorAll<HTMLAnchorElement>('a.cite[href^="http"]')) {
    if (a.dataset.decorated) continue;
    a.dataset.decorated = '1';
    sites ??= sources?.() ?? new Set();
    const source = sites.has(hostOf(a.href));
    const page = sites.has(pageOf(a.href));
    a.prepend(siteIcon(a.href, source, 'cite-icon'));
    a.addEventListener('mouseenter', () => {
      window.clearTimeout(hideTimer);
      hideTimer = window.setTimeout(() => showCard(a, source, page), 250);
    });
    a.addEventListener('mouseleave', () => {
      window.clearTimeout(hideTimer);
      hideTimer = window.setTimeout(hideCard, 200);
    });
  }
}

markdownHooks.push(decorateCitations);
