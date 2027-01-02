/** Model output as safe HTML: Markdown, maths and code blocks, sanitised by DOMPurify. The only module that writes HTML into the page. */
import DOMPurify from 'dompurify';
import { translate } from '../core/i18n';
import katex from 'katex';
import { perfCount } from '../core/perf';
import { keepMarksWithCites } from './cite-wrap';
import { h } from './h';
import { foldLongCode, showWriting } from './long-code';
import { icon } from './icons';
import { showCopied } from './motion';
import { markdownSource, type Formula } from './markdown-source';

DOMPurify.addHook('afterSanitizeAttributes', (node) => {
  if (node.tagName === 'A') {
    // Links leave the app through the navigation policy, which opens the system browser.
    node.setAttribute('target', '_blank');
    node.setAttribute('rel', 'noopener noreferrer');
    // A citation reads as a site name, not a sentence: show it as a pill.
    const text = node.textContent?.trim() ?? '';
    if (text && text.length <= 40 && !/\s{2,}/.test(text) && text.split(/\s+/).length <= 3) node.classList.add('cite');
  }
});

/** Model output as sanitized HTML. Never pass it to innerHTML without this. */
/** Run on every rendered Markdown fragment; favicon.ts adds icons and hover cards to citations. */
export const markdownHooks: ((root: DocumentFragment, sources?: () => ReadonlySet<string>) => void)[] = [];

function renderMath(root: DocumentFragment, formulas: Formula[]) {
  if (!formulas.length) return;
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  const nodes: Text[] = [];
  while (walker.nextNode()) nodes.push(walker.currentNode as Text);
  for (const node of nodes) {
    const value = node.nodeValue ?? '';
    if (!value.includes('@@MATH')) continue;
    const frag = document.createDocumentFragment();
    let last = 0;
    for (const m of value.matchAll(/@@MATH(\d+)@@/g)) {
      frag.append(value.slice(last, m.index));
      const f = formulas[Number(m[1])];
      if (f) {
        const html = katex.renderToString(f.tex, { displayMode: f.display, output: 'mathml', throwOnError: false });
        const holder = document.createElement(f.display ? 'div' : 'span');
        holder.className = f.display ? 'math-block' : 'math-inline';
        holder.title = f.tex;
        holder.innerHTML = DOMPurify.sanitize(html, { USE_PROFILES: { mathMl: true } });
        frag.append(holder);
      }
      last = (m.index ?? 0) + m[0].length;
    }
    frag.append(value.slice(last));
    node.replaceWith(frag);
  }
}

const RUNNABLE: Record<string, string> = { python: 'python', py: 'python', python3: 'python', javascript: 'javascript', js: 'javascript', node: 'javascript', bash: 'bash', sh: 'bash', shell: 'bash' };

/** What a text the reply set apart offers besides copying, connected like `codeBlocks` (canvas/document-export.ts). */
export const writingBlocks: { exportButton?: (text: string) => HTMLElement } = {};

/**
 * What a code block offers besides copying. Rendering stays free of backend calls: the shell
 * connects these at start (shell/code-blocks.ts).
 */
export const codeBlocks: {
  /** The sandbox's installed languages; a block in one of them gets a Run button. */
  languages: string[];
  preview?: (html: string) => void;
  /** Runs a snippet; resolves to the sandbox's JSON report, or to null when the person chose not to run it. Rejects with an error to show. */
  run: (language: string, code: string) => Promise<string | null>;
  /** Offers the block as a file. */
  save: (name: string, blob: Blob) => void;
} = { languages: [], run: () => Promise.resolve(''), save: () => undefined };

const EXTENSIONS: Record<string, string> = {
  python: 'py',
  py: 'py',
  javascript: 'js',
  js: 'js',
  typescript: 'ts',
  ts: 'ts',
  rust: 'rs',
  go: 'go',
  java: 'java',
  c: 'c',
  cpp: 'cpp',
  csharp: 'cs',
  ruby: 'rb',
  php: 'php',
  swift: 'swift',
  kotlin: 'kt',
  bash: 'sh',
  sh: 'sh',
  shell: 'sh',
  html: 'html',
  css: 'css',
  json: 'json',
  yaml: 'yaml',
  yml: 'yml',
  toml: 'toml',
  sql: 'sql',
  markdown: 'md',
  md: 'md',
  xml: 'xml',
  csv: 'csv',
};

/** `sources`: the sites and pages a reply really got; nothing is asked for any other link. */
export function markdown(text: string, options: { breaks?: boolean; openFence?: boolean; fold?: boolean; sources?: () => ReadonlySet<string> } = {}): DocumentFragment {
  perfCount('markdown');
  perfCount('markdown-chars', text.length);
  const { html, math, writing } = markdownSource(text, options);
  const clean = DOMPurify.sanitize(html, {
    FORBID_TAGS: ['style', 'form', 'input', 'button', 'iframe'],
    FORBID_ATTR: ['style', 'data-syntax', 'data-prefix'],
  });
  const template = document.createElement('template');
  template.innerHTML = clean;
  for (const mark of template.content.querySelectorAll<HTMLElement>('li span[data-task]')) {
    const item = mark.closest('li')!;
    item.classList.add('task-item');
    // Only a chat's saved answer can keep a tick (chat/ticks.ts), which then enables it.
    const box = h('input', { type: 'checkbox', class: 'task-box', disabled: true });
    if (mark.dataset.task === 'done') box.setAttribute('checked', '');
    box.setAttribute('aria-label', item.firstChild === mark ? (mark.nextSibling?.textContent ?? '').trim().slice(0, 120) : (item.textContent ?? '').trim().slice(0, 120));
    mark.replaceWith(box);
  }
  renderMath(template.content, math.formulas);
  // Each block takes its direction from its own text (UX audit U3-17): a Portuguese reply in the
  // Arabic interface keeps its full stop on the right, and an Arabic line in an English one too.
  // A list or a quote is one block: its bullets or its bar stand on the side its text starts.
  for (const block of template.content.querySelectorAll('p, ul, ol, h1, h2, h3, h4, h5, h6, blockquote, td, th, dd, dt')) if (!block.parentElement?.matches('li, blockquote') || block.matches('ul, ol')) block.setAttribute('dir', 'auto');
  // Library citations arrive as [document.ext]; show them as pills like web citations. Project
  // chats arrive as [chat:<id>#<message>] (search_project); the transcript makes them open the
  // message (chat/chat-citations.ts). Decisions arrive as [decision: <id>] (R4.4); the transcript
  // makes them open the project's Decisions tab.
  const walker = document.createTreeWalker(template.content, NodeFilter.SHOW_TEXT);
  const texts: Text[] = [];
  while (walker.nextNode()) texts.push(walker.currentNode as Text);
  const docRef =
    /\[(?:Knowledge: ([^\]\n]{1,80})|((?!notebook:)[^\]\n]{1,80}\.(?:md|txt|pdf|html?|csv|json|ya?ml|docx?|rs|py|ts|js))|chat:([0-9a-f][0-9a-f-]{7,35})#(\d{1,6})|decision:\s?(d[0-9a-f]{7})|notebook:\s?([^\]\n]+)|note:([0-9a-f]{12}))\]/g;
  for (const node of texts) {
    if (node.parentElement?.closest('code, pre, a')) continue;
    const value = node.nodeValue ?? '';
    if (!docRef.test(value)) continue;
    docRef.lastIndex = 0;
    const frag = document.createDocumentFragment();
    let last = 0;
    for (const m of value.matchAll(docRef)) {
      frag.append(value.slice(last, m.index));
      if (m[7]) frag.append(h('span', { class: 'cite cite-note app-text', 'data-note': m[0] }, icon('book', 12), 'Notes'));
      else if (m[6]) frag.append(h('span', { class: 'cite cite-doc cite-notebook', 'data-notebook': m[6].trim(), title: 'Notebook' }, icon('book', 12), m[6]));
      else if (m[5]) frag.append(h('span', { class: 'cite cite-doc cite-decision app-text', 'data-decision': m[5], title: 'A decision of this project' }, icon('check', 12), 'Decision'));
      else if (m[3]) frag.append(h('span', { class: 'cite cite-doc cite-chat app-text', 'data-chat': m[3], 'data-message': m[4]!, title: 'From a chat in this project' }, icon('chat', 12), 'Chat'));
      else frag.append(m[1] ? h('span', { class: 'cite cite-doc cite-knowledge', title: 'From your knowledge pages' }, icon('book', 12), m[1]) : h('span', { class: 'cite cite-doc', title: 'From your library' }, icon('file', 12), m[2]!));
      last = (m.index ?? 0) + m[0].length;
    }
    frag.append(value.slice(last));
    node.replaceWith(frag);
  }
  for (const slot of template.content.querySelectorAll<HTMLElement>('div[data-writing]')) {
    const body = writing.blocks[Number(slot.dataset.writing)] ?? '';
    const copy = h('button', { class: 'code-copy writing-copy', title: 'Copy the text' }, icon('copy', 14), 'Copy');
    copy.addEventListener('click', () => {
      void navigator.clipboard.writeText(body.trim());
      showCopied(copy, 14);
    });
    slot.replaceWith(
      h(
        'div',
        { class: 'writing-block' },
        h('div', { class: 'writing-head' }, icon('pencil', 13), h('span', { class: 'app-text' }, 'Text'), copy, writingBlocks.exportButton?.(body.trim())),
        h('div', { class: 'writing-body' }, markdown(body, { breaks: true, sources: options.sources }))
      )
    );
  }
  for (const pre of template.content.querySelectorAll('pre')) {
    const code = pre.querySelector('code');
    const lang = code?.className.match(/language-([\w+-]+)/)?.[1] ?? '';
    if (code && lang && !options.openFence) code.dataset.syntax = lang;
    const copy = h('button', { class: 'code-copy', title: 'Copy code' }, icon('copy', 14));
    copy.addEventListener('click', () => {
      void navigator.clipboard.writeText(code?.textContent ?? '');
      showCopied(copy, 14);
    });
    // Save the block as a file, named by its language.
    const save = h('button', { class: 'code-copy', title: 'Download as a file' }, icon('download', 14));
    save.addEventListener('click', () => codeBlocks.save(`snippet.${EXTENSIONS[lang.toLowerCase()] ?? 'txt'}`, new Blob([code?.textContent ?? ''], { type: 'text/plain' })));
    // Python, JavaScript and shell blocks run in the sandbox at a click, output below (Open WebUI).
    const runLang = RUNNABLE[lang.toLowerCase()];
    let run: HTMLElement | null = null;
    if (runLang && codeBlocks.languages.includes(runLang)) {
      const output = h('pre', { class: 'run-output' });
      run = h('button', { class: 'code-copy', title: 'Run', 'data-run': runLang }, icon('play', 14));
      run.addEventListener('click', async () => {
        run!.setAttribute('disabled', '');
        output.replaceChildren(h('span', { class: 'app-text' }, 'Running…'));
        // Where the button is now: a later drawing of the block may have taken it.
        run!.closest('.code-block')!.querySelector('pre')!.after(output);
        // A run that exits with an error still reports its output: show it the same way.
        const show = (raw: string, error: boolean) => {
          let result: { stdout?: string; stderr?: string; exit_code?: number; timed_out?: boolean } = {};
          try {
            result = JSON.parse(raw) as typeof result;
          } catch {
            result = error ? { stderr: raw, exit_code: 1 } : { stdout: raw };
          }
          const failed = error || (result.exit_code ?? 0) !== 0;
          const tail = result.timed_out ? 'stopped: it ran too long' : failed && result.exit_code !== undefined ? `exit code ${result.exit_code}` : '';
          output.textContent = [result.stdout?.trimEnd(), result.stderr?.trimEnd(), tail].filter(Boolean).join('\n') || (translate('(no output)') ?? '(no output)');
          output.classList.toggle('failed', failed);
        };
        try {
          const report = await codeBlocks.run(runLang, code?.textContent ?? '');
          if (report === null) output.remove();
          else show(report, false);
        } catch (e) {
          show(String(e), true);
        } finally {
          run!.removeAttribute('disabled');
        }
      });
    }
    const preview = lang.toLowerCase() === 'html' && codeBlocks.preview ? h('button', { class: 'code-copy', title: 'Preview', on: { click: () => codeBlocks.preview?.(code?.textContent ?? '') } }, icon('play', 14), 'Preview') : null;
    const head = h('div', { class: 'code-head' }, h('span', {}, lang), h('span', { class: 'code-actions' }, preview, run, save, copy));
    pre.before(head);
    const wrap = h('div', { class: 'code-block' });
    head.before(wrap);
    wrap.append(head, pre);
    // A diagram is drawn from its code, which is not read as code.
    if (options.fold && lang !== 'mermaid') (options.openFence ? showWriting : foldLongCode)(wrap, code?.textContent ?? '');
  }
  for (const hook of markdownHooks) hook(template.content, options.sources);
  keepMarksWithCites(template.content);
  return template.content;
}

/** What a miniature leaves out: anything that loads, plays, runs or takes input. */
const INERT_TAGS = ['style', 'form', 'input', 'button', 'iframe', 'img', 'picture', 'video', 'audio', 'source', 'track', 'svg', 'math', 'object', 'embed', 'link', 'meta'];

/**
 * A document's start as a gallery miniature draws it (gallery-previews, design D10): sanitised as
 * `markdown()` is, but with nothing that loads (images, media), links (unwrapped to their text),
 * runs or is clickable, and none of the hooks (no diagram frames, favicons or code-block buttons).
 * Formulas show as their TeX.
 */
export function inertMarkdown(text: string): DocumentFragment {
  const { html, math } = markdownSource(text, { breaks: true });
  const escapeHtml = (t: string) => t.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
  const withTex = html.replace(/@@MATH(\d+)@@/g, (_, i: string) => escapeHtml(math.formulas[Number(i)]?.tex ?? ''));
  const clean = DOMPurify.sanitize(withTex, { FORBID_TAGS: INERT_TAGS, FORBID_ATTR: ['style', 'src', 'srcset', 'href', 'action', 'formaction', 'poster', 'background'] });
  const template = document.createElement('template');
  template.innerHTML = clean;
  for (const a of template.content.querySelectorAll('a')) a.replaceWith(...a.childNodes);
  return template.content;
}
