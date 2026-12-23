/**
 * A conversation as one self-contained web page: what was asked and answered, rendered, with code,
 * citations and sources, readable in light or dark, loading nothing from elsewhere.
 */
import { call, shown } from '../core/call';
import type { Conversation } from '../core/api';
import { escapeHtml } from '../core/format';
import { longDate } from '../core/locale';
import { hostOf } from '../ui/favicon';
import { h } from '../ui/h';
import { markdown } from '../ui/markdown';
import { toast } from '../ui/overlay';
import { textOf } from './transcript';
import { sourcesOf } from './turn-actions';
import { newestWork } from './simple-mode';

export function chatPage(c: Conversation, title: string): { title: string; page: string } {
  const body = document.createElement('div');
  for (const turn of c.turns) {
    if (turn.role === 'user') {
      body.append(h('section', { class: 'you' }, h('div', { class: 'who' }, 'You'), h('div', { class: 'bubble', dir: 'auto' }, textOf(turn.parts))));
      continue;
    }
    if (!newestWork(turn.parts)) continue;
    const answer = h('div', { class: 'markdown' });
    for (const part of turn.parts) if (part.kind === 'text') answer.append(markdown(part.text));
    // Frames, buttons and hover-only bits do not travel; links and text do.
    answer.querySelectorAll('iframe, button, .code-head, .preview-head, script, .cite-icon, .site-icon').forEach((el) => el.remove());
    const sources = sourcesOf(turn.parts).filter((s) => s.cited);
    body.append(
      h(
        'section',
        { class: 'assistant' },
        h('div', { class: 'who' }, 'Assistant'),
        answer,
        sources.length
          ? h(
              'div',
              { class: 'sources' },
              h('strong', {}, 'Sources'),
              h(
                'ol',
                {},
                sources.map((s) => h('li', {}, h('a', { href: s.url }, s.title), ` · ${hostOf(s.url)}`))
              )
            )
          : null
      )
    );
  }
  const esc = escapeHtml;
  const page = `<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src data:; style-src 'unsafe-inline'">
<title>${esc(title)}</title>
<style>
:root { --bg: #fff; --fg: #1d1d1f; --muted: #6b6b70; --card: #f3f3f5; --border: #e3e3e6; --accent: #0f766e; color-scheme: light dark; }
@media (prefers-color-scheme: dark) { :root { --bg: #1e1e20; --fg: #ececee; --muted: #9a9aa0; --card: #2a2a2d; --border: #38383c; --accent: #5eead4; } }
body { margin: 0; background: var(--bg); color: var(--fg); font: 16px/1.6 system-ui, -apple-system, "Segoe UI", sans-serif; }
main { max-width: 780px; margin: 0 auto; padding: 32px 16px 64px; }
h1.title { font-size: 1.5rem; margin: 0 0 4px; } .meta { color: var(--muted); font-size: .85rem; margin-bottom: 28px; }
section { margin: 0 0 28px; } .who { font-size: .75rem; font-weight: 700; text-transform: uppercase; letter-spacing: .04em; color: var(--muted); margin-bottom: 6px; }
.you .bubble { background: var(--card); border-radius: 14px; padding: 10px 14px; white-space: pre-wrap; }
a { color: var(--accent); } pre { background: var(--card); border: 1px solid var(--border); border-radius: 10px; padding: 12px; overflow-x: auto; font-size: .85rem; }
code { font-family: ui-monospace, SFMono-Regular, Menlo, monospace; } :not(pre) > code { background: var(--card); border-radius: 4px; padding: 1px 4px; }
table { border-collapse: collapse; } th, td { border: 1px solid var(--border); padding: 4px 8px; } img { max-width: 100%; border-radius: 8px; }
.sources { font-size: .85rem; color: var(--muted); border-top: 1px solid var(--border); margin-top: 12px; padding-top: 8px; } .sources ol { margin: 4px 0 0; padding-left: 20px; }
details > summary { display: none; } .footer { color: var(--muted); font-size: .8rem; margin-top: 40px; }
</style></head><body><main>
<h1 class="title">${esc(title)}</h1><div class="meta">Shared from Cortex · ${longDate(new Date())}</div>
${body.innerHTML}
<div class="footer">AI answers can contain mistakes. Check important information.</div>
</main></body></html>`;
  return { title, page };
}

export async function saveChatPage({ title, page }: { title: string; page: string }) {
  await call<boolean>('chat_save_shared_page', { title, html: page }).then((ok) => {
    if (ok) toast('Saved as a web page. Send the file to share the chat.');
  }, shown);
}
