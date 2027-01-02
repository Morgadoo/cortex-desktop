"""Performance on requests made here, in run.sh's throwaway repository and profile."""
import sqlite3
import sys
import time

from selenium.webdriver.common.by import By
from selenium.webdriver.common.keys import Keys

from code_ui import CodeUI
from common import Journey, click_text, connect, invoke, reply_ends, text_of, until
from suite import config_dir

d = connect(size=(1340, 840))
js = d.execute_script
j = Journey('performance', sys.argv[1], d)
ui = CodeUI(d)


def open_page():
    js("document.querySelector('.user-btn').click()")
    until(lambda: js("return !!document.querySelector('.usage-gauge')"), 'the month', 10)
    js("document.querySelector('.usage-gauge').click()")
    until(lambda: js("return !!document.querySelector('.measure-body > details')"), 'the monthly breakdown', 15)
    time.sleep(.4)


def report():
    return invoke(d, 'chat_usage_breakdown', {'days': 7})['report']


@j.step('a new profile has no requests')
def _():
    open_page()
    assert 'No requests yet' in text_of(d, '.performance') and not report()['requests']
    j.shot('empty')


@j.step('one request, a command that waits for approval, then a service failure')
def _():
    ui.add_demo()
    ui.new_task('Plan the school fair')
    until(lambda: len(report()['requests']) == 1, 'one request', 10)
    open_page()
    assert len(d.find_elements(By.CSS_SELECTOR, '.measure-requests summary')) == 1
    j.shot('one')
    ui.open_task('Plan the school fair')
    js("document.querySelector('.composer .mode-pill').click()")
    until(lambda: js("""const option = [...document.querySelectorAll('.menu button, .menu .menu-item')]
          .find(b=>b.textContent.includes('Asks before editing')); option?.click(); return !!option"""), 'the mode menu', 5)
    until(lambda: text_of(d, '.composer .mode-pill').strip() == 'Asks before editing', 'the approval mode', 10)
    ui.send('[mock:command] Write the file.')
    until(lambda: js("return !!document.querySelector('.approval-card')"), 'the approval card', 30)
    time.sleep(1.2)
    click_text(d, 'Continue', '.approval-card')
    reply_ends(d)
    until(lambda: report()['parts'][2] >= 1000, 'at least a second of waiting', 20)
    ui.send('[mock:fail] Check the dates.')
    until(lambda: report()['failures'], 'the failed service', 30)
    reply_ends(d)
    open_page()


@j.step('the page agrees with the recorded calls and waits and discloses no command')
def _():
    r = report()
    assert sum(r['parts']) == r['total'] == sum(x['ms'] for x in r['requests'])
    assert r['unknown'] and r['cost'] is None, r['models']
    assert any(model for model, *_ in r['failures'])
    assert any(s['wait'] and s['wait'] >= 1000 for x in r['requests'] for s in x['steps'] if not s['model'])
    text = text_of(d, '.performance')
    for words in ('Waiting for you', 'Median to first output', 'Ran a command', 'Not known', 'What failed', '× 1'):
        assert words in text, (words, text)
    assert 'ready.txt' not in str(r) and 'echo ready' not in text
    j.shot('light')
    return f"{r['measured']} measured, {r['parts'][2]} ms waiting, {r['unknown']} unpriced"


@j.step('the keyboard changes period and opens completed steps and the distinct month')
def _():
    d.find_element(By.CSS_SELECTOR, '.performance .seg.active').send_keys(Keys.END)
    until(lambda: text_of(d, '.performance .seg.active') == '30 days' and text_of(d, '.measure-requests'), '30 days', 10)
    for summary in d.find_elements(By.CSS_SELECTOR, '.measure-requests summary'):
        summary.send_keys(Keys.RETURN)
    until(lambda: 'Completed at' in text_of(d, '.measure-requests') and 'Waiting for you' in text_of(d, '.measure-requests'), 'completion times and approval', 10)
    j.shot('steps')
    d.find_element(By.CSS_SELECTOR, '.measure-body > details summary').send_keys(Keys.RETURN)
    until(lambda: 'By agent' in text_of(d, '.measure-body > details'), 'the separate month', 10)


@j.step('the page fits the available width in both directions')
def _():
    for lang, theme, title in [('en', 'dark', 'Performance'), ('pt', 'light', 'Desempenho'), ('ar', 'light', 'الأداء')]:
        js("localStorage.setItem('cortex.uiLanguage',arguments[0]); localStorage.setItem('theme',arguments[1]);window.before=true;location.reload()", lang, theme)
        until(lambda: js("return !window.before && !!document.querySelector('.user-btn')"), 'the profile', 30)
        open_page()
        assert text_of(d, '.performance h1') == title
        assert js("return getComputedStyle(document.querySelector('.performance')).direction") == ('rtl' if lang == 'ar' else 'ltr')
        j.shot(theme if lang == 'en' else lang)
        for width in (720, 360):
            js("const p=document.querySelector('.performance'); p.style.width=arguments[0]+'px'; p.querySelectorAll('details').forEach(e=>e.open=true)", width)
            time.sleep(.4)
            assert js("const p=document.querySelector('.performance'); return Math.abs(p.offsetWidth-arguments[0])<=1 && p.scrollWidth <= p.clientWidth+1", width), (lang, width)
            j.shot(f'{lang}-{width}')


@j.step('the 30-day command includes 1,800 more requests and their steps')
def _():
    # Keep this last: all earlier checks use only what the app itself recorded.
    before = len(report()['requests'])
    now = int(time.time() * 1000)
    with sqlite3.connect(config_dir() / 'chat' / 'traces.db') as db:
        db.executemany("""INSERT INTO runs(id,conversation,model,started_at,millis,model_ms,tool_ms,wait_ms,retry_ms,outcome)
            VALUES (?, 'missing', 'example', ?, 5000, 3000, 1000, 500, 0, 'done')""",
                       [(f'fixture-{i}', now-i*1440000) for i in range(1800)])
        for i in range(8):
            db.execute("""INSERT INTO model_calls(run,step,model,at,millis,input_tokens,output_tokens,cost,outcome,counted)
                SELECT id,?,model,started_at+?,375,20,30,0.01,'ok',1 FROM runs WHERE id LIKE 'fixture-%'""", (i, i))
        for i in range(15):
            db.execute("""INSERT INTO tool_calls(run,tool,at,millis,ok,run_ms,outcome)
                SELECT id,'filesystem__fs_read',started_at+?,50,1,50,'ok' FROM runs WHERE id LIKE 'fixture-%'""", (i,))
    db.close()
    d.set_script_timeout(60)
    elapsed, n, calls = d.execute_async_script("""const done=arguments[0], start=performance.now();
        window.__TAURI__.core.invoke('chat_usage_breakdown',{days:30}).then(({report:r})=>
          done([performance.now()-start,r.requests.length,r.requests.reduce((n,x)=>n+x.steps.length,0)]))""")
    assert n == before + 1800 and calls >= 41400, (n, calls)
    return f'{n} requests, {calls} steps, {elapsed:.0f} ms including IPC'


d.quit()
sys.exit(int(j.failed()))
