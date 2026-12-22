"""R2.24a: use real WebKit codecs and compare the preview with the loopback request."""
import base64
import hashlib
import sys

from selenium.webdriver.common.by import By
from selenium.webdriver.common.keys import Keys

from common import Journey, connect, model_calls, reply, until

d = connect()
j = Journey('chat-images', sys.argv[1], d)
js = d.execute_script
js("document.querySelector('.sidebar [data-nav=new]').click()")
box = until(lambda: d.find_element(By.CSS_SELECTOR, 'textarea.composer-input'), 'composer')
question = 'O que mostra esta imagem?'
box.send_keys(question)
before = len(model_calls())
size = d.execute_async_script('''
    const done = arguments[0], c = document.createElement('canvas');
    c.width = 3840; c.height = 2160;
    const g = c.getContext('2d'), pixels = g.createImageData(c.width, c.height);
    let seed = 123;
    for (let i = 0; i < pixels.data.length; i += 4) {
        seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
        pixels.data[i] = seed >>> 24;
        pixels.data[i+1] = (seed >>> 16) & 255;
        pixels.data[i+2] = (seed >>> 8) & 255;
        pixels.data[i+3] = 255;
    }
    g.putImageData(pixels, 0, 0);
    g.fillStyle = 'white'; g.fillRect(400, 480, 3040, 1200);
    g.fillStyle = 'navy'; g.font = 'bold 470px sans-serif'; g.textAlign = 'center';
    g.fillText('Cortex', 1920, 1240);
    g.clearRect(0, 0, 90, 90); g.fillStyle = 'red'; g.fillRect(3750, 2070, 90, 90);
    c.toBlob(blob => {
        window.fixture = new DataTransfer();
        fixture.items.add(new File([blob], 'exemplo.png', {type: 'image/png'}));
        done(blob.size);
    });
''')
assert size > 8 * 1024**2, size


def attach(method, immediate=False):
    js('''
        const [method, immediate] = arguments, input = document.querySelector('.composer-input');
        if (method === 'picker') {
            // Exercise the real picker callback without opening a native file dialog in CI.
            const choose = HTMLInputElement.prototype.click;
            try {
                HTMLInputElement.prototype.click = function() {
                    this.files = fixture.files;
                    this.dispatchEvent(new Event('change'));
                };
                document.querySelector('.composer .bar-left button').click();
                document.querySelector('.plus-menu .menu-item').click();
            } finally { HTMLInputElement.prototype.click = choose; }
        } else {
            const event = new Event(method, {bubbles:true, cancelable:true});
            Object.defineProperty(event, method === 'paste' ? 'clipboardData' : 'dataTransfer', {value:fixture});
            input.dispatchEvent(event);
        }
        if (immediate) input.dispatchEvent(new KeyboardEvent('keydown', {key:'Enter', bubbles:true, cancelable:true}));
    ''', method, immediate)


def preview():
    until(lambda: js('return document.querySelector(".composer .chip-thumb")?.naturalWidth'), 'preview', 20)
    assert js('''
        const img = document.querySelector('.composer .chip-thumb'), c = document.createElement('canvas');
        c.width = 160; c.height = 90;
        const g = c.getContext('2d'); g.drawImage(img, 0, 0, 160, 90);
        return img.naturalWidth <= 2560 && Math.abs(img.naturalWidth * 9 - img.naturalHeight * 16) < 16
          && g.getImageData(1,1,1,1).data[3] === 0 && g.getImageData(158,88,1,1).data[0] === 255
          && fixture.files[0].size === arguments[0];
    ''', size)
    src = js('return document.querySelector(".composer .chip-thumb").src')
    assert src.startswith('data:image/png;base64,')
    length = len(base64.b64decode(src.split(',')[1], validate=True))
    assert 0 < length <= 8 * 1024**2 and len(model_calls()) == before
    assert box.get_property('value') == question
    return hashlib.sha256(src.encode()).hexdigest(), length


@j.step('An invalid image blocks Send; removing a pending image cancels its preview')
def _():
    js('''
        window.original = fixture;
        window.fixture = new DataTransfer();
        fixture.items.add(new File(['broken'], 'invalid.png', {type:'image/png'}));
    ''')
    attach('paste')
    until(lambda: js('return !!document.querySelector(".composer .chip-x")'), 'removable invalid attachment')
    box.send_keys(Keys.RETURN)
    assert box.get_property('value') == question and len(model_calls()) == before
    js('''
        document.querySelector('.composer .chip-x').click();
        window.fixture = original;
        const event = new Event('paste', {bubbles:true, cancelable:true});
        Object.defineProperty(event, 'clipboardData', {value:fixture});
        document.querySelector('.composer-input').dispatchEvent(event);
        document.querySelector('.composer .chip-x').click();
    ''')
    return 'draft retained, no request'


@j.step('A JPEG with EXIF orientation 6 stays upright after resizing')
def _():
    d.execute_async_script('''
        const done = arguments[0], c = document.createElement('canvas');
        c.width = 3200; c.height = 1600;
        const g = c.getContext('2d');
        g.fillStyle = 'red'; g.fillRect(0,0,1600,1600);
        g.fillStyle = 'blue'; g.fillRect(1600,0,1600,1600);
        c.toBlob(blob => {
            const exif = new Uint8Array([255,225,0,34,69,120,105,102,0,0,77,77,0,42,0,0,0,8,
                0,1,1,18,0,3,0,0,0,1,0,6,0,0,0,0,0,0]);
            window.fixture = new DataTransfer();
            fixture.items.add(new File([blob.slice(0,2), exif, blob.slice(2)], 'portrait.jpg', {type:'image/jpeg'}));
            done(true);
        }, 'image/jpeg', 0.98);
    ''')
    attach('drop')
    until(lambda: js('return document.querySelector(".composer .chip-thumb")?.naturalWidth'), 'portrait', 10)
    assert js('''
        const img = document.querySelector('.composer .chip-thumb'), c = document.createElement('canvas');
        const g = c.getContext('2d'); g.drawImage(img, 0, 0, 40, 80);
        return document.querySelectorAll('.composer .chip-thumb').length === 1
          && img.naturalWidth === 1280 && img.naturalHeight === 2560
          && g.getImageData(20,10,1,1).data[0] > 240 && g.getImageData(20,70,1,1).data[2] > 240;
    ''')
    js("document.querySelector('.composer .chip-x').click(); window.fixture = original")
    return '1280 × 2560; red above blue'


@j.step('Drop, remove, select and paste with immediate Enter keep the draft')
def _():
    global digest
    for method in ('drop', 'picker', 'paste'):
        attach(method, immediate=True)
        result, length = preview()
        assert js("return document.querySelectorAll('.composer .chip-thumb').length") == 1
        if method == 'drop':
            digest = result
        assert result == digest, method
        if method != 'paste':
            js("document.querySelector('.composer .chip-x').click()")
    return f'{size} → {length} bytes; full frame, transparent corner, no request'


@j.step('Send delivers exactly the preview and question')
def _():
    box.send_keys(Keys.RETURN)
    reply(d, 'Hello from the test model')
    assert any(question in call['user'] and call['images'] == [digest] for call in model_calls()[before:])
    return 'matching PNG data URL digest'


d.quit()
sys.exit(1 if j.failed() else 0)
