"""The first run, as a new person meets it (versão pessoal 1, outcomes 2 and 3): the welcome
opens by itself, speaks without jargon and chooses nothing for them; "On this computer" and "A
service on the internet" each say where the words go; connecting a service checks the key with
it; the profile and the last step lead to the first chat, which is sent and answered.

    python3 first_run.py OUT

The service is the test model (mock_model.py), reached as OpenAI: run.sh points the profile's
OpenAI address at it, without enabling it, so the welcome shows as on a new computer. Each step
prints `pass` or `FAIL`, with a screenshot after it in OUT."""
import sys

from selenium.webdriver.common.by import By
from selenium.webdriver.common.keys import Keys

from common import Journey, click_text, connect, mock_requests, model_calls, reply, text_of, until

# Words a person who is not technical should not meet before they ask for more. "API key" is the
# one exception, and only once they chose a service that needs one.
JARGON = ["api", "llm", "token", "endpoint", "provider", "inference", "gguf", "quantiz", "parameters", "embedding", "mcp", "base url", "localhost"]
NAME = "Ana"
FIRST_MESSAGE = "Hello! What can you help me with?"

j = Journey("first-run", sys.argv[1])
d = connect(skip=False)
j.d = d
js = d.execute_script


def welcome_text():
    return text_of(d, ".welcome").lower()


def jargon_in(text):
    words = text.replace("\u2019", "'")
    return [w for w in JARGON if f" {w}" in f" {words}"]


def heading():
    return text_of(d, ".welcome h1")


@j.step("the welcome opens by itself, in plain words")
def _():
    until(lambda: js("return !!document.querySelector('.welcome h1')"), "the welcome", 30)
    assert heading() == "Welcome to Cortex", heading()
    found = jargon_in(welcome_text())
    assert not found, f"jargon on the first step: {found}"
    assert not js("return !!document.querySelector('.welcome input:checked')"), "a place was chosen for the person"
    d.find_element(By.CSS_SELECTOR, ".welcome input[value=personal]").click()
    click_text(d, "Continue", ".welcome")
    until(lambda: heading() == "Choose where the assistant runs", "the service step")
    return "step 1 of 4: no jargon, nothing chosen"


@j.step("where the assistant runs: nothing chosen, each choice says where the words go")
def _():
    until(lambda: js("return document.querySelectorAll('.welcome input[name=welcome-where]').length") == 2, "the two choices")
    assert not js("return !!document.querySelector('.welcome input[name=welcome-where]:checked')"), "a place to run was chosen for the person"
    found = jargon_in(welcome_text())
    assert not found, f"jargon before a choice: {found}"
    d.find_element(By.CSS_SELECTOR, ".welcome input[value=local]").click()
    local = until(lambda: text_of(d, ".welcome-panel"), "the local panel")
    assert "never leaves" in local, local
    until(lambda: "Settings → Model." in text_of(d, ".welcome-panel"), "the actual settings section for local services")
    until(lambda: "See all" in text_of(d, ".welcome-panel"), "the recommended downloads")
    picks = js("return document.querySelectorAll('.welcome-panel .local-model').length")
    assert picks <= 3, f"too many recommendations: {picks}"
    search = d.find_element(By.CSS_SELECTOR, ".welcome-panel input[type=search]")
    assert not search.is_displayed(), "search belongs to the full catalogue"
    if not picks:
        assert "No chat recommendation" in text_of(d, ".welcome-panel")
    click_text(d, "See all", ".welcome-panel")
    until(lambda: js("return document.querySelectorAll('.welcome-panel .local-model').length") > picks, "the full catalogue")
    assert search.is_displayed(), "the full catalogue needs search"
    assert js("return document.querySelectorAll('.welcome-panel details[open] .local-model').length") == picks, "the recommendations should stay visible"
    d.find_element(By.CSS_SELECTOR, ".welcome input[value=cloud]").click()
    until(lambda: js("return !!document.querySelector('.welcome-panel select')"), "the service list")
    notice = text_of(d, ".welcome-notice")
    assert "sent to the service you choose" in notice, notice
    return "local: never leaves; cloud: " + notice


@j.step("connecting a service checks the key with it before saving")
def _():
    # The test model stands in for OpenAI; picking it names it in the notice.
    js("const s = document.querySelector('.welcome-panel select'); s.value = 'openai'; s.dispatchEvent(new Event('change'));")
    until(lambda: "OpenAI" in text_of(d, ".welcome-notice"), "the notice naming the service")
    checks_before = len([r for r in mock_requests() if r["path"].endswith("/models")])
    key = d.find_element(By.CSS_SELECTOR, ".welcome-panel input[type=password]")
    key.send_keys("sk-test-model")
    click_text(d, "Check and continue", ".welcome")
    until(lambda: heading() == "About you", "the profile step, once the key was accepted", 30)
    checks = len([r for r in mock_requests() if r["path"].endswith("/models")])
    assert checks > checks_before, "the key was not checked with the service"
    return f"the key was checked ({checks - checks_before} request) and saved"


@j.step("the profile and the last step lead to the first chat")
def _():
    name = d.find_element(By.CSS_SELECTOR, ".welcome-fields input")
    name.send_keys(NAME)
    click_text(d, "Continue", ".welcome")
    until(lambda: heading() == "Almost ready", "the last step")
    switches = js("return [...document.querySelectorAll('.welcome input[type=checkbox]')].map((s) => s.checked)")
    assert switches and not any(switches), f"a switch starts on: {switches}"
    click_text(d, "Start your first chat", ".welcome")
    until(lambda: not js("return !!document.querySelector('.welcome')"), "the welcome to close")
    until(lambda: js("return !!document.querySelector('textarea.composer-input')"), "the message box")
    return "updates and Code off unless chosen"


@j.step("the first chat is sent and answered")
def _():
    before = len(model_calls())
    box = d.find_element(By.CSS_SELECTOR, "textarea.composer-input")
    box.click()
    box.send_keys(FIRST_MESSAGE)
    box.send_keys(Keys.RETURN)
    answer = reply(d, "Hello from the test model")
    asked = [r["user"] for r in model_calls()[before:]]
    assert any(FIRST_MESSAGE in u for u in asked), f"the model was not asked: {asked}"
    assert FIRST_MESSAGE in text_of(d, ".turn-user"), "the message is not shown"
    return answer.strip()[:80]


d.quit()
sys.exit(1 if j.failed() else 0)
