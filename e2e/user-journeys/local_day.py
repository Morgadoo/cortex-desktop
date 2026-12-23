"""V1.4: a local-only scratch profile, with the test model standing in for llama.cpp."""
import os
import sys

from selenium.webdriver.common.by import By
from selenium.webdriver.common.keys import Keys

from common import Journey, click_text, connect, invoke, model_calls, reply, screenshot, text_of, until

d = connect()
j = Journey("local-day", sys.argv[1], d)
js = d.execute_script


@j.step("Private names the local model that answers")
def _():
    d.find_element(By.CSS_SELECTOR, ".composer .model-btn").click()
    until(lambda: d.find_element(By.CSS_SELECTOR, ".profile-private"), "Private link").click()
    switch = until(lambda: d.find_element(By.CSS_SELECTOR, ".privacy-private input"), "Private")
    js("arguments[0].click()", switch)
    until(lambda: invoke(d, "chat_model_profiles")["settings"]["private"], "Private on")
    d.find_element(By.TAG_NAME, "body").send_keys(Keys.ESCAPE)
    until(lambda: "Test Model" in text_of(d, ".composer .model-btn"), "the local model name")
    question = "What should I pack for Lisbon?"
    before = len(model_calls())
    d.find_element(By.CSS_SELECTOR, "textarea.composer-input").send_keys(question, Keys.RETURN)
    answer = reply(d, "Hello from the test model")
    assert any(question in r["user"] and r["model"] == "test-model" for r in model_calls()[before:])
    assert invoke(d, "chat_model_profiles")["settings"]["private"]
    return answer


@j.step("basic settings open without advanced options")
def _():
    js("document.querySelector('.sidebar [data-nav=settings]').click()")
    sections = until(lambda: js("return [...document.querySelectorAll('.settings-nav-list button')].map(b => b.innerText.trim())"), "settings")
    assert sections == ["Profile", "Chat", "Appearance", "Model", "Voice", "Privacy & permissions", "Updates"], sections
    for name in sections:
        click_text(d, name, ".settings-nav-list")
        until(lambda: text_of(d, ".settings-body .modal-head h2") == name and text_of(d, ".settings-content"), name, 10)
        if name == "Appearance":
            for theme in ("Dark", "Light"):
                until(lambda: theme in text_of(d, ".theme-options"), theme, 10)
                click_text(d, theme, ".theme-options")
                until(lambda: js("return document.documentElement.dataset.theme") == theme.lower(), theme, 10)
                click_text(d, "Model", ".settings-nav-list")
                until(lambda: js("return document.querySelectorAll('.settings-content .provider').length"), "providers", 10)
                assert js("return [...document.querySelectorAll('.settings-nav-list button')].every(b => b.offsetWidth === b.parentElement.clientWidth)")
                assert js("return !document.querySelector('.other-providers').open")
                until(lambda: js("return document.querySelector('.local-models details')"), "catalogue", 20)
                screenshot(d, j.out / f"settings-model-{theme.lower()}.png")
                click_text(d, "Appearance", ".settings-nav-list")
        if name == "Model":
            until(lambda: js("return document.querySelector('.model-choices')"), "compatible server")
            js("""const form = document.querySelector('.model-choices').closest('.provider');
                form.open = true;
                form.querySelector('[name=baseUrl]').value = arguments[0];
                form.querySelector('.model-choices').previousElementSibling.click()""", os.environ["CORTEX_MOCK_URL"] + "/v1")
            box = until(lambda: js("return document.querySelector('.model-choices input')"), "model from the test server", 10)
            js("arguments[0].click()", box)
            assert js("return document.querySelector('.provider-form details input').value") == "test-model"
            until(lambda: js("return document.querySelector('.local-models')"), "catalogue", 10)
            assert js("""const search = document.querySelector('.local-models input[type=search]');
                search.value = 'whisper'; search.dispatchEvent(new Event('input'));
                const rows = [...document.querySelectorAll('.local-models details[open] .local-model')];
                return rows.length && rows.every(row => row.dataset.model.includes('whisper'))""")
    return ", ".join(sections)


@j.step("Decider Flash asks before downloading and cancellation keeps the chat reader")
def _():
    click_text(d, "Model", ".settings-nav-list")
    until(lambda: js("return document.querySelector('.settings-more')"), "advanced model options", 20)
    # The line names what is behind it, and what only specialists choose is folded once more.
    assert "Show advanced options for this section" in text_of(d, ".settings-more-line")
    js("document.querySelector('.settings-more-line').click()")
    until(lambda: js("return document.querySelector('.settings-specialists > summary')"), "the group for specialists", 20)
    assert not js("return document.querySelector('.settings-specialists').open"), "it starts closed"
    js("document.querySelector('.settings-specialists > summary').click()")
    reader = until(lambda: js("return document.querySelector('select[aria-label=\"Model for quick decisions\"]')"), "Model for quick decisions", 20)
    assert reader.get_property("value") == "generative"
    js("arguments[0].value = 'flash'; arguments[0].dispatchEvent(new Event('change'))", reader)
    until(lambda: "Decider Flash" in text_of(d, ".dialog-small"), "download confirmation")
    click_text(d, "Cancel", ".dialog-small")
    until(lambda: reader.get_property("value") == "generative", "previous reader restored")
    assert invoke(d, "chat_this_computer")["decisor"] == "generative"
    return "No download confirmed"


d.quit()
sys.exit(1 if j.failed() else 0)
