/** Local calendar tokens and source-based operations for Notes. */
import { parser } from '@lezer/markdown';
import { isMap, isScalar, isSeq, parseDocument } from 'yaml';

type Settings = Partial<Record<string, string>>;
const pad = (n: number) => String(n).padStart(2, '0');

export function momentFormat(format: string, now: Date) {
  const y = now.getFullYear();
  const m = now.getMonth();
  const d = now.getDate();
  // Moment's English week 1 contains January 1 and starts on Sunday.
  const first = (year: number) => Date.UTC(year, 0, 1 - new Date(Date.UTC(year, 0, 1)).getUTCDay());
  const today = Date.UTC(y, m, d);
  const week = today >= first(y + 1) ? 1 : 1 + Math.floor((today - first(y)) / 604800000);
  const suffix = d >= 11 && d <= 13 ? 'th' : (['th', 'st', 'nd', 'rd'][d % 10] ?? 'th');
  const tokens: Record<string, string> = {
    YYYY: String(y),
    MM: pad(m + 1),
    DD: pad(d),
    Do: d + suffix,
    ww: pad(week),
    MMM: now.toLocaleString('en-US', { month: 'short' }),
    MMMM: now.toLocaleString('en-US', { month: 'long' }),
    ddd: now.toLocaleString('en-US', { weekday: 'short' }),
    dddd: now.toLocaleString('en-US', { weekday: 'long' }),
    HH: pad(now.getHours()),
    mm: pad(now.getMinutes()),
    ss: pad(now.getSeconds()),
  };
  return format.replace(/\[([^\]]*)\]|YYYY|MMMM|MMM|MM|DD|Do|dddd|ddd|ww|HH|mm|ss/g, (token, literal) => literal ?? tokens[token]);
}

export function dailyPath(settings: Settings, now: Date) {
  const folder = settings.folder?.replace(/\/+$/, '');
  const name = momentFormat(settings.format || 'YYYY-MM-DD', now);
  return [folder, name.concat('.md')].filter(Boolean).join('/');
}

export function templatePaths(paths: string[], folder?: string) {
  if (folder === undefined) return [];
  const prefix = folder.replace(/\/+$/, '');
  return paths.filter((path) => !prefix || path.startsWith(`${prefix}/`));
}

export function dailyTemplate(paths: string[], template: string, folder?: string) {
  const name = template.replace(/(?:\.md)?$/i, '.md');
  if (paths.includes(name)) return name;
  return templatePaths(paths, folder).find((path) => path === `${folder?.replace(/\/+$/, '')}/${name}`) ?? name;
}

export function expandTemplate(source: string, path: string, settings: Settings, now: Date) {
  const values: Record<string, string> = {
    title: path.slice(path.lastIndexOf('/') + 1, -3),
    date: momentFormat(settings.dateFormat || 'YYYY-MM-DD', now),
    time: momentFormat(settings.timeFormat || 'HH:mm', now),
  };
  return source.replace(/^\uFEFF/, '').replace(/\{\{(title|date|time)\}\}/g, (token, key) => values[key] ?? token);
}

export function tagGroups(tagged: Partial<Record<string, string[]>>) {
  const groups = new Map<string, Set<string>>();
  for (const [tag, paths] of Object.entries(tagged)) {
    let prefix = '';
    for (const part of tag.split('/')) {
      prefix = prefix ? `${prefix}/${part}` : part;
      const set = groups.get(prefix) ?? new Set<string>();
      for (const path of paths ?? []) set.add(path);
      groups.set(prefix, set);
    }
  }
  return groups;
}

function frontmatter(text: string) {
  const match = /^\uFEFF?---[ \t]*\n([\s\S]*?)^---[ \t]*(?:\n|$)/m.exec(text);
  return match?.index === 0 ? match : null;
}

export function outline(text: string) {
  const offset = frontmatter(text)?.[0].length ?? 0;
  const headings: { label: string; pos: number }[] = [];
  parser.parse(text.slice(offset)).iterate({
    enter({ name, from, to }) {
      if (/^(ATX|Setext)Heading/.test(name)) {
        const label = text.slice(offset + from, offset + to).replace(/^#+\s*|\s+#+\s*$|\n[=-]+\s*$/g, '');
        headings.push({ label, pos: offset + from });
      }
    },
  });
  return headings;
}

type Property = { key: string; kind: 'text' | 'list' | 'number' | 'checkbox' | 'date'; value: string; from: number; to: number; prefix: string; suffix: string };

export function properties(text: string, types: Settings) {
  const result: Property[] = [];
  const yaml = frontmatter(text)?.[1];
  if (!yaml) return result;
  const offset = text.indexOf('\n') + 1;
  const doc = parseDocument(yaml);
  if (doc.errors.length || !isMap(doc.contents)) return result;
  for (const { key, value } of doc.contents.items) {
    if (!isScalar(key) || typeof key.value !== 'string' || !(isScalar(value) || isSeq(value)) || !value.range || value.anchor || value.tag) continue;
    if (isSeq(value) && !value.items.every((item) => isScalar(item) && typeof item.value === 'string')) continue;
    const raw = isSeq(value) ? value.items.map((item) => (isScalar(item) ? item.value : '')) : value.value;
    const configured = types[key.value] ?? types[key.value.toLowerCase()];
    const inferred = Array.isArray(raw) ? 'list' : typeof raw === 'boolean' ? 'checkbox' : typeof raw === 'number' ? 'number' : 'text';
    const kind = configured === 'multitext' || configured === 'tags' || configured === 'aliases' ? 'list' : (configured ?? inferred);
    if (kind !== 'text' && kind !== 'list' && kind !== 'number' && kind !== 'checkbox' && kind !== 'date') continue;
    const [start, end] = value.range;
    const source = yaml.slice(start, end);
    if (Array.isArray(raw) && kind !== 'list') continue;
    if (typeof raw === 'string' && raw.includes('\n')) continue;
    result.push({
      key: key.value,
      kind,
      value: Array.isArray(raw) ? raw.join('\n') : String(raw ?? ''),
      from: offset + start,
      to: offset + start + source.trimEnd().length,
      prefix: yaml[start - 1] === ':' ? ' ' : '',
      suffix: yaml[end] === '#' ? ' ' : '',
    });
  }
  return result;
}

export function propertyEdit(field: Property, value: string) {
  const { kind, from, to } = field;
  const insert = kind === 'list' ? JSON.stringify(value.split('\n').filter(Boolean)) : kind === 'text' ? JSON.stringify(value) : value;
  return { from, to, insert: field.prefix + insert + field.suffix };
}
