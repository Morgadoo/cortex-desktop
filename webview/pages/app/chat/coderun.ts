/** A code run in the conversation: the program, what it printed, and the charts it saved. */
import type { Part } from '../core/api';
import { parseRunReport as parse, wasStopped } from './run-report';
import { runOutput, runRow, runStatus } from './run-output';
import { showAdvanced } from '../core/prefs';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { modal, toast } from '../ui/overlay';
import { fileSize } from '../core/format';
import { button, iconButton } from '../ui/ui';
import { call, invoke, shown } from '../core/call';
import { blockedSentence } from '../core/privado';
import { openArtifact } from '../canvas/artifact-panel';
import { plural } from '../core/plural';
import { state } from '../core/state';
import { awaitsApproval, wantsLabel } from './tool-labels';
import { imageFailureNotice, imageResult } from './image-request';
import { openSettings } from '../settings/index';
import { activity } from '../ui/activity';
import { formatNumber } from '../core/locale';

/** An image being made, by how many were asked for. */
const CREATING = { one: 'Creating an image…', other: 'Creating {0} images…' };

const LANGUAGE_NAMES: Record<string, string> = { python: 'Python', javascript: 'JavaScript', bash: 'Bash' };
const IMAGE = /\.(png|jpe?g|gif|webp|svg)$/i;

/** Where the chat loads a file from a conversation's workspace. */
export function workspaceUrl(conversationId: string, name: string): string {
  const windows = navigator.userAgent.includes('Windows');
  const path = name.split('/').map(encodeURIComponent).join('/');
  return `${windows ? 'http://cortexapp.localhost' : 'cortexapp://localhost'}/sandbox/${conversationId}/${path}?t=${Date.now()}`;
}

/** An image the model generated, saved in the conversation's workspace. */
export function renderImage(part: Extract<Part, { kind: 'tool' }>, live: boolean, conversationId: string): HTMLElement {
  const prompt = typeof part.arguments.prompt === 'string' ? part.arguments.prompt : '';
  const running = live && part.output === null;
  const { files, artifacts, problem } = imageResult(part.output, part.isError);
  const count = typeof part.arguments.count === 'number' ? part.arguments.count : 1;
  let body: HTMLElement;
  if (running) {
    body = h('div', { class: 'image-wait' }, activity('tool'), plural(count, CREATING));
  } else if (files.length) {
    const imgs = files.map((file, i) => {
      const url = workspaceUrl(conversationId, file);
      const img = h('img', { class: 'generated-image', src: url, alt: prompt, title: 'Open larger' });
      const larger = () => void modal((close) => h('div', { class: 'image-modal', on: { click: close } }, h('img', { src: url, alt: prompt })), true);
      img.addEventListener('click', () => {
        const id = artifacts[i];
        if (!id) return larger();
        void openArtifact(id).then((opened) => opened || larger());
      });
      return img;
    });
    body = imgs.length === 1 ? imgs[0]! : h('div', { class: `image-grid n${Math.min(imgs.length, 4)}` }, imgs);
  } else {
    body = h('div');
  }
  if (!running && problem) {
    body = h(
      'div',
      {},
      body,
      imageFailureNotice(problem, () => void openSettings('model', 'images-and-voice'))
    );
  }
  const copy = iconButton({ icon: 'copy', title: 'Copy description', size: 'sm' });
  copy.addEventListener('click', () => {
    void navigator.clipboard.writeText(prompt);
    toast('Description copied.');
  });
  return h(
    'div',
    { class: 'canvas-step' },
    h('div', { class: 'canvas-label' }, running ? plural(count, CREATING) : !files.length ? 'Could not create the image' : plural(Math.max(1, files.length), { one: 'Created an image', other: 'Created {0} images' })),
    h('div', { class: 'image-card' }, body, h('div', { class: 'image-caption' }, h('span', { class: 'muted' }, prompt), copy))
  );
}

/**
 * A video from the workspace in a player. The Linux media player streams only http(s) and blob
 * addresses, so the clip is fetched and played from a blob.
 */
export function workspaceVideo(src: string, attrs: Record<string, unknown>, file?: { conversationId: string; path: string }): HTMLElement {
  const video = h('video', attrs as never);
  // Where the system has no codec for it (some Linux setups), a still and the system's player.
  if (file) {
    let replaced = false;
    let converted = false;
    video.addEventListener('error', () => {
      if (replaced || !video.getAttribute('src')) return;
      // First try: the same clip as Ogg Theora, which the base media plugins can play.
      if (!converted) {
        converted = true;
        video.setAttribute('title', 'Converting the video for this window…');
        void invoke<string>('chat_playable_video', file)
          .then((b64) => {
            const bytes = Uint8Array.from(atob(b64), (c) => c.charCodeAt(0));
            video.src = URL.createObjectURL(new Blob([bytes], { type: 'video/ogg' }));
            video.removeAttribute('title');
          })
          .catch(() => video.dispatchEvent(new Event('error')));
        return;
      }
      replaced = true;
      const still = h('div', { class: 'video-fallback' }, h('span', { class: 'muted small' }, 'This window cannot play the video here.'));
      const play = button({ variant: 'primary', icon: 'play', label: 'Play in your video player', onClick: () => void call('chat_open_workspace_file', file).catch(shown) });
      const thumb = String(attrs.class ?? '').includes('output-thumb');
      const box = h('div', { class: `video-fallback-box ${String(attrs.class ?? '')}` }, still, thumb ? null : h('div', { class: 'video-fallback-actions' }, play));
      if (thumb) clear(still);
      video.replaceWith(box);
      void invoke<string>('chat_video_poster', file)
        .then((jpeg) => clear(still, h('img', { src: `data:image/jpeg;base64,${jpeg}`, alt: 'A still from the video' })))
        .catch(() => undefined);
    });
  }
  void fetch(src)
    .then((r) => (r.ok ? r.blob() : Promise.reject(new Error(String(r.status)))))
    .then((b) => {
      video.src = URL.createObjectURL(b);
    })
    .catch(() => {
      video.src = src;
    });
  return video;
}

/** A clip made by generate_video: a player while it is ready, a wait line while it is made. */
export function renderVideo(part: Extract<Part, { kind: 'tool' }>, live: boolean, conversationId: string): HTMLElement {
  const animation = part.name === 'make_animation';
  const prompt = animation ? (typeof part.arguments.name === 'string' ? part.arguments.name : 'Animation') : typeof part.arguments.prompt === 'string' ? part.arguments.prompt : '';
  const running = live && part.output === null;
  const waiting = running && awaitsApproval(part, state.approvals);
  let file = '';
  try {
    file = part.output && !part.isError ? ((JSON.parse(part.output) as { file?: string }).file ?? '') : '';
  } catch {
    file = '';
  }
  const shape = typeof part.arguments.shape === 'string' ? part.arguments.shape : 'landscape';
  const body = running
    ? h('div', { class: 'image-wait' }, waiting ? null : activity('tool'), waiting ? 'Waiting for your approval' : animation ? 'Rendering the animation… this takes a minute or more.' : 'Making the video… this takes a minute or two.')
    : file
      ? workspaceVideo(workspaceUrl(conversationId, file), { class: `generated-video ${shape}`, controls: true, loop: true, playsinline: true, preload: 'metadata' }, { conversationId, path: file })
      : h('pre', { class: 'run-stderr' }, blockedSentence(part.output) ?? part.output ?? 'The video could not be made.');
  const progress = running
    ? animation
      ? 'Rendering an animation…'
      : 'Creating a video…'
    : part.isError
      ? animation
        ? 'Could not render the animation'
        : 'Could not create the video'
      : animation
        ? 'Rendered an animation'
        : 'Created a video';
  const copy = iconButton({ icon: 'copy', title: 'Copy description', size: 'sm' });
  copy.addEventListener('click', () => {
    void navigator.clipboard.writeText(prompt);
    toast('Description copied.');
  });
  return h(
    'div',
    { class: 'canvas-step' },
    h('div', { class: 'canvas-label' }, waiting ? wantsLabel(part.name) : progress),
    h('div', { class: 'image-card' }, body, h('div', { class: 'image-caption' }, h('span', { class: 'muted' }, prompt), copy))
  );
}

export function renderCodeRun(part: Extract<Part, { kind: 'tool' }>, live: boolean, conversationId: string): HTMLElement {
  const language = typeof part.arguments.language === 'string' ? part.arguments.language : 'python';
  const code = typeof part.arguments.code === 'string' ? part.arguments.code : '';
  const running = live && part.output === null;
  const report = parse(part.output);
  const name = LANGUAGE_NAMES[report?.language ?? language] ?? language;
  const stopped = wasStopped(part);
  const failed = part.isError && !stopped;

  const copy = iconButton({ icon: 'copy', title: 'Copy code', size: 'sm' });
  copy.addEventListener('click', (e) => {
    e.preventDefault();
    void navigator.clipboard.writeText(code);
    toast('Code copied.');
  });
  // What it did in words anyone reads; the language is a detail beside it, and a shell's name an advanced one.
  const advanced = showAdvanced.get();
  const commands = name === LANGUAGE_NAMES.bash;
  const doing = awaitsApproval(part, state.approvals) ? wantsLabel(part.name) : commands ? 'Running commands…' : 'Running code…';
  const title = running ? doing : stopped ? 'Stopped before it finished' : commands ? 'Ran commands' : 'Ran code';
  const meta = report ? [`${formatNumber(report.seconds, 1, true)}s`, ...(report.isolated && advanced ? [' · ', h('span', {}, 'sandboxed')] : [])] : [];
  // The code opens on a click; with advanced options on it is open while it runs.
  const codeBlock = runRow(
    part.callId,
    code,
    running && advanced,
    [
      icon('terminal', 15),
      h('strong', {}, title),
      h('span', { class: 'muted run-lines' }, ...(commands && !advanced ? [] : [h('span', { class: 'no-translate' }, name), ' · ']), h('span', {}, plural(code.split('\n').length, { one: '{0} line', other: '{0} lines' }))),
      h('span', { class: 'spacer' }),
      h('span', { class: 'muted run-time', title: report?.isolated ? 'sandboxed' : undefined }, meta),
      runStatus(part, report, running),
      copy,
    ],
    h('pre', { class: 'step-pre' }, h('code', {}, code))
  );

  const body: (HTMLElement | null)[] = [codeBlock];
  if (report) {
    body.push(runOutput(report, failed));
    const made = report.files.filter((f) => f.new);
    const images = made.filter((f) => IMAGE.test(f.name));
    if (images.length) {
      body.push(
        h(
          'div',
          { class: 'run-images' },
          images.map((f) => h('img', { src: workspaceUrl(conversationId, f.name), alt: f.name, title: f.name }))
        )
      );
    }
    const others = made.filter((f) => !IMAGE.test(f.name));
    if (others.length) {
      body.push(
        h(
          'div',
          { class: 'run-files' },
          others.map((f) => h('span', { class: 'run-file' }, icon('file', 13), f.name, h('small', { class: 'muted' }, fileSize(f.bytes))))
        )
      );
    }
  } else if (part.output && !running && !stopped) {
    // What the tool said instead of a report: in the card's own margins, as the streams are.
    body.push(h('div', { class: 'run-streams' }, h('pre', { class: 'run-stderr' }, part.output)));
  }
  return h('div', { class: 'canvas-step' }, h('div', { class: `run-card${failed ? ' failed' : ''}` }, ...body));
}

/** A page opened in the real browser (browser_view): its screenshot, and the text it read. */
export function renderPageView(part: Extract<Part, { kind: 'tool' }>, live: boolean, conversationId: string): HTMLElement {
  const url = typeof part.arguments.url === 'string' ? part.arguments.url : '';
  const running = live && part.output === null;
  let out: { file?: string; title?: string; text?: string; steps?: string[] } = {};
  try {
    out = part.output && !part.isError ? (JSON.parse(part.output) as typeof out) : {};
  } catch {
    out = {};
  }
  let shot: HTMLElement | null = null;
  if (out.file) {
    const src = workspaceUrl(conversationId, out.file);
    const img = h('img', { class: 'generated-image page-shot', src, alt: out.title || url, title: 'Open larger' });
    img.addEventListener('click', () => void modal((close) => h('div', { class: 'image-modal', on: { click: close } }, h('img', { src, alt: out.title || url })), true));
    shot = img;
  }
  const text = out.text
    ? h('details', { class: 'bubble-file' }, h('summary', {}, icon('file', 14), h('span', {}, 'What the page says'), h('small', { class: 'muted' }, `${formatNumber(out.text.length)} characters`)), h('pre', {}, out.text))
    : null;
  return h(
    'div',
    { class: 'canvas-step' },
    h(
      'div',
      { class: 'canvas-label' },
      running ? (part.name === 'browser_act' ? 'Using the page…' : 'Opening the page in the browser…') : part.isError ? 'Could not open the page' : part.name === 'browser_act' ? 'Used the page' : 'Opened the page in the browser'
    ),
    h(
      'div',
      { class: 'image-card' },
      running ? h('div', { class: 'image-wait' }, activity('tool'), url) : part.isError ? h('pre', { class: 'run-stderr' }, blockedSentence(part.output) ?? part.output ?? '') : shot,
      out.steps?.length
        ? h(
            'ol',
            { class: 'page-steps' },
            out.steps.map((s) => h('li', { class: s.includes('failed:') ? 'error-text' : '' }, s.replace(/^\d+\.\s*/, '')))
          )
        : null,
      text,
      h('div', { class: 'image-caption' }, h('a', { class: 'muted', href: url, target: '_blank', rel: 'noopener noreferrer' }, out.title ? `${out.title} · ${url}` : url))
    )
  );
}
