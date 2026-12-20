/** Track the microphone's insertion independently of the user's moving selection. */
export function dictatedText(box: HTMLTextAreaElement) {
  let start = box.selectionStart;
  let end = start;
  let previous = box.value;
  let stable = 0;
  let mirror: HTMLDivElement | undefined;
  function draw() {
    if (!box.parentElement || end <= start + stable) {
      mirror?.remove();
      mirror = undefined;
      box.classList?.remove('speech-overlay');
      return;
    }
    if (!mirror) {
      mirror = document.createElement('div');
      mirror.className = 'composer-input speech-mirror no-translate';
      mirror.setAttribute('aria-hidden', 'true');
      box.before(mirror);
      box.classList.add('speech-overlay');
    }
    const tail = document.createElement('span');
    tail.textContent = box.value.slice(start + stable, end);
    mirror.replaceChildren(box.value.slice(0, start + stable), tail, box.value.slice(end), '\u200b');
    mirror.style.top = `${box.offsetTop}px`;
    mirror.style.left = `${box.offsetLeft}px`;
    mirror.style.width = `${box.clientWidth}px`;
    mirror.style.height = `${box.clientHeight}px`;
    mirror.scrollTop = box.scrollTop;
  }

  // Reconcile each native input before another keystroke or recognition pass.
  // Limit the common prefix to the caret: adjacent words can be identical.
  function edited() {
    const value = box.value;
    if (previous === value) return;
    const delta = value.length - previous.length;
    let left = 0;
    while (left < box.selectionStart && left < previous.length && previous[left] === value[left]) left++;
    let right = previous.length;
    while (right > left && right + delta > box.selectionStart && previous[right - 1] === value[right + delta - 1]) right--;
    if (right <= start && (left < start || end > start)) {
      start += delta;
      end += delta;
    } else if (left < end && right >= start) {
      // An edit through the guess belongs to the user. Remove only the surviving
      // fragments of the old guess; keep the inserted text beside the next pass.
      if (right < end) box.setRangeText('', right + delta, end + delta, 'preserve');
      if (left > start) box.setRangeText('', start, left, 'preserve');
      end = start = Math.min(start, left);
    }
    previous = box.value;
  }

  function replace(words: string, agreed = 0) {
    edited();
    const before = box.value.slice(0, start);
    const after = box.value.slice(end);
    const text = words.trim().replace(/\r\n?/g, '\n');
    const leading = text && /\S$/.test(before) && !/^[,.;:!?]/.test(text) ? ' ' : '';
    const trailing = text && /^[^\s,.;:!?]/.test(after) ? ' ' : '';
    const insertion = leading + text + trailing;
    const follow = box.selectionStart === end && box.selectionEnd === end;
    box.setRangeText(insertion, start, end, follow ? 'end' : 'preserve');
    end = start + insertion.length;
    previous = box.value;
    stable = leading.length + agreed;
    draw();
  }
  function commit(text: string) {
    replace(text);
    start = end;
    stable = 0;
    draw();
  }
  return { edited, replace, commit, draw };
}
