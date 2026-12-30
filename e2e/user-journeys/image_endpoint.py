"""Synthetic custom chat endpoint, image setup, route failures, recovery and restart."""
import sys

from selenium.webdriver.common.by import By
from selenium.webdriver.common.keys import Keys

from common import Journey, click_text, connect, invoke, mock_requests, model_calls, reply, text_of, until

phase = sys.argv[2]
d = connect()
j = Journey("image-endpoint-" + phase, sys.argv[1], d)
prompt = "[mock:image] Draw a blue paper boat."


def new_chat():
    d.execute_script("document.querySelector('.sidebar [data-nav=new]').click()")
    # The chat just left has a message box too, until the page is drawn again.
    until(lambda: not d.execute_script("return !!document.querySelector('.turn-user')"), "an empty chat", 10)
    return until(lambda: d.find_element(By.CSS_SELECTOR, "textarea.composer-input"), "composer")


def image_calls():
    return [r["model"] for r in mock_requests() if r["path"].endswith("/images/generations")]


def choose(alias):
    media = invoke(d, "chat_set_media_models", {"changeImage": True, "imageModel": "openai/" + alias})
    assert media["savedImageModel"] == media["imageModel"] == "openai/" + alias


def request(alias, reword=False):
    before = len(image_calls())
    box = new_chat()
    box.send_keys(Keys.CONTROL, "a")
    text = prompt + " [mock:reword]" if reword else prompt
    box.send_keys(text)
    assert box.get_attribute("value") == text, f"{alias}: unexpected draft before Enter"
    box.send_keys(Keys.RETURN)
    reply(d, "Reworded image request finished." if reword else "Image request finished.")
    calls = image_calls()[before:]
    if alias == "boat":
        assert calls == [alias, alias], calls
        until(lambda: d.execute_script("return [...document.querySelectorAll('.generated-image')].filter(i => i.naturalWidth).length === 2"), "both previews")
    else:
        assert calls == [alias], calls
        assert "File Not Found" not in text_of(d, "body"), f"{alias}: provider text exposed"
        assert not d.find_elements(By.CSS_SELECTOR, "img.generated-image"), f"{alias}: unexpected preview"
        # WebKit's element.text can omit descendants. Read the rendered text in one
        # snapshot, like common.text_of, so a transcript redraw cannot mix two turns.
        cards = d.execute_script("return Array.from(document.querySelectorAll('.image-card'), card => card.innerText)")
        assert len(cards) == (2 if reword else 1), f"{alias}: unexpected card count {len(cards)}"
        assert "The image service or model is unavailable." in cards[0], f"{alias}: missing service explanation"
        assert "Image model" in cards[0], f"{alias}: missing settings link"
        if reword:
            assert "A folded blue boat on a lake" in cards[1], f"{alias}: missing reworded description"



try:
    if phase == "run":
        @j.step("Ordinary chat works without an image tool")
        def ordinary():
            assert invoke(d, "chat_media_models")["imageModel"] is None
            new_chat().send_keys(prompt, Keys.RETURN)
            reply(d, "No image tool offered.")

        @j.step("Image mode keeps the draft and opens the image setting without a request")
        def setup():
            box = new_chat()
            d.find_element(By.CSS_SELECTOR, '.bar-left button[title="Add"]').click()
            d.execute_script("document.querySelector('.plus-menu .more-entries')?.click()")
            click_text(d, "Create an image", ".plus-menu")
            before = len(model_calls()), len(image_calls())
            box.send_keys(prompt, Keys.RETURN, Keys.RETURN)
            until(lambda: d.find_element(By.CSS_SELECTOR, ".toast-action"), "setup link").click()
            # Read by the page itself: Settings may draw its cards again between a look and the next.
            value = lambda css: d.execute_script("return document.querySelector(arguments[0])?.value ?? null", css)
            until(lambda: value('[data-setting="images-and-voice"] input') is not None, "image field")
            assert value('[data-setting="images-and-voice"] input') == ""
            assert value("textarea.composer-input") == prompt
            assert before == (len(model_calls()), len(image_calls()))
            d.switch_to.active_element.send_keys(Keys.ESCAPE)
            until(lambda: value('[data-setting="images-and-voice"] input') is None, "Settings to close")

        @j.step("404 and 405 stop the batch and block a reworded call in the same turn")
        def unavailable():
            for alias in ("missing", "disabled"):
                choose(alias)
                request(alias)
                request(alias, reword=True)

        @j.step("An explicit compatible alias restores both previews")
        def corrected():
            choose("boat")
            request("boat")
    else:
        @j.step("The explicit alias survives restart")
        def restarted():
            assert invoke(d, "chat_media_models")["savedImageModel"] == "openai/boat"
            request("boat")
finally:
    d.quit()
sys.exit(int(j.failed()))
