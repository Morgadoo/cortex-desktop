/**
 * Voice conversation, as Open WebUI's call mode and Onyx's voice mode: talk hands-free.
 *
 * Listens until you pause, transcribes, sends, reads the answer as it arrives, and listens
 * again. Clicking the orb while it speaks interrupts it and listens; End closes the call. Uses
 * the speech-to-text and read-aloud engines chosen in Settings → Voice.
 */
import { speakText } from './audio';
import { voiceLatency } from './latency';
import { playbackQueue, speakable, voiceReply } from './reply';
import type { ChatEvent } from '../core/api';
import { translate } from '../core/i18n';
import { inputCheck } from './signal';
import { openMicrophone, type Microphone } from './dictation';
import { h } from '../ui/h';
import { icon } from '../ui/icons';
import { toast } from '../ui/overlay';
import { reported, reportError } from '../core/call';
import { state, subscribe } from '../core/state';
import { voiceOrb, type OrbPhase } from '../theme/orbgl';
import { speechStream } from './service';

export interface VoiceHooks {
  /** What was said, as text; null when it stays here unheard, which the hook has said. */
  hear(audio: Blob): Promise<string | null>;
  /** Sends what was said; false when it could not be sent. */
  send(text: string, bind: (id: string) => void): Promise<boolean>;
  /** The answer's text once the turn ends, or null when it failed or was stopped. */
  answer(id: string): Promise<string | null>;
}

type Phase = OrbPhase;

let receive: ((event: ChatEvent) => void) | null = null;

export function voiceEvent(event: ChatEvent) {
  receive?.(event);
}

let active = false;

/** Whether a voice conversation is on; it reads answers itself, so auto-play stays quiet. */
export function voiceActive(): boolean {
  return active;
}

export function startVoiceConversation(hooks: VoiceHooks) {
  if (active) return;
  active = true;
  let phase: Phase = 'listening';
  let mic: Microphone | null = null;
  let takeOpen = false;
  let queue: ReturnType<typeof playbackQueue> | null = null;
  let check: ReturnType<typeof inputCheck> | null = null;
  let verified = false;
  let opening = false;
  let speech: ReturnType<typeof speechStream> = null;
  let ended = false;

  const orb = h('button', { class: 'voice-orb', title: 'Tap to interrupt or pause' });
  const visual = voiceOrb(orb);
  const { setLevel } = visual;
  const unsubscribe = subscribe(() => {
    if (phase !== 'thinking' || state.view.kind !== 'chat') return;
    const live = state.live.get(state.view.id);
    visual.setPhase(live?.parts.some((part) => part.kind === 'tool' && part.output === null) ? 'acting' : 'thinking');
  });
  let speakingLoop = 0;
  const status = h('div', { class: 'voice-status', role: 'status' });
  const heard = h('div', { class: 'voice-heard' });
  const end = h('button', { class: 'btn btn-secondary voice-end' }, icon('close', 15), 'End');
  const overlay = h('div', { class: 'voice-overlay', role: 'dialog', 'aria-label': 'Voice chat' }, h('div', { class: 'voice-card' }, orb, status, heard, end));
  document.body.append(overlay);

  const show = (next: Phase, line?: string) => {
    phase = next;
    overlay.dataset.phase = next;
    visual.setPhase(next);
    status.textContent = {
      listening: 'Listening… pause when you are done',
      transcribing: 'Got it…',
      thinking: 'Thinking…',
      acting: 'Acting…',
      speaking: 'Speaking. Tap to interrupt',
      paused: 'Paused. Tap to talk',
    }[next];
    if (line !== undefined) heard.textContent = line;
  };

  const close = () => {
    ended = true;
    active = false;
    speech?.cancel();
    mic?.close();
    check?.stop();
    queue?.stop();
    queue = null;
    receive = null;
    cancelAnimationFrame(speakingLoop);
    unsubscribe();
    visual.destroy();
    overlay.remove();
    document.removeEventListener('keydown', onKey, true);
  };
  const onKey = (e: KeyboardEvent) => {
    if (e.key === 'Escape') {
      e.preventDefault();
      close();
    }
  };
  document.addEventListener('keydown', onKey, true);
  end.addEventListener('click', close);

  const silent = () => {
    showInputs(heard, mic?.label || 'Default', (device) => {
      speech?.cancel();
      mic?.close();
      mic = null;
      takeOpen = false;
      heard.replaceChildren();
      void listen(device);
    });
  };

  const listen = async (device?: string) => {
    if (ended || opening) return;
    opening = true;
    show('listening');
    try {
      mic ??= await openMicrophone(device);
    } catch (e) {
      if (ended) return;
      toast(`The microphone is not available: ${String(e)}`, 'error');
      return close();
    } finally {
      opening = false;
    }
    if (ended) return mic.close();
    if (phase !== 'listening') return;
    if (!verified) check = inputCheck(silent);
    takeOpen = true;
    speech = speechStream((text) => show('listening', text));
    mic.listen({
      onLevel: (level) => {
        setLevel(level);
        if (!verified && check?.signal(level)) {
          verified = true;
          heard.replaceChildren();
        }
      },
      onPcm: speech?.onPcm,
      onPause: (silenceMs) => void finishListening(silenceMs),
    });
  };

  const finishListening = async (silenceMs: number) => {
    if (!mic || !takeOpen || ended) return;
    const since = performance.now();
    const timing = voiceLatency.begin(silenceMs);
    check?.stop();
    takeOpen = false;
    const audio = mic.take();
    setLevel(0);
    show('transcribing');
    let text = '';
    try {
      const final = await speech?.finish();
      if (ended) return;
      const said = audio.size < 1000 ? '' : (final ?? (await reported(hooks.hear(audio))));
      if (said === null) return void (ended || close()); // Each phrase would end the same way.
      text = said.trim();
    } catch {
      // Already shown.
    }
    if (ended) return;
    if (!text) return void listen();
    timing.mark('final');
    show('thinking', `“${text}”`);
    let first = true;
    let chat: string | null = null;
    let acting = false;
    let speaking = false;
    const update = () => show(acting ? 'acting' : speaking ? 'speaking' : 'thinking');
    const startedAudio = () => {
      if (!first || queue !== reply) return;
      first = false;
      timing.mark('playing');
      console.info('voice.first_audio_ms', Math.round(performance.now() - since));
    };
    const reply = playbackQueue(
      (line, signal) => {
        timing.mark('speak');
        return speakText(line, chat, signal, () => !signal.aborted && startedAudio());
      },
      (playback) => {
        cancelAnimationFrame(speakingLoop);
        speaking = !!playback;
        update();
        if (!playback) return setLevel(0);
        const started = performance.now();
        const follow = () => {
          const t = (performance.now() - started) / 1000;
          setLevel(playback.level ? playback.level() : 0.25 + 0.2 * Math.abs(Math.sin(t * 7.3) * Math.sin(t * 2.1)));
          speakingLoop = requestAnimationFrame(follow);
        };
        follow();
      },
      reportError
    );
    queue = reply;
    const finish = async (id: string, ok: boolean, received: boolean) => {
      if (queue !== reply) return;
      receive = null;
      acting = false;
      update();
      if (ok && !received) {
        const saved = await hooks.answer(id);
        if (queue !== reply) return;
        if (saved) speakable(reply.add)(saved, true);
      }
      if (ok) await reply.drain();
      else reply.stop();
      if (queue !== reply) return;
      timing.finish(ok && !reply.stopped);
      queue = null;
      cancelAnimationFrame(speakingLoop);
      setLevel(0);
      void listen();
    };
    const line = 'One moment, I’m checking.';
    const sent = await hooks.send(text, (id) => {
      chat = id;
      if (queue !== reply) return;
      receive = voiceReply(
        id,
        reply.add,
        translate(line) ?? line,
        (busy) => {
          if (busy !== acting) timing.mark(busy ? 'busy' : 'idle');
          acting = busy;
          update();
        },
        (ok, received) => void finish(id, ok, received),
        () => timing.mark('text')
      );
    });
    if (!sent) void finish('', false, false);
  };

  orb.addEventListener('click', () => {
    if (phase === 'speaking') {
      // Silence the rest of the reply. A running turn must finish before another send.
      queue?.stop();
      cancelAnimationFrame(speakingLoop);
      setLevel(0);
      if (receive) show('thinking');
      else {
        queue = null;
        void listen();
      }
    } else if (phase === 'listening') {
      takeOpen = false;
      check?.stop();
      if (!verified) heard.replaceChildren();
      mic?.idle();
      speech?.cancel();
      setLevel(0);
      show('paused');
    } else if (phase === 'paused') {
      void listen();
    }
  });

  void listen();
}

function showInputs(container: HTMLElement, label: string, select: (id: string) => void) {
  const choose = h('button', { class: 'btn btn-secondary' }, 'Choose another microphone');
  container.replaceChildren(h('p', { role: 'alert' }, 'No signal from this microphone:', ' ', label), choose);
  choose.onclick = async () => {
    try {
      const devices = await navigator.mediaDevices.enumerateDevices();
      // A late signal, pause or close may already have dismissed this warning.
      if (!choose.isConnected) return;
      const inputs = devices.filter((d) => d.kind === 'audioinput');
      if (!inputs.length) return;
      choose.replaceWith(...inputs.map((device, index) => h('button', { class: 'btn btn-secondary', on: { click: () => select(device.deviceId) } }, device.label || `${index + 1}`)));
    } catch (e) {
      reportError(e);
    }
  };
}
