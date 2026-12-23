"""December audit fixture. Run through run.sh history, in its disposable profile only."""
import json
import os
import pathlib
import subprocess
import time

from common import connect, skip_welcome, wait_for

assert os.getenv('INSIDE_DBUS') and os.getenv('INSIDE_XVFB')
home = pathlib.Path(os.environ['XDG_CONFIG_HOME']) / 'io.github.morgadoo.cortex-desktop' / 'chat'
(home / 'conversations').mkdir()
now = time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime())


def seed(cid, pid, messages):
    chat = dict(schema=2, id=cid, title=cid, projectId=pid, createdAt=now, updatedAt=now,
                messages=messages, pinned=not pid, agentId='agent' if pid else None)
    (home / 'conversations' / f'{cid}.json').write_text(json.dumps(chat))


projects = []
for i in range(200):
    projects.append(dict(id=f'p{i}', name=f'Project {i}', instructions='', tone='', icon='', libraryId=None, shareChats=True))
    seed(f'run{i}', f'p{i}', [])
(home / 'projects.json').write_text(json.dumps(projects))
seed('long', None, [dict(role='assistant' if i % 2 else 'user',
                         content=[dict(type='text', text=f'Item {i} ' + 'sample text ' * 25)]) for i in range(500)])
d = connect(skip=False)
js = d.execute_script


def rss():
    # Restrict process accounting to the driver's own process group.
    rows = subprocess.check_output(['ps', '-eo', 'pgid=,rss=,comm='], text=True).splitlines()
    return sum(int(size) for row in rows for group, size, name in [row.split(maxsplit=2)]
               if group == os.environ['HISTORY_DRIVER'] and name.startswith(('cortex-desktop', 'WebKitNetwork', 'WebKitWeb')))


def click(selector, target, count):
    elapsed = d.execute_async_script('''
        const [selector,target,count,done] = arguments;
        const el = document.querySelector(selector);
        if (!el) return done(-1);
        const start = performance.now();
        el.click();
        function frame() {
          if (document.querySelectorAll(target).length >= count)
            requestAnimationFrame(() => done(performance.now()-start));
          else if (performance.now()-start > 8000) done(-2);
          else requestAnimationFrame(frame);
        }
        frame();''', selector, target, count)
    assert elapsed >= 0, (selector, target, elapsed)
    return elapsed


def scroll_up(top):
    # The wheel first: a scroll with no wheel, key or press is the app's own, and it keeps to the end.
    js('''const s = document.querySelector('.chat-scroll');
          s.dispatchEvent(new WheelEvent('wheel', {deltaY: -400, bubbles: true}));
          s.scrollTop = arguments[0];''', top)


try:
    skip_welcome(d)
    time.sleep(2)
    print('idle KiB', rss(), flush=True)
    if os.getenv('HISTORY_BYTES'):
        js('''const fetch = window.fetch; window.sizes = [];
              window.fetch = async (...args) => {
                const r = await fetch(...args);
                if (String(args[0]).includes('chat_get_conversation'))
                  r.clone().arrayBuffer().then(b => sizes.push(b.byteLength));
                return r;
              }''')
    for cycle in range(3):
        ms = click('.conv-link[data-chat-id="long"]', '.turn', 1)
        if not cycle:
            time.sleep(2)
            print('open KiB', rss(), flush=True)
        mounted = js("return document.querySelectorAll('.turn').length")
        print('open ms', ms, 'mounted', mounted, flush=True)
        click('[data-nav=projects]', '.projects-page .project-row', 200)
        click('[data-nav=agents]', '.sidebar-section .nav-link', 1)
        click('.sidebar-section .nav-link', '.activity-row', 200)
        click('[data-nav=chat]', '.conv-link[data-chat-id="long"]', 1)
    if os.getenv('HISTORY_BYTES'):
        print('response bytes', js('return sizes'))
    elif not os.getenv('HISTORY_BASELINE'):
        click('.conv-link[data-chat-id="long"]', '.turn[data-index="499"]', 1)
        assert mounted < 40
        scroll_up(0)
        assert wait_for(lambda: js('''return !!document.querySelector('.turn[data-index="439"]')'''), 8, .05)
        assert js('''const s = document.querySelector('.chat-scroll');
                     const t = document.querySelector('.turn[data-index="440"]');
                     return Math.abs(t.getBoundingClientRect().top - s.getBoundingClientRect().top - 8) < 2''')
        js('''document.dispatchEvent(new KeyboardEvent('keydown', {key:'f',ctrlKey:true}));
              const input = document.querySelector('.modal input[type=search]');
              input.value = 'Item 2 sample';
              input.dispatchEvent(new KeyboardEvent('keydown', {key:'Enter'}));''')
        assert wait_for(lambda: js('''const t = document.querySelector('.turn.flash[data-index="2"]');
                                      return t && t.getBoundingClientRect().top > 0 && t.getBoundingClientRect().top < innerHeight'''), 10, .05)
        assert js('''const t = document.querySelector('.turn[data-index="2"]');
                     Object.defineProperty(navigator, 'clipboard', {configurable:true, value:{writeText: async text => {window.copied = text}}});
                     t.querySelector('[title="Copy"]').click();
                     delete navigator.clipboard;
                     return window.copied.startsWith('Item 2 sample')''')
        assert js('''const t = document.querySelector('.turn[data-index="2"]');
                     t.querySelector('[title="Edit"]').click();
                     return t.querySelector('textarea').value.startsWith('Item 2 sample')''')
        js("document.querySelector('.edit-box .btn-secondary').click()")
        assert wait_for(lambda: js('''return !!document.querySelector('.turn[data-index="2"] .bubble-text')'''), 8, .1)
        js("document.querySelector('.jump-btn').click()")
        assert wait_for(lambda: js('''const s = document.querySelector('.chat-scroll');
                                      return !!s.querySelector('.turn[data-index="499"]') && s.scrollHeight - s.scrollTop - s.clientHeight < 3'''), 8, .1)
        js("localStorage.setItem('cortex.showAdvanced', 'on'); document.querySelector('.crumb-title').click()")
        js('''[...document.querySelectorAll('.menu-item')].find(e => e.textContent.trim() === 'More…').click()''')
        js('''[...document.querySelectorAll('.menu-item')].find(e => e.textContent.trim() === 'Select messages').click()''')
        assert wait_for(lambda: js("return document.querySelectorAll('.turn-check').length === 500"), 8, .1)
        js('''document.querySelector('.turn[data-index="2"] .turn-check').click();
              document.querySelector('.turn[data-index="499"] .turn-check').click()''')
        assert js("return document.querySelectorAll('.turn.selected').length") == 2
        js("document.dispatchEvent(new KeyboardEvent('keydown', {key:'Escape'}))")
        assert js("return document.querySelectorAll('.turn').length") < 40
        # The source of a branch must be the original answer, not its position in the window.
        js('''document.dispatchEvent(new KeyboardEvent('keydown', {key:'f',ctrlKey:true}));
              const input = document.querySelector('.modal input[type=search]');
              input.value = 'Item 3 sample';
              input.dispatchEvent(new KeyboardEvent('keydown', {key:'Enter'}));''')
        more = '''document.querySelector('.turn[data-index="3"] [title="More actions"]')'''
        assert wait_for(lambda: js(f"return !!{more}"), 8, .1)
        js(f"{more}.click()")
        js("[...document.querySelectorAll('.menu-item')].find((b) => b.textContent.trim() === 'Branch from here…').click()")
        js('''[...document.querySelectorAll('.menu-item')].find(e => e.textContent.trim() === 'With attached files').click()''')
        assert wait_for(lambda: js('''return document.querySelector('.transcript')?.dataset.chat !== 'long' &&
                                      document.querySelectorAll('.turn[data-index]').length === 4'''), 8, .1)
        click('.conv-link[data-chat-id="long"]', '.turn[data-index="499"]', 1)
        # Feed the desktop event listener without configuring or calling a model.
        js('''window.feed = (type, text) => window.__TAURI_INTERNALS__.invoke('plugin:event|emit', {
                event: 'chat://event', payload: {conversationId:'long', type, text}
              });
              feed('started').then(() => feed('text', 'First piece. '))''')
        assert wait_for(lambda: js('''return document.querySelector('.turn.live')?.textContent.includes('First piece.')'''), 8, .1)
        scroll_up(5000)
        assert wait_for(lambda: js("return document.querySelector('.jump-btn').classList.contains('visible')"), 5, .1)
        js("window.reading = document.querySelector('.chat-scroll').scrollTop; feed('text', 'Second piece.')")
        assert wait_for(lambda: js('''return document.querySelector('.turn.live')?.textContent.includes('Second piece.')'''), 8, .1)
        assert js("return document.querySelector('.chat-scroll').scrollTop === reading")
        print('pass history: anchor, find, copy, edit, jump to latest, selection, live streaming and branch')
finally:
    d.quit()
