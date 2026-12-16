/**
 * A presentation (R2.16) in the artifact panel: one slide at a time with previous and next, the
 * full-screen "Present" mode, and its Export entries (PDF and Markdown, written by the app and
 * recorded in the envelope; Copy text).
 *
 * The slides are drawn by the bundled Marp in a sandboxed frame (`cortexapp://localhost/_slides`,
 * no network, no script from the deck). The frame tells this page how many slides it drew; this
 * page tells it which one to show. The frame takes no pointer or key events, so the page keeps
 * them. The slides keep the deck's own colours in either app theme; the stage around them
 * follows the theme, and the full-screen stage is black.
 */
import { call, callQuiet, shown } from '../core/call';
import type { PresentationExport, PresentationFormat } from '../core/generated/ipc';
import { h } from '../ui/h';
import { toast } from '../ui/overlay';
import { button, iconButton } from '../ui/ui';
import { appUrl } from './app-files';
import { addExport } from './artifact-model';
import { counter, type Move, moveForKey, panelMove, slideLabel, step } from './presentation-model';

/** Frames on screen by key, told the slide count when their deck is drawn. */
const frames = new Map<string, (count: number, at: number) => void>();
let frameCount = 0;

window.addEventListener('message', (e) => {
  const data = e.data as { slidesKey?: string; count?: number; at?: number } | null;
  if (!data?.slidesKey || typeof data.count !== 'number') return;
  frames.get(data.slidesKey)?.(data.count, typeof data.at === 'number' ? data.at : 0);
});

/** The slide each presentation was last on, so a redraw (View/Source, leaving Present) keeps it. */
const positions = new Map<string, number>();

interface SlideFrame {
  frame: HTMLIFrameElement;
  show: (at: number) => void;
  /** Repaints the stage around the slide. */
  paint: (bg: string) => void;
}

/** A frame drawing `code` on slide `at`, on a stage of colour `bg`; `onCount` hears the slide count. */
function slideFrame(code: string, at: number, bg: string, onCount: (count: number, at: number) => void): SlideFrame {
  const key = String(++frameCount);
  const params = new URLSearchParams({ code, key, at: String(at), bg });
  const frame = h('iframe', { class: 'slides-frame', sandbox: 'allow-scripts', tabindex: '-1', title: 'Slides', src: `${appUrl('_slides')}#${params.toString()}` });
  frames.set(key, (count, shownAt) => {
    if (!frame.isConnected) {
      frames.delete(key);
      return;
    }
    onCount(count, shownAt);
  });
  return {
    frame,
    show: (n) => frame.contentWindow?.postMessage({ slidesKey: key, show: n }, '*'),
    paint: (bg) => frame.contentWindow?.postMessage({ slidesKey: key, bg }, '*'),
  };
}

/**
 * The stage's colour in the current theme, as `rgb()` (what the frame accepts): the frame paints
 * it itself, since a transparent frame may get an opaque backdrop when its colour scheme differs.
 */
function stageColour(): string {
  const probe = h('div', { class: 'slides-stage-probe' });
  document.body.append(probe);
  const colour = getComputedStyle(probe).backgroundColor;
  probe.remove();
  return colour;
}

/** The panel's View of a presentation: the slide on a 16:9 stage, and its navigation bar. */
export function presentationView(id: string, content: string): HTMLElement {
  let at = positions.get(id) ?? 0;
  let count = 0;
  const label = h('span', { class: 'slides-label' });
  const go = (move: Move) => {
    if (!count) return;
    at = step(at, count, move);
    drawn.show(at);
    update();
  };
  const previous = iconButton({ icon: 'back', title: 'Previous slide', size: 'sm', onClick: () => go('previous') });
  const next = iconButton({ icon: 'forward', title: 'Next slide', size: 'sm', onClick: () => go('next') });
  const present = button({
    variant: 'secondary',
    size: 'sm',
    icon: 'play',
    label: 'Present',
    title: 'Show the slides full screen',
    onClick: () =>
      presentDeck(content, at, (ended) => {
        at = ended;
        drawn.show(at);
        update();
        root.focus();
      }),
  });
  const update = () => {
    positions.set(id, at);
    label.textContent = count ? slideLabel(at, count) : '';
    previous.disabled = at <= 0;
    next.disabled = at >= count - 1;
    present.disabled = count === 0;
  };
  const drawn = slideFrame(content, at, stageColour(), (n, shownAt) => {
    count = n;
    at = shownAt;
    update();
  });
  update();
  // The stage follows the app's theme when it changes while the deck is open.
  const repaint = () => {
    if (!root.isConnected) {
      themes.disconnect();
      return;
    }
    drawn.paint(stageColour());
  };
  const themes = new MutationObserver(repaint);
  themes.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme', 'class', 'style'] });
  const root = h(
    'div',
    {
      class: 'slides-view',
      tabindex: '0',
      on: {
        keydown: (e: KeyboardEvent) => {
          const move = panelMove(e.key);
          if (!move) return;
          e.preventDefault();
          go(move);
        },
      },
    },
    h('div', { class: 'slides-stage' }, h('div', { class: 'slides-box' }, drawn.frame)),
    h('div', { class: 'slides-bar' }, previous, label, next, h('span', { class: 'spacer' }), present)
  );
  return root;
}

/**
 * Shows the deck full screen from slide `at`: the window goes full screen, keys and clicks move,
 * Escape leaves; `done` is told the slide it ended on.
 */
function presentDeck(content: string, at: number, done: (at: number) => void) {
  let count = 0;
  const number = h('div', { class: 'presenting-counter no-translate' });
  const hint = h('div', { class: 'presenting-hint' }, 'Press Escape to leave.');
  const drawn = slideFrame(content, at, '#000', (n, shownAt) => {
    count = n;
    at = shownAt;
    number.textContent = counter(at, count);
  });
  const overlay = h('div', { class: 'presenting', tabindex: '-1', role: 'dialog', 'aria-label': 'Presentation' }, h('div', { class: 'presenting-stage' }, drawn.frame), number, hint);
  // The hint fades and the counter dims while nothing happens, so the slide is what shows.
  let idle = 0;
  const wake = () => {
    overlay.classList.remove('idle');
    window.clearTimeout(idle);
    idle = window.setTimeout(() => overlay.classList.add('idle'), 2500);
  };
  const go = (move: Move) => {
    if (move === 'leave') return leave();
    if (!count) return;
    at = step(at, count, move);
    drawn.show(at);
    number.textContent = counter(at, count);
    wake();
  };
  // Capture, before the page's own shortcuts (Escape closes panels and dialogs).
  const onKey = (e: KeyboardEvent) => {
    const move = moveForKey(e.key);
    if (!move) return;
    e.preventDefault();
    e.stopImmediatePropagation();
    go(move);
  };
  const leave = () => {
    window.removeEventListener('keydown', onKey, true);
    window.clearTimeout(idle);
    overlay.remove();
    void callQuiet('chat_set_fullscreen', { on: false });
    done(at);
  };
  overlay.addEventListener('click', () => go('next'));
  overlay.addEventListener('mousemove', wake);
  window.addEventListener('keydown', onKey, true);
  document.body.append(overlay);
  overlay.focus();
  wake();
  void callQuiet('chat_set_fullscreen', { on: true });
}

function exportAs(id: string, format: PresentationFormat) {
  void call<PresentationExport | null>('chat_export_presentation', { id, format })
    .then((done) => {
      if (!done) return;
      if (done.replaced > 0) toast('Some characters could not be written in the PDF.');
      else toast(format === 'pdf' ? 'Saved as PDF.' : 'Saved as Markdown.');
    })
    .catch(shown);
}

addExport('slides', { id: 'pdf', label: 'PDF', run: ({ artifact }) => exportAs(artifact.id, 'pdf') });
addExport('slides', { id: 'markdown', label: 'Markdown (.md)', run: ({ artifact }) => exportAs(artifact.id, 'markdown') });
addExport('slides', { id: 'copy', label: 'Copy text', action: 'copy' });
