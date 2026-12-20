/** Settings cards for the look: theme, accent, background, readability and the interface language. */
import { invoke } from '../core/call';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { toast } from '../ui/overlay';
import { state } from '../core/state';
import { button, card, switchInput } from '../ui/ui';
import { setGlassIntensity, setGlassMaterial, setMaterial, setReduceTransparency, storedMaterial, type Material } from '../theme/appearance';
import { GLASS_MATERIALS, glassMaterialPref, reduceTransparencyPref, storedIntensity } from '../theme/glass-material';
import {
  ACCENTS,
  BACKDROPS,
  BACKGROUNDS,
  backdropPreview,
  backdropVeil,
  setBackdrop,
  setBackdropImage,
  setBackdropVeil,
  storedBackdrop,
  TEXT_SIZES,
  ZOOMS,
  ANIMATIONS,
  type Animations,
  accentHex,
  readability,
  setAccent,
  setBackground,
  setReadability,
  storedAccent,
  storedBackground,
  type TextSize,
} from '../theme/appearance';
import { effectiveLanguage, setStoredLanguage, storedLanguage } from '../core/i18n';
import { type Theme, setTheme, storedTheme } from '../theme/theme';
import { row } from './row';
import { activity, type IndicatorStyle, INDICATOR_STYLES } from '../ui/activity';
import { loader } from '../ui/loader';
import type { CardContext, Cards } from './card';
import { plural } from '../core/plural';
import { refreshHighlights } from '../ui/highlight';
import { highlightCode, showDisclaimer } from '../core/prefs';

/**
 * The interface language (LibreChat's multilingual UI). Portuguese, Spanish, French and German
 * ship complete; the others are translated by the chosen model once, then kept.
 */
function languageCard(): HTMLElement {
  const box = card(h('h3', {}, 'Language'));
  void (async () => {
    const languages = await invoke<[string, string][]>('chat_ui_languages').catch(() => [] as [string, string][]);
    const stored = storedLanguage();
    const current = effectiveLanguage(languages.map(([c]) => c));
    const select = h(
      'select',
      { class: 'input', 'aria-label': 'Interface language' },
      h('option', { value: 'auto', selected: stored === 'auto' }, 'Automatic (the system’s language)'),
      h('option', { value: '', selected: stored === '' }, 'English'),
      ...languages.map(([code, name]) => h('option', { value: code, selected: stored === code, class: 'no-translate' }, name))
    );
    select.addEventListener('change', () => {
      setStoredLanguage(select.value);
      location.reload();
    });
    const extra = h('div', {});
    if (current) {
      const cov = await invoke<{ known: number; total: number }>('chat_ui_coverage', { code: current }).catch(() => null);
      if (cov && cov.known < cov.total) {
        const missing = cov.total - cov.known;
        const status = h('p', { class: 'muted small' }, `${cov.known} of ${cov.total} interface texts are translated.`);
        const go = button({
          variant: 'secondary',
          icon: 'sparkle',
          label: 'Translate the rest with your model',
          title: plural(missing, { one: '{0} text, in a few requests to {1}', other: '{0} texts, in a few requests to {1}' }, state.model ?? 'your default model'),
          onClick: async () => {
            if (!state.model) return toast('Choose a model first.', 'error');
            clear(status, activity('loading'), ' ', plural(missing, { one: 'Translating {0} text…', other: 'Translating {0} texts…' }));
            try {
              const after = await invoke<{ known: number; total: number }>('chat_translate_ui', { model: state.model, code: current });
              toast(`${after.known} of ${after.total} translated. Reloading…`);
              setTimeout(() => location.reload(), 900);
            } catch (e) {
              clear(status, String(e));
            }
          },
        });
        extra.append(status, h('div', { class: 'card-actions start' }, go));
      }
    }
    box.append(row('Interface language', 'Menus, buttons and settings. Answers follow the language you write in. Only the app’s own text is translated, never your chats.', select), extra);
  })();
  return box;
}

function themeCard(ctx: CardContext): HTMLElement {
  const current = storedTheme();
  const option = (theme: Theme, label: string, ic: string) =>
    h(
      'button',
      {
        class: `theme-option${current === theme ? ' active' : ''}`,
        on: {
          click: () => {
            setTheme(theme);
            ctx.redraw();
          },
        },
      },
      icon(ic, 22),
      label
    );
  return card(h('h3', {}, 'Theme'), h('div', { class: 'theme-options' }, option('light', 'Light', 'sun'), option('dark', 'Dark', 'moon'), option('system', 'System', 'monitor')));
}

function readabilityCard(): HTMLElement {
  // Readability: chat text size, the zoom of the whole interface and contrast.
  const r = readability();
  const sizeSelect = h(
    'select',
    { class: 'input select-sm' },
    TEXT_SIZES.map((t) => h('option', { value: t.id, selected: t.id === r.textSize }, `${t.label} (${t.px}px)`))
  );
  sizeSelect.addEventListener('change', () => setReadability({ textSize: sizeSelect.value as TextSize }));
  const zoomSelect = h(
    'select',
    { class: 'input select-sm' },
    ZOOMS.map((z) => h('option', { value: String(z), selected: Math.abs(z - r.zoom) < 0.001 }, `${Math.round(z * 100)}%`))
  );
  zoomSelect.addEventListener('change', () => setReadability({ zoom: Number(zoomSelect.value) }));
  return card(
    h('h3', {}, 'Readability'),
    row('Chat text size', 'Messages and answers; the rest of the interface keeps its size.', sizeSelect),
    row('Interface zoom', 'Everything, larger or smaller. Ctrl+= and Ctrl+- step it, Ctrl+0 resets.', zoomSelect),
    row(
      'High contrast',
      'Stronger text, borders and focus rings, and underlined links.',
      switchInput(r.highContrast, (v) => setReadability({ highContrast: v }))
    ),
    row(
      'Reduce transparency',
      'Menus, dialogs, the message box and the panel over a picture become opaque, without blur or light. Also on when the system asks for it.',
      switchInput(reduceTransparencyPref.get(), (v) => setReduceTransparency(v))
    ),
    row(
      'Highlight code',
      '',
      switchInput(highlightCode.get(), (v) => {
        highlightCode.set(v);
        refreshHighlights();
      })
    ),
    row(
      'Show the “AI can make mistakes” note',
      'A reminder under the message box to check answers. Applies to chats you open next.',
      switchInput(showDisclaimer.get(), (v) => showDisclaimer.set(v))
    )
  );
}

/** Animations (advanced): how much the interface moves, from following the system to none. */
function animationsRow(): HTMLElement {
  const current = readability().animations;
  const select = h(
    'select',
    { class: 'input select-sm', 'aria-label': 'Animations' },
    ANIMATIONS.map((a) => h('option', { value: a.id, selected: a.id === current }, a.label))
  );
  select.addEventListener('change', () => setReadability({ animations: select.value as Animations }));
  return row('Animations', 'Reduced keeps short fades without movement; off shows everything at once, also the text of an answer.', select);
}

/** How each animation is named in the Loading animation row. */
const INDICATOR_NAMES: Record<IndicatorStyle, string> = {
  drift: 'Drift',
  orbit: 'Orbit',
  sync: 'Sync',
  matrix: 'Matrix',
  sigma: 'Sigma',
};

/** Loading animation: each choice shows its own animation, moving, so the choice is made by looking. */
function indicatorRow(): HTMLElement {
  const choices = h('div', { class: 'loader-options', role: 'radiogroup', 'aria-label': 'Loading animation' });
  const draw = () => {
    const current = readability().indicator;
    clear(
      choices,
      INDICATOR_STYLES.map((style) =>
        h(
          'button',
          {
            class: `loader-option${style === current ? ' active' : ''}`,
            role: 'radio',
            'aria-checked': String(style === current),
            on: {
              click: () => {
                setReadability({ indicator: style });
                draw();
              },
            },
          },
          h('span', { class: 'loader-option-preview' }, loader(style, 24)),
          h('span', {}, INDICATOR_NAMES[style])
        )
      )
    );
  };
  draw();
  return h('div', { class: 'setting-row setting-row-stacked' }, h('div', {}, h('strong', {}, 'Loading animation'), h('small', { class: 'muted' }, 'What moves while Cortex thinks or works, everywhere it waits.')), choices);
}

function materialCard(ctx: CardContext): HTMLElement {
  // Material: solid surfaces, or Liquid Glass (Apple's 2025 design language).
  const materials: [Material, string, string][] = [
    ['glass', 'Liquid Glass', 'Translucent, lightly lit glass'],
    ['solid', 'Solid', 'Opaque surfaces'],
  ];
  const materialRow = h(
    'div',
    { class: 'theme-options' },
    materials.map(([id, label, hint]) =>
      h(
        'button',
        {
          class: `theme-option material-${id}${storedMaterial() === id ? ' active' : ''}`,
          title: hint,
          on: {
            click: () => {
              setMaterial(id);
              ctx.redraw();
            },
          },
        },
        h('span', { class: `material-swatch ${id}` }),
        label
      )
    )
  );
  return card(
    h('h3', {}, 'Material'),
    h('p', { class: 'muted' }, 'Liquid Glass gives the message box, menus, dialogs and question cards a light glass finish: what is behind them shows through, blurred, under a thin bright rim. Solid keeps them opaque.'),
    materialRow,
    storedMaterial() === 'glass' ? glassOptions(ctx) : null
  );
}

/**
 * With Liquid Glass: how much glass (openspec glass-materials). Three materials and an intensity;
 * text on the glass keeps its contrast whatever is chosen (theme/glass-backdrop.ts raises the tint).
 */
function glassOptions(ctx: CardContext): HTMLElement {
  const current = glassMaterialPref.get();
  const options = h(
    'div',
    { class: 'theme-options glass-materials', role: 'radiogroup', 'aria-label': 'Glass' },
    GLASS_MATERIALS.map((m) =>
      h(
        'button',
        {
          type: 'button',
          role: 'radio',
          'aria-checked': String(current === m.id),
          class: `theme-option${current === m.id ? ' active' : ''}`,
          title: m.hint,
          on: {
            click: () => {
              setGlassMaterial(m.id);
              ctx.redraw();
            },
          },
        },
        h('span', { class: `material-swatch glass glass-${m.id}` }),
        m.label
      )
    )
  );
  const intensity = h('input', { type: 'range', min: '0', max: '100', step: '5', value: String(storedIntensity()), 'aria-label': 'Glass intensity' });
  intensity.addEventListener('input', () => setGlassIntensity(Number(intensity.value)));
  return h('div', { class: 'glass-options' }, options, row('Glass intensity', 'Higher: clearer glass, a stronger blur and a brighter rim. Lower: closer to solid. Text stays readable either way.', intensity));
}

function accentCard(ctx: CardContext): HTMLElement {
  const dark = document.documentElement.dataset.theme !== 'light';

  // Accent: a row of swatches, then a custom colour.
  const accent = storedAccent();
  const custom = accent.startsWith('#');
  const themeSwatch = h(
    'button',
    {
      type: 'button',
      class: `swatch theme${accent === 'theme' ? ' active' : ''}`,
      title: 'Match the background palette',
      'aria-label': 'Accent from the palette',
      'aria-pressed': String(accent === 'theme'),
      style: { '--swatch': accentHex(dark, 'theme') },
      on: {
        click: () => {
          setAccent('theme');
          ctx.redraw();
        },
      },
    },
    accent === 'theme' ? icon('check', 14) : icon('sparkle', 14)
  );
  const swatches = ACCENTS.map((a) =>
    h(
      'button',
      {
        type: 'button',
        class: `swatch${accent === a.id ? ' active' : ''}`,
        title: a.label,
        'aria-label': `${a.label} accent`,
        'aria-pressed': String(accent === a.id),
        style: { '--swatch': dark ? a.dark : a.light },
        on: {
          click: () => {
            setAccent(a.id);
            ctx.redraw();
          },
        },
      },
      accent === a.id ? icon('check', 14) : null
    )
  );
  const picker = h('input', { type: 'color', class: 'color-input', value: custom ? accent : accentHex(false), title: 'Custom colour', 'aria-label': 'Custom accent colour' });
  picker.addEventListener('input', () => setAccent(picker.value));
  picker.addEventListener('change', () => ctx.redraw());
  const customSwatch = h('label', { class: `swatch custom${custom ? ' active' : ''}`, title: 'Custom colour', style: custom ? { '--swatch': accentHex(dark) } : {} }, custom ? icon('check', 14) : icon('palette', 15), picker);
  const preview = h(
    'div',
    { class: 'accent-preview' },
    button({ variant: 'primary', size: 'sm', label: 'Primary' }),
    h('span', { class: 'chip chip-accent' }, icon('workflow', 14), h('span', { class: 'chip-label' }, 'Workflow')),
    h('span', { class: 'status-badge tone-accent' }, 'Preview'),
    h('a', { href: '#', on: { click: (e: Event) => e.preventDefault() } }, 'A link'),
    switchInput(true, () => {}, 'Example switch')
  );
  return card(
    h('h3', {}, 'Accent colour'),
    h('p', { class: 'muted' }, 'The first swatch follows the background palette. Used for primary buttons, links, selections, focus rings and highlights.'),
    h('div', { class: 'swatches' }, themeSwatch, swatches, customSwatch),
    preview
  );
}

function backgroundCard(ctx: CardContext): HTMLElement {
  const dark = document.documentElement.dataset.theme !== 'light';
  const accent = storedAccent();
  // Background: tiles that preview the palette in the current theme.
  const background = storedBackground();
  const tiles = BACKGROUNDS.map((b) => {
    const surface = dark ? b.dark : b.light;
    return h(
      'button',
      {
        type: 'button',
        class: `bg-tile${background === b.id ? ' active' : ''}`,
        'aria-pressed': String(background === b.id),
        on: {
          click: () => {
            setBackground(b.id);
            ctx.redraw();
          },
        },
      },
      h(
        'span',
        { class: 'bg-thumb', style: { background: surface.bg } },
        h('span', { class: 'bg-thumb-side', style: { background: surface.sidebar } }),
        h('span', { class: 'bg-thumb-card', style: { background: surface.elevated } }, h('span', { class: 'bg-thumb-dot', style: { background: accent === 'theme' ? (dark ? b.accent.dark : b.accent.light) : accentHex(dark) } })),
        h('span', { class: 'bg-thumb-bubble', style: { background: surface.bubble } })
      ),
      h('span', { class: 'bg-label' }, b.label, background === b.id ? icon('check', 14) : null)
    );
  });
  return card(
    h('h3', {}, 'Background and palette'),
    h(
      'p',
      { class: 'muted' },
      dark ? 'The palette for the window, sidebar and cards. Each one has a light version that follows the theme.' : 'The palette for the window, sidebar and cards. Each one has a dark version that follows the theme.'
    ),
    h('div', { class: 'bg-tiles' }, tiles),
    h(
      'div',
      { class: 'card-actions start' },
      button({
        variant: 'subtle',
        size: 'sm',
        icon: 'reset',
        label: 'Reset appearance',
        onClick: () => {
          setAccent('theme');
          setBackground('default');
          setBackdrop('none');
          ctx.redraw();
        },
      })
    )
  );
}

/** A picture behind the conversation: with the background, its advanced companion. */
function backdropCard(ctx: CardContext): HTMLElement {
  // Backdrop: a picture behind the conversation.
  const backdrop = storedBackdrop();
  const pick = () => {
    const input = h('input', { type: 'file', accept: 'image/*', class: 'hidden' });
    document.body.append(input);
    input.addEventListener('change', () => {
      const file = input.files?.[0];
      input.remove();
      if (file)
        void setBackdropImage(file)
          .then(() => ctx.redraw())
          .catch((e) => toast(String(e instanceof Error ? e.message : e), 'error'));
    });
    input.click();
  };
  const backdropTiles = BACKDROPS.map((b) => {
    const preview = backdropPreview(b.id);
    const empty = b.id === 'custom' && !preview;
    return h(
      'button',
      {
        type: 'button',
        class: `bg-tile${backdrop === b.id ? ' active' : ''}`,
        'aria-pressed': String(backdrop === b.id),
        on: {
          click: () => {
            if (b.id === 'custom') pick();
            else {
              setBackdrop(b.id);
              ctx.redraw();
            }
          },
        },
      },
      // The backdrop in miniature in a sketch of the window: beside the sidebar (it fills only the
      // main area, as in the app), under the glass message box and a reply bubble.
      h(
        'span',
        { class: 'bg-thumb backdrop-thumb', style: { background: empty ? 'var(--bg-input)' : 'var(--bg)' } },
        empty
          ? icon('upload', 18)
          : [
              preview ? h('span', { class: 'backdrop-thumb-main', style: { background: preview } }) : null,
              h('span', { class: 'bg-thumb-side', style: { background: 'var(--bg-sidebar)' } }),
              h('span', { class: 'bg-thumb-card backdrop-thumb-glass' }),
              h('span', { class: 'bg-thumb-bubble', style: { background: 'var(--bg-bubble)' } }),
            ],
        b.id === 'custom' && !empty ? h('span', { class: 'backdrop-thumb-change' }, icon('upload', 14)) : null
      ),
      h('span', { class: 'bg-label' }, b.label, backdrop === b.id ? icon('check', 14) : null)
    );
  });
  const veil = h('input', { type: 'range', min: '0', max: '0.95', step: '0.05', value: String(backdropVeil()) });
  veil.addEventListener('input', () => setBackdropVeil(Number(veil.value)));
  return card(
    h('h3', {}, 'Backdrop'),
    h('p', { class: 'muted' }, 'A picture behind your chats. Your own picture stays on this device; the veil keeps the text readable on it.'),
    h('div', { class: 'bg-tiles' }, backdropTiles),
    backdrop === 'custom' ? row('Veil', 'How much the page colour covers your picture.', veil) : null
  );
}

/** The cards of this module, by the schema's setting id (see `cards.ts`). */
export const appearanceCards = {
  language: languageCard,
  theme: themeCard,
  readability: readabilityCard,
  'accent-colour': accentCard,
  'background-and-palette': (ctx) => [backgroundCard(ctx), backdropCard(ctx)],
  material: materialCard,
  animations: animationsRow,
  'loading-animation': indicatorRow,
} satisfies Cards;
