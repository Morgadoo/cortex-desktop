"""V1.4: a local-only scratch profile, with the test model standing in for llama.cpp."""
import sys

from selenium.webdriver.common.by import By
from selenium.webdriver.common.keys import Keys

from common import Journey, click_text, connect, invoke, model_calls, reply, text_of, until

d = connect()
j = Journey("local-day", sys.argv[1], d)
js = d.execute_script


@j.step("Private names the local model that answers")
def _():
    d.find_element(By.CSS_SELECTOR, ".composer .model-btn").click()
    switch = until(lambda: d.find_element(By.CSS_SELECTOR, ".profile-private input"), "Private")
    js("arguments[0].click()", switch)
    until(lambda: invoke(d, "chat_model_profiles")["settings"]["private"], "Private on")
    d.find_element(By.TAG_NAME, "body").send_keys(Keys.ESCAPE)
    until(lambda: "test-model" in text_of(d, ".composer .model-btn"), "the local model name")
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
    assert sections == ["Profile", "Appearance", "Model", "Privacy & permissions"], sections
    for name in sections:
        click_text(d, name, ".settings-nav-list")
        until(lambda: text_of(d, ".settings-body .modal-head h2") == name and text_of(d, ".settings-content"), name, 10)
        if name == "Appearance":
            for theme in ("Dark", "Light"):
                until(lambda: theme in text_of(d, ".theme-options"), theme, 10)
                click_text(d, theme, ".theme-options")
                until(lambda: js("return document.documentElement.dataset.theme") == theme.lower(), theme, 10)
    return ", ".join(sections)


d.quit()
sys.exit(1 if j.failed() else 0)
