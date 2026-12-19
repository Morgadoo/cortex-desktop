/** Track the microphone's insertion independently of the user's moving selection. */
export function dictatedText(box: HTMLTextAreaElement) {
  let start = box.selectionStart;
  let end = start;
  let previous = box.value;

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

  function replace(words: string) {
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
  }
  return { edited, replace };
}
