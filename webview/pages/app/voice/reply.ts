/** One hands-free reply: keep incomplete Markdown out of speech and play sentences in order. */
import type { Playback } from './audio';
import type { ChatEvent } from '../core/api';

const abbreviation = /(?:^|\s)(?:sr|sra|srta|dr|dra|prof|profa|eng|ex|p|pág|art|av|etc|mr|mrs|ms|e\.g|i\.e)\.$/iu;
// Lists and quotes can nest in either order around a fenced block.
const prefix = /^\s*(?:>\s*|(?:[-*+]|\d+[.)])\s+)*(?:#{1,6}\s+)?/;
const codeFence = /^(?:`{3,}|~{3,})/;

/** A period needs lookahead: the next chunk may start with the rest of a decimal. */
export function speakable(emit: (sentence: string) => void) {
  let pending = '';
  let fence = '';
  let continued = false;
  const release = (raw: string) => {
    const text = raw
      .replace(/\[([^\]]*)\]\([^)]*\)/g, '$1')
      .replace(/[*_`]/g, '')
      .trim();
    if (text) emit(text);
  };
  return (chunk: string, final = false) => {
    pending += chunk;
    const lines = pending.split('\n');
    pending = final ? '' : lines.pop()!;
    for (const line of lines) {
      const body = line.replace(prefix, '');
      if (fence) {
        const closing = line.replace(/^\s*(?:>\s*)*/, '');
        if (closing.startsWith(fence) && /^(?:`+|~+)\s*$/.test(closing)) fence = '';
        continue;
      }
      if (!continued) fence = body.match(codeFence)?.[0] ?? '';
      if (!fence) prose(line, true);
      continued = false;
    }
    if (!fence) pending = prose(pending, false);
  };

  function prose(line: string, complete: boolean) {
    // A chunk after a released sentence is still on the same Markdown line.
    const lineTail = continued ? line : line.replace(prefix, '');
    const unquoted = line.replace(/^(?: {0,3}> ?)+/, '');
    if (!continued && (/^(?: {4}|\t)/.test(unquoted) || lineTail.startsWith('|') || codeFence.test(lineTail))) return complete ? '' : line;
    let start = 0;
    for (const match of lineTail.matchAll(/[.?!؟…]+[”"»')*]*(?=\s)/g)) {
      const end = match.index! + match[0].length;
      const part = lineTail.slice(start, end);
      if (abbreviation.test(part) || /(?:^|\s)[A-Z]\.$/.test(part)) continue;
      release(part);
      start = end;
    }
    if (!complete && !start) return line;
    continued = !complete;
    const tail = lineTail.slice(start);
    if (complete) release(tail);
    return complete ? '' : tail;
  }
}

export function playbackQueue(play: (text: string, signal: AbortSignal) => Promise<Playback>, current: (p: Playback | null) => void, fail: (error: unknown) => void) {
  const controller = new AbortController();
  const { signal } = controller;
  // Some browser voices never send an end event after speechSynthesis.cancel().
  const stopped = new Promise<void>((resolve) => signal.addEventListener('abort', () => resolve(), { once: true }));
  let active: Playback | null = null;
  let tail = Promise.resolve();
  return {
    add(text: string) {
      if (signal.aborted) return;
      tail = tail.then(async () => {
        if (signal.aborted) return;
        try {
          const item = await play(text, signal);
          if (signal.aborted) return item.stop();
          active = item;
          current(item);
          await item.done;
          active = null;
          if (!signal.aborted) current(null);
        } catch (e) {
          if (!signal.aborted) {
            controller.abort();
            current(null);
            fail(e);
          }
        }
      });
    },
    drain: () => Promise.race([tail, stopped]),
    get stopped() {
      return signal.aborted;
    },
    stop() {
      controller.abort();
      if (!active) return;
      active.stop();
      active = null;
      current(null);
    },
  };
}

export function voiceReply(id: string, enqueue: (text: string) => void, acknowledgement: string, acting: (busy: boolean) => void, ended: (ok: boolean, received: boolean) => void, firstText?: () => void) {
  const append = speakable(enqueue);
  const tools = new Set<string>();
  let announced = false;
  let received = false;
  return (event: ChatEvent) => {
    if (event.conversationId !== id) return;
    switch (event.type) {
      case 'text':
        if (!received && event.text.trim()) {
          received = true;
          firstText?.();
        }
        append(event.text);
        break;
      case 'toolStart':
        // The next model response starts a new text block, even without a newline.
        append('\n');
        tools.add(event.callId);
        acting(true);
        if (!announced) enqueue(acknowledgement);
        announced = true;
        break;
      case 'toolEnd':
        tools.delete(event.callId);
        acting(tools.size > 0);
        break;
      case 'done':
      case 'error': {
        const ok = event.type === 'done' && !event.cancelled;
        if (ok) append('', true);
        ended(ok, received);
      }
    }
  };
}
