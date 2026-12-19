/** Project citations use exact keys. A search excerpt guards against reuse of a heading. */
import type { Decision, NotebookView, Part } from './api';

export type ProjectCitation = { tab: 'decisions' | 'notebook'; key: string; excerpts: string[]; body?: string };

export function citationFor(project: string, tab: ProjectCitation['tab'], key: string, parts: readonly Part[]): ProjectCitation | null {
  const excerpts: string[] = [];
  for (const part of parts) {
    if (part.kind !== 'tool' || part.name !== 'search_project' || !part.output || part.isError) continue;
    try {
      const search = JSON.parse(part.output) as { projectId?: string; results?: { kind: string; title?: string; id?: string; text?: string }[] };
      for (const hit of search.results ?? []) {
        if (tab === 'notebook' ? hit.kind !== 'notebook' || hit.title !== key : hit.kind !== 'decision' || hit.id !== key) continue;
        if (search.projectId && search.projectId !== project) return null;
        if (tab === 'notebook' && hit.text) excerpts.push(hit.text.replace(/^…/, ''));
      }
    } catch {
      // Older turns and citations from the prompt can have no search metadata.
    }
  }
  return key ? { tab, key, excerpts } : null;
}

export function hasDecision(decisions: readonly Pick<Decision, 'id' | 'status'>[], key: string): boolean {
  const matches = decisions.filter((d) => d.id === key);
  return matches.length === 1 && (matches[0]!.status === 'active' || matches[0]!.status === 'superseded');
}

/** Mirror Notebook::parse, including fenced examples. Never pick the first duplicate. */
export function citedSection(markdown: string, citation: ProjectCitation): { index: number; count: number; body: string } | null {
  const lines = markdown.split(/\r?\n/);
  const sections: { key: string; line: number }[] = [];
  let fenced = false;
  for (const [line, text] of lines.entries()) {
    if (/^\s*(?:```|~~~)/.test(text)) fenced = !fenced;
    if (!fenced && text.startsWith('## ')) sections.push({ key: text.slice(3).trim().replace(/#+$/, '').trim(), line });
  }
  const index = sections.findIndex((s) => s.key === citation.key);
  if (index < 0 || sections.some((s, i) => i !== index && s.key === citation.key)) return null;
  const body = lines
    .slice(sections[index]!.line + 1, sections[index + 1]?.line)
    .join('\n')
    .trim();
  if (!body || (citation.body !== undefined && citation.body !== body) || !citation.excerpts.every((text) => body.includes(text))) return null;
  return { index, count: sections.length, body };
}

/** A heading may have been deleted and reused. Check the version the answer could see. */
export async function verifySection(note: NotebookView | null, citation: ProjectCitation, time: string | null, version: (n: number) => Promise<string>): Promise<boolean> {
  if (!note) return false;
  const section = citedSection(note.markdown, citation);
  if (!section) return false;
  if (time && Date.parse(note.updatedAt) > Date.parse(time)) {
    const then = [...note.versions].reverse().find((v) => Date.parse(v.at) <= Date.parse(time));
    if (!then || citedSection(await version(then.number), citation)?.body !== section.body) return false;
  }
  // The destination rechecks this exact body after its asynchronous read.
  citation.body = section.body;
  return true;
}
