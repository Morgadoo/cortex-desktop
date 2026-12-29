"""The welcome can check a different server without sending a key to the saved endpoint."""
import os
import sys

from selenium.webdriver.common.by import By
from selenium.webdriver.common.keys import Keys
from selenium.webdriver.support.ui import Select

from common import Journey, click_text, connect, invoke, mock_requests, model_calls, reply, text_of, until

visit = sys.argv[2]
d = connect(skip=False)
j = Journey('compatible-' + visit, sys.argv[1], d)
js = d.execute_script
base = os.environ['CORTEX_MOCK_URL'] + '/team/v1'


def field(selector):
    return d.find_element(By.CSS_SELECTOR, '.welcome ' + selector)


if visit == 'setup':
    @j.step('Choose a server and explicitly check its address with a new key')
    def _():
        until(lambda: field('.welcome-foot .btn-primary'), 'first step').send_keys(Keys.RETURN)
        until(lambda: field('input[value=cloud]'), 'service step').send_keys(Keys.SPACE)
        services = Select(until(lambda: field('.welcome-panel select'), 'service list'))
        services.select_by_value('openai')
        field('input[type=password]').send_keys('not-for-the-new-server')
        services.select_by_value('compatible')
        address = field('input[name=baseUrl]')
        address.clear()
        address.send_keys(base)
        key = field('input[type=password]')
        assert not key.get_property('value')
        assert '127.0.0.1' in text_of(d, '.welcome-notice')
        before = len(mock_requests())
        key.send_keys('synthetic-welcome')
        assert len(mock_requests()) == before
        key.send_keys(Keys.RETURN)
        until(lambda: field('.welcome-suggestion').is_displayed(), 'the suggested model')
        assert [(r['method'], r['path']) for r in mock_requests()[before:]] == [('GET', '/team/v1/models')]
        # The only model is put forward with why, and the next step has the keyboard.
        assert 'It is the only model this server offers.' in text_of(d, '.welcome-suggestion')
        assert field('select[name=model]').get_property('value') == 'test-model'
        assert js("return document.activeElement.textContent.trim() === 'Save and continue'")
        d.switch_to.active_element.send_keys(Keys.RETURN)
        assert not next(p for p in invoke(d, 'chat_list_providers') if p['vendor'] == 'openai')['settings']['enabled']
        return 'one listing; not saved yet'

    @j.step('Replacing a saved address requires confirmation')
    def _():
        click_text(d, 'Save and continue', '.welcome')
        until(lambda: 'Use this server from now on' in text_of(d, '.welcome-status'), 'confirmation required')
        saved = next(p for p in invoke(d, 'chat_list_providers') if p['vendor'] == 'openai')['settings']
        assert saved['baseUrl'] != base and not saved['enabled'], saved
        field('input[type=checkbox]').send_keys(Keys.SPACE)
        click_text(d, 'Save and continue', '.welcome')
        until(lambda: text_of(d, '#welcome-title') == 'About you', 'profile')
        click_text(d, 'Continue', '.welcome')
        until(lambda: text_of(d, '#welcome-title') == 'Almost ready', 'ready')
        click_text(d, 'Start your first chat', '.welcome')
        until(lambda: not js("return !!document.querySelector('.welcome')"), 'wizard closed')


@j.step('Use the checked server and selected model for a real turn')
def _():
    settings = next(p for p in invoke(d, 'chat_list_providers') if p['vendor'] == 'openai')['settings']
    assert settings['baseUrl'] == base and settings['enabled'] and settings['hasKey']
    assert 'test-model' in settings['customModels']
    assert invoke(d, 'chat_list_models')['defaultModel'] == 'openai/test-model'
    assert not js("return !!document.querySelector('.welcome')")
    js("document.querySelector('.sidebar [data-nav=new]').click()")
    box = until(lambda: d.find_element(By.CSS_SELECTOR, 'textarea.composer-input'), 'composer')
    before = len(model_calls())
    prompt = 'Compatible service ' + visit
    box.send_keys(prompt, Keys.RETURN)
    reply(d, 'Hello from the test model')
    asked = [r for r in model_calls()[before:] if prompt in r['user']]
    assert asked and all(r['model'] == 'test-model' and r['path'].startswith('/team/v1/') for r in asked)
    return 'correct model and API prefix'


d.quit()
sys.exit(1 if j.failed() else 0)
