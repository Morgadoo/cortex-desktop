/**
 * The gallery's miniatures (gallery-previews, designs D2, D3, D5, D9, D10): each card's framed
 * preview drawn from the artifact itself, only when the card comes near the screen.
 *
 * The content comes from `chat_gallery_previews`, decrypted in memory, a batch of the cards that
 * came into reach at once; it and the SVGs drawn for diagrams and slides are kept in this
 * window's memory only, never on disk. Nothing an artifact holds runs: a document goes through
 * `inertMarkdown`, a diagram or slide is an SVG image drawn in the offline sandboxed frame, an
 * app is its static snapshot in a frame without scripts. What each card draws is decided in
 * `gallery-model.ts → previewKind`.
 */
import { logInfo } from '../../../shared/logger';
import { invoke } from '../core/call';
import { interfaceLanguage } from '../core/i18n';
import { perfOn } from '../core/perf';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { inertMarkdown } from '../ui/markdown';
import { appUrl } from './app-files';
import { imageUrl } from './artifact-panel';
import { pageTheme, snapshotSvg } from './diagrams';
import { codeLines, type GalleryItem, gridOf, kindDef, needsSource, pageBody, type PreviewSource, previewKey, previewKind } from './gallery-model';
import { splitSheets } from './sheet';
import { waitForImage } from '../ui/loader';

/** Entries kept in each cache; the oldest goes first. */
const LIMIT = 300;
/** Ids asked in one call, as `toolkit/gallery.rs` answers at most. */
const PER_CALL = 48;

/** Miniature sources by id and version, and drawn SVGs by id, version and theme: in memory only. */
const sources = new Map<string, PreviewSource | null>();
const svgs = new Map<string, string | null>();

function remember<T>(cache: Map<string, T>, key: string, value: T) {
  cache.delete(key);
  cache.set(key, value);
  if (cache.size > LIMIT) cache.delete(cache.keys().next().value as string);
}

const sourceKey = (item: GalleryItem) => `${item.id}:${item.versions}`;

/** The nearest ancestor that scrolls, so cards just below it count as near. */
function scroller(el: HTMLElement): HTMLElement | null {
  for (let p = el.parentElement; p; p = p.parentElement) {
    const y = getComputedStyle(p).overflowY;
    if (y === 'auto' || y === 'scroll') return p;
  }
  return null;
}

/** The type's icon, for what has no miniature (yet). */
function iconTile(item: GalleryItem, size = 26): HTMLElement {
  return h('div', { class: 'gallery-icon' }, icon(kindDef(item.artifactType).icon, size));
}

/** A document as a small page: its title as a heading, the date it was made, its first lines. */
function page(item: GalleryItem, text: string): HTMLElement {
  const date = new Date(item.created).toLocaleDateString(interfaceLanguage(), { day: 'numeric', month: 'short', year: 'numeric' });
  return h(
    'div',
    { class: 'thumb-stage thumb-page-stage' },
    h('div', { class: 'thumb-page no-translate' }, h('h3', { class: 'thumb-page-title' }, item.title), h('div', { class: 'thumb-page-date' }, date), h('div', { class: 'markdown thumb-page-body' }, inertMarkdown(pageBody(text, item.title))))
  );
}

/** A sheet's first rows and columns, as a grid. */
function grid(text: string): HTMLElement {
  const rows = gridOf(splitSheets(text)[0]?.rows ?? []);
  return h(
    'div',
    { class: 'thumb-stage thumb-grid-stage' },
    h(
      'table',
      { class: 'thumb-grid no-translate' },
      rows.map((row, r) =>
        h(
          'tr',
          {},
          row.map((cell) => h(r === 0 ? 'th' : 'td', {}, cell))
        )
      )
    )
  );
}

/** An app's static snapshot: no scripts (`sandbox` without `allow-scripts`), no network (its policy). */
function snapshot(item: GalleryItem): HTMLElement {
  return h('div', { class: 'thumb-stage thumb-app-stage' }, h('iframe', { class: 'thumb-app', sandbox: '', tabindex: '-1', 'aria-hidden': 'true', title: '', loading: 'lazy', src: appUrl(`snapshot/${item.id}`, item.versions) }));
}

/** An app whose page its script builds: what it is, not a blank frame. */
function placeholder(): HTMLElement {
  return h('div', { class: 'gallery-icon thumb-placeholder' }, icon('apps', 26), h('span', { class: 'small' }, 'Runs when opened'));
}

/** A drawn SVG, as an image (which runs nothing and loads nothing), on its stage. */
function svgImage(svg: string, kind: 'slide' | 'diagram'): HTMLElement {
  const img = h('img', { class: `thumb-svg thumb-${kind}`, alt: '', src: `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}` });
  return kind === 'slide' ? h('div', { class: 'thumb-stage thumb-slide-stage' }, img) : img;
}

interface Card {
  el: HTMLElement;
  item: GalleryItem;
  frame: HTMLElement;
  /** Whether its frame holds a live snapshot frame, removed when the card goes far away. */
  live: boolean;
}

/** Draws the miniatures of one gallery's cards as they come near the screen. */
export class Previews {
  private cards = new Map<Element, Card>();
  private wanted = new Set<Element>();
  private flushing = false;
  private observer: IntersectionObserver | null = null;
  private sizes: ResizeObserver;

  constructor(private readonly grid: HTMLElement) {
    // Every miniature is scaled from its stage's natural width by the frame's width (D9).
    this.sizes = new ResizeObserver(() => {
      const first = this.grid.querySelector<HTMLElement>('.gallery-preview');
      if (first?.clientWidth) this.grid.style.setProperty('--thumb-w', String(first.clientWidth));
    });
    this.sizes.observe(this.grid);
  }

  private watch(): IntersectionObserver {
    this.observer ??= new IntersectionObserver((entries) => this.seen(entries), { root: scroller(this.grid), rootMargin: '600px 0px' });
    return this.observer;
  }

  /** Forgets every card (the grid is drawn again). */
  reset() {
    this.observer?.disconnect();
    this.observer = null;
    this.cards.clear();
    this.wanted.clear();
  }

  /** Draws `item`'s miniature into `frame` once its card comes near the screen. */
  add(card: HTMLElement, frame: HTMLElement, item: GalleryItem) {
    clear(frame, item.artifactType === 'image' ? null : iconTile(item));
    this.cards.set(card, { el: card, item, frame, live: false });
    this.watch().observe(card);
  }

  private seen(entries: IntersectionObserverEntry[]) {
    for (const e of entries) {
      const card = this.cards.get(e.target);
      if (!card) continue;
      if (e.isIntersecting) {
        if (!needsSource(card.item.artifactType) || sources.has(sourceKey(card.item))) this.draw(card);
        else this.wanted.add(e.target);
      } else if (card.live) {
        // Far from the screen: a snapshot frame goes, so a long gallery keeps a few at most.
        card.live = false;
        clear(card.frame, iconTile(card.item));
      }
    }
    if (this.wanted.size && !this.flushing) {
      this.flushing = true;
      requestAnimationFrame(() => void this.fetch());
    }
  }

  /** Asks for the sources of the cards that came near, in batches, then draws them. */
  private async fetch() {
    const batch = [...this.wanted].slice(0, PER_CALL);
    batch.forEach((el) => this.wanted.delete(el));
    const cards = batch.map((el) => this.cards.get(el)).filter((c): c is Card => !!c);
    const started = performance.now();
    try {
      const got = await invoke<PreviewSource[]>('chat_gallery_previews', { ids: cards.map((c) => c.item.id) });
      const byId = new Map(got.map((s) => [s.id, s]));
      for (const c of cards) remember(sources, sourceKey(c.item), byId.get(c.item.id) ?? null);
    } catch {
      for (const c of cards) remember(sources, sourceKey(c.item), null);
    }
    if (perfOn) logInfo(`[Cortex perf] gallery: ${cards.length} miniature sources in ${Math.round(performance.now() - started)} ms`);
    for (const c of cards) if (c.frame.isConnected) this.draw(c);
    this.flushing = false;
    if (this.wanted.size) {
      this.flushing = true;
      requestAnimationFrame(() => void this.fetch());
    }
  }

  private draw(card: Card) {
    const { item, frame } = card;
    const source = sources.get(sourceKey(item)) ?? null;
    const kind = previewKind(item.artifactType, source);
    const text = source?.text ?? '';
    card.live = kind === 'snapshot';
    switch (kind) {
      case 'image':
        return clear(frame, waitForImage(h('img', { class: 'gallery-thumb', src: imageUrl(item.id), alt: '', loading: 'lazy' })));
      case 'page':
        return clear(frame, page(item, text));
      case 'grid':
        return clear(frame, grid(text));
      case 'code':
        return clear(frame, h('pre', { class: 'thumb-code mono' }, codeLines(text)));
      case 'snapshot':
        return clear(frame, snapshot(item));
      case 'placeholder':
        return clear(frame, placeholder());
      case 'slide':
      case 'diagram':
        return this.drawSvg(card, kind, text);
      case 'icon':
        return clear(frame, iconTile(item));
    }
  }

  /** A diagram or a deck's first slide: from memory, else drawn once in the offline frame. */
  private drawSvg(card: Card, kind: 'slide' | 'diagram', text: string) {
    const theme = pageTheme();
    const key = previewKey(card.item, theme);
    if (svgs.has(key)) {
      const svg = svgs.get(key);
      clear(card.frame, svg ? svgImage(svg, kind) : iconTile(card.item));
      return;
    }
    clear(card.frame, iconTile(card.item));
    const started = performance.now();
    void snapshotSvg(text, kind === 'slide' ? 'marp' : 'mermaid', theme).then((svg) => {
      remember(svgs, key, svg);
      if (perfOn) logInfo(`[Cortex perf] gallery: ${kind} drawn in ${Math.round(performance.now() - started)} ms`);
      if (card.frame.isConnected && this.cards.get(card.el) === card) clear(card.frame, svg ? svgImage(svg, kind) : iconTile(card.item));
    });
  }

  dispose() {
    this.reset();
    this.sizes.disconnect();
  }
}
