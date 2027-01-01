# Offline component catalog

Run from the repository root on Linux with the project's installed esbuild,
Python 3 with PyGObject and Cairo bindings, GTK 3 with `broadwayd`, and
WebKitGTK 4.1. The command creates the output directory and replaces four PNGs:

```sh
python3 -B scripts/design-system/render.py "$(git rev-parse --git-common-dir)/claude-tools/shots"
```

| File | Theme | Viewport | Sample |
| --- | --- | --- | --- |
| `design-light.png` | Light | 680 × 1010 | English |
| `design-dark.png` | Dark | 680 × 1010 | English |
| `design-narrow.png` | Light | 360 × 1010 | English |
| `design-rtl.png` | Dark | 680 × 1010 | Arabic, right to left |

`catalog.ts` calls all 14 factories in `webview/pages/app/ui/ui.ts` with
synthetic data. The runner joins the production CSS in `webview/styles/app/order.txt`
order, inlines the tokens and includes `glass.css`. Fixture CSS arranges the
examples and freezes transitions, animations and the caret. Each capture uses
an ephemeral WebKit context on a private Broadway Unix socket with a temporary
home, no Tauri bridge and a content security policy blocking external resources.
It needs no running app, download, account or display server.

The test checks the reduced-motion token and a glass toast surface, clicks the
switch and List segment, dispatches arrow and Home keys, checks panel linkage,
dialog spacing and field associations, focuses the name input and checks
the callback, selection, focus shadow, disabled opacity, tab backgrounds and
direction, viewport bounds of the main groups and controls, snapshot size and
different theme backgrounds. It also shows a notice and checks that it covers
nothing and takes no focus. Failures exit nonzero. Inspect the images for
default and selected controls, focus, disabled/busy saving, success and error
badges, empty state and dialog layout. In RTL, check the back arrow, mixed
filename text and close button spacing.

The images are review aids; fonts and rendering vary by host. The dialog is
shown inline, the tabs are static examples and the Arabic labels are fixture
copy. Test real consumers separately for keyboard navigation, focus restoration,
accessible names and descriptions, translations, clipping within controls,
glass contrast, motion and platform-specific behavior.
