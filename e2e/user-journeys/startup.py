"""December audit fixture, then offline navigation through secondary pages."""
import json
import os
from datetime import datetime, timezone
from pathlib import Path
from time import monotonic

from common import ROOT, connect, skip_welcome, until

home = Path(os.environ['XDG_CONFIG_HOME']) / 'io.github.morgadoo.cortex-desktop' / 'chat'
chats = home / 'conversations'
chats.mkdir()
stamp = datetime.now(timezone.utc).isoformat()
projects = []
for i in range(200):
    pid = f'project-{i}'
    projects.append(dict(id=pid, name=pid, instructions='', tone='', icon='', libraryId=None, shareChats=True))
    chat = dict(schema=2, id=f'chat-{i}', title=f'Chat {i}', projectId=pid, agentId='helper',
                createdAt=stamp, updatedAt=stamp, messages=[])
    (chats / f'chat-{i}.json').write_text(json.dumps(chat))
(home / 'projects.json').write_text(json.dumps(projects))
messages = [dict(role='assistant' if i % 2 else 'user', content=[dict(type='text', text=f'Item {i} ' + 'sample text ' * 25)])
            for i in range(500)]
(chats / 'long.json').write_text(json.dumps(dict(schema=2, id='long', title='Long chat', pinned=True,
                                               createdAt=stamp, updatedAt=stamp, messages=messages)))

start = monotonic()
d = connect(skip=False)
js = d.execute_script


def visible(selector):
    return until(lambda: js('return document.querySelector(arguments[0])', selector), selector, 10)


def click(selector):
    # Counts can replace a tab between two WebDriver calls.
    until(lambda: js('const b = document.querySelector(arguments[0]); b?.click(); return !!b', selector), selector, 10)


try:
    frame = d.execute_async_script('''
        const done = arguments[0];
        function check() {
          if (document.querySelector('.welcome-top button')) requestAnimationFrame(() => done(performance.now()));
          else requestAnimationFrame(check);
        }
        check();
    ''')
    elapsed = (monotonic() - start) * 1000
    print(f'pass startup: welcome frame {frame:.0f} ms from navigation, {elapsed:.0f} ms including driver')
    marks = js("return performance.getEntriesByType('mark').filter(m => ['shell','welcome'].includes(m.name)).map(m => [m.name, m.startTime])")
    if marks:
        print('Frame marks:', marks)
    assert skip_welcome(d)
    visible('[data-chat-id="long"]')
    click('[data-nav=agents]')
    visible('.agent-grid')
    until(lambda: js("""const b = [...document.querySelectorAll('.sidebar button')].find(b => b.textContent.trim() === 'Activity');
                       if (b) b.click(); return !!b;"""), 'Activity button', 10)
    visible('.activity-page .activity-row')
    # Whiteboard is a gallery type. Seed a manifest after timing, as in the envelope tests.
    board = json.loads((ROOT / 'docs/schemas/examples/hub-source.artifact.json').read_text())
    board.update(type='whiteboard', title='Journey board')
    folder = home / 'artifact-store' / 'artifacts' / '2026' / board['id']
    folder.mkdir(parents=True)
    (folder / 'artifact.json').write_text(json.dumps(board))
    click('[data-nav=library]')
    click('[data-tab=notes]')
    visible('.notes-page')
    click('[data-tab=artifacts]')
    visible('.gallery .kind-whiteboard')
    js("const select = document.querySelector('.gallery-kind'); select.value = 'whiteboard'; select.dispatchEvent(new Event('change'))")
    assert visible('.gallery .kind-whiteboard .gallery-title').text == 'Journey board'
    click('[data-nav=projects]')
    click('.projects-page .project-row')
    visible('.project-page .project-tabs')
    click('[data-nav=settings]')
    visible('.settings-search').send_keys('model')
    visible('.settings-body')
    print('pass Agents, Activity, Notes, Whiteboard filter, project and Settings')
finally:
    d.quit()
