"""Recover a mixed attachment draft after a real IPC rejection in Linux WebKit."""
import hashlib
import sys

from selenium.webdriver.common.by import By
from selenium.webdriver.common.keys import Keys

from common import Journey, connect, model_calls, reply, until

DRAFT = "Keep this draft"
EDIT = "Later edit"
NOTE = "synthetic receipt check"


def attach_files(driver):
    dropped = driver.execute_async_script("""
        const [note, done] = arguments;
        const canvas = document.createElement('canvas');
        canvas.width = 3000;
        canvas.height = 1200;
        const ctx = canvas.getContext('2d');
        ctx.fillStyle = '#1f6377';
        ctx.fillRect(0, 0, canvas.width, canvas.height);
        ctx.fillStyle = '#b8f1de';
        ctx.fillRect(400, 200, 2200, 800);
        canvas.toBlob(blob => {
            if (!blob) return done(false);
            const files = new DataTransfer();
            files.items.add(new File([blob], 'sample.png', {type: 'image/png'}));
            files.items.add(new File([note], 'note.txt', {type: 'text/plain'}));
            const drop = new Event('drop', {bubbles: true, cancelable: true});
            Object.defineProperty(drop, 'dataTransfer', {value: files});
            document.querySelector('.composer').dispatchEvent(drop);
            done(true);
        }, 'image/png');
    """, NOTE)
    assert dropped, "WebKit could not encode the fixture PNG"


def reject_send(driver, box):
    # Rust rejects a 65-character conversation ID before reserving a turn.
    # Type after the synchronous composer clear, while IPC is still pending.
    try:
        driver.execute_script("""
            const edit = arguments[0];
            const original = Object.getOwnPropertyDescriptor(crypto, 'randomUUID');
            const state = window.draftRecovery = {
                attempts: 0,
                restore() {
                    if (original) Object.defineProperty(crypto, 'randomUUID', original);
                    else delete crypto.randomUUID;
                }
            };
            Object.defineProperty(crypto, 'randomUUID', {
                configurable: true,
                value() {
                    state.restore();
                    state.attempts++;
                    queueMicrotask(() => {
                        const input = document.querySelector('textarea.composer-input');
                        state.wasEmpty = input.value === '';
                        input.value = edit;
                        input.dispatchEvent(new Event('input', {bubbles: true}));
                    });
                    return 'x'.repeat(65);
                }
            });
        """, EDIT)
        box.send_keys(Keys.RETURN)
        until(lambda: driver.execute_script(
            'return document.body.innerText.includes("invalid conversation id")'
        ), "Rust conversation ID rejection", 8)
        assert driver.execute_script("return window.draftRecovery.attempts === 1")
        assert driver.execute_script("return window.draftRecovery.wasEmpty"), "composer never cleared"
    finally:
        driver.execute_script("window.draftRecovery?.restore(); delete window.draftRecovery;")


def run(driver, out):
    journey = Journey("draft-recovery", out, driver)
    js = driver.execute_script

    def box():
        return driver.find_element(By.CSS_SELECTOR, "textarea.composer-input")

    def ready():
        return js("""
            return document.querySelectorAll('.composer .attachment-details').length === 2
                && !!document.querySelector('.composer .chip-thumb')?.naturalWidth;
        """)

    def check_attachments():
        recipients = js("""
            return [...document.querySelectorAll('.composer .attachment-recipient')]
                .map(node => node.textContent);
        """)
        assert recipients == ["llamacpp/test-model"] * 2, recipients
        width, source = js("""
            const image = document.querySelector('.composer .chip-thumb');
            return [image.naturalWidth, image.src];
        """)
        assert width == 2560, width
        return hashlib.sha256(source.encode()).hexdigest()

    js("document.querySelector('.sidebar [data-nav=new]').click()")
    until(box, "composer")
    before = len(model_calls())
    digest = None

    @journey.step("Optimized PNG and text show the same recipient before sending")
    def stage():
        nonlocal digest
        box().send_keys(DRAFT)
        attach_files(driver)
        until(ready, "mixed file chips", 15)
        digest = check_attachments()
        assert len(model_calls()) == before, "preparing attachments called the model"

    if journey.failed():
        return 1

    @journey.step("IPC rejection restores both attachments and preserves later typing")
    def rollback():
        reject_send(driver, box())
        until(ready, "restored chips", 10)
        value = box().get_property("value")
        assert value == DRAFT + "\n" + EDIT, repr(value)
        assert check_attachments() == digest, "restored image changed"
        assert not driver.find_elements(By.CSS_SELECTOR, ".turn-user"), "rejected prompt shown as saved"
        assert len(model_calls()) == before, "rejected send called the model"

    if journey.failed():
        return 1

    @journey.step("Retry delivers the exact image, note and both edits once")
    def retry():
        assert ready() and check_attachments() == digest
        assert len(model_calls()) == before, "model called before retry"
        box().send_keys(Keys.RETURN)
        reply(driver, "Hello from the test model")
        # Exclude background title generation, but catch even a duplicate chat missing its image.
        calls = [call for call in model_calls()[before:] if call["stream"] or call["images"]]
        assert len(calls) == 1, f"expected one submission, got {len(calls)}"
        assert calls[0]["images"] == [digest], calls[0]["images"]
        for text in (DRAFT, EDIT, NOTE):
            assert text in calls[0]["user"], f"retry missing {text!r}"

    return int(journey.failed())


if __name__ == "__main__":
    driver = connect()
    try:
        sys.exit(run(driver, sys.argv[1]))
    finally:
        driver.quit()
