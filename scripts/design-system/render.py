"""Offline WebKitGTK smoke test and visual review sheets. See README.md."""
import argparse
import os
from pathlib import Path
import subprocess
import tempfile
import time

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]


def page(theme, rtl):
    app = ROOT / 'webview/styles/app'
    static = ROOT / 'webview/static/styles'
    order = (app / 'order.txt').read_text().splitlines()
    css = '\n'.join((app / entry.strip()).read_text() for entry in order
                    if entry.strip() and not entry.lstrip().startswith('#'))
    css = css.replace('@import url("tokens.css");', (static / 'tokens.css').read_text())
    css += (static / 'glass.css').read_text()
    return f'''<!doctype html><html lang="{'ar' if rtl else 'en'}" dir="{'rtl' if rtl else 'ltr'}"
    data-theme="{theme}" data-motion="reduced"><meta charset="utf-8">
    <meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'">
    <style>{css}
    main {{ padding: 20px; box-sizing: border-box; height: var(--page-height); overflow: hidden; }}
    main, .sample-stack {{ display: grid; gap: 16px; }}
    .sample-row {{ display: flex; flex-wrap: wrap; align-items: center; gap: 10px; }}
    * {{ transition: none !important; animation: none !important; caret-color: transparent !important; }}
    </style><body></body></html>'''


def capture(bundle, output, theme, width=680, rtl=False):
    import gi
    gi.require_version('Gtk', '3.0')
    gi.require_version('Gdk', '3.0')
    gi.require_version('WebKit2', '4.1')
    gi.require_foreign('cairo')
    from gi.repository import Gdk, GLib, Gtk, WebKit2

    Gtk.Settings.get_default().set_property('gtk-xft-dpi', 96 * 1024)
    Gdk.Screen.get_default().set_resolution(96)
    loop = GLib.MainLoop()
    window = Gtk.Window()
    size = (width, 1010)
    window.set_default_size(*size)
    view = WebKit2.WebView.new_with_context(WebKit2.WebContext.new_ephemeral())
    view.get_settings().set_hardware_acceleration_policy(WebKit2.HardwareAccelerationPolicy.NEVER)
    window.add(view)
    window.show_all()
    view.grab_focus()
    # Broadway has no window manager to deliver the initial focus event.
    event = Gdk.Event.new(Gdk.EventType.FOCUS_CHANGE)
    event.focus_change.window = window.get_window()
    event.focus_change.in_ = True
    window.send_focus_change(event)
    error = 'WebKit timed out'
    background = None

    def finish(reason):
        nonlocal error
        error = reason
        loop.quit()

    def snapshot(webview, result):
        try:
            surface = webview.get_snapshot_finish(result)
            if (surface.get_width(), surface.get_height()) != size:
                raise ValueError('Unexpected viewport')
            surface.write_to_png(str(output))
            finish(None)
        except Exception as exc:
            finish(str(exc))

    def rendered(webview, result):
        nonlocal background
        try:
            background = webview.call_async_javascript_function_finish(result).to_string()
            webview.get_snapshot(WebKit2.SnapshotRegion.VISIBLE, WebKit2.SnapshotOptions.NONE, None, snapshot)
        except Exception as exc:
            finish(str(exc))

    def loaded(webview, event):
        if event == WebKit2.LoadEvent.FINISHED:
            code = bundle + '\nreturn await Catalog.render();'
            webview.call_async_javascript_function(code, -1, None, None, None, None, rendered)

    view.connect('load-changed', loaded)
    view.connect('web-process-terminated', lambda *_: finish('Web process terminated'))
    timer = GLib.timeout_add_seconds(30, loop.quit)
    view.load_html(page(theme, rtl), None)
    loop.run()
    if error != 'WebKit timed out':
        GLib.source_remove(timer)
    window.destroy()
    if error:
        raise SystemExit(f'{output.name}: {error}')
    print(output.name, size, background)
    return background


def run(out):
    native = ROOT / 'node_modules/@esbuild/linux-x64/bin/esbuild'
    bundle = subprocess.check_output([
        native if native.exists() else ROOT / 'node_modules/.bin/esbuild', HERE / 'catalog.ts', '--target=es2020',
        '--bundle', '--format=iife', '--global-name=Catalog',
    ], text=True)
    out.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        os.chdir(tmp)
        os.environ.clear()
        os.environ.update(PATH='/usr/bin:/bin', LANG='C.UTF-8', HOME=tmp, TMPDIR=tmp,
                          XDG_RUNTIME_DIR='.', GDK_BACKEND='broadway', BROADWAY_DISPLAY=':5',
                          GSETTINGS_BACKEND='memory', NO_AT_BRIDGE='1', GDK_SCALE='1',
                          WEBKIT_DISABLE_DMABUF_RENDERER='1')
        server = subprocess.Popen(['broadwayd', '--unixsocket=display.sock', ':5'])
        try:
            for _ in range(100):
                if Path('display.sock').exists():
                    break
                time.sleep(0.01)
            else:
                raise SystemExit('Private Broadway display unavailable')
            light = capture(bundle, out / 'design-light.png', 'light')
            dark = capture(bundle, out / 'design-dark.png', 'dark')
            if light == dark:
                raise SystemExit('Theme backgrounds did not change')
            capture(bundle, out / 'design-narrow.png', 'light', width=360)
            capture(bundle, out / 'design-rtl.png', 'dark', rtl=True)
        finally:
            server.terminate()
            server.wait()
            os.chdir(ROOT)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('output', type=Path, help='Directory for design-*.png')
    run(parser.parse_args().output.resolve())
