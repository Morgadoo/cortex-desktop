import { localDay, parseTime } from '../../core/tasks';

const weekdays = [
  ['sunday', 'domingo', 'dimanche', 'sonntag'],
  ['monday', 'segunda', 'lunes', 'lundi', 'montag'],
  ['tuesday', 'terça', 'martes', 'mardi', 'dienstag'],
  ['wednesday', 'quarta', 'miércoles', 'mercredi', 'mittwoch'],
  ['thursday', 'quinta', 'jueves', 'jeudi', 'donnerstag'],
  ['friday', 'sexta', 'viernes', 'vendredi', 'freitag'],
  ['saturday', 'sábado', 'samedi', 'samstag'],
];

/** Calendar dates use local days, including across daylight-saving changes. */
export function scheduleFields(text: string, now = new Date()) {
  const date = new Date(now);
  const clock = /(?:^|\s)(?:(?:at|às?|a las|à|um)\s+(\d{1,2}(?:[:h]\d{2})?h?)|(\d{1,2}(?:[:h]\d{2}|h|(?=\s*[ap]m))))(?:\s*([ap]m|uhr))?(?=$|[\s,.!])/iu.exec(text);
  const value = clock?.[1] ?? clock?.[2] ?? '';
  const suffix = clock?.[3]?.toLowerCase();
  let time = parseTime(value);
  if (time && (suffix === 'am' || suffix === 'pm')) {
    const hours = Number(time.slice(0, 2));
    time = hours > 12 || !hours ? null : String((hours % 12) + (suffix === 'pm' ? 12 : 0)).padStart(2, '0') + time.slice(2);
  }
  let title = time && clock ? text.replace(clock[0], ' ') : text;
  const day = /(?:^|\s)(?:(?:on|na|no|el|le|am)\s+)?(\d{4}-\d{2}-\d{2}|aujourd[’']hui|[\p{L}]+)(?:-feira)?(?=$|[\s,.!])/giu;
  let found = false;
  title = title.replace(day, (original, word: string) => {
    if (found) return original;
    const name = word.toLowerCase();
    const index = weekdays.findIndex((d) => d.includes(name));
    if (index >= 0) date.setDate(date.getDate() + ((index - date.getDay() + 7) % 7 || 7));
    else if (['tomorrow', 'amanhã', 'mañana', 'demain', 'morgen'].includes(name)) date.setDate(date.getDate() + 1);
    else if (/^\d/.test(name)) {
      const [year, month, day] = name.split('-').map(Number);
      const parsed = new Date(year!, month! - 1, day!, 12);
      if (localDay(parsed) !== name) return original;
      date.setTime(parsed.getTime());
    } else if (!['today', 'hoje', 'hoy', 'aujourd’hui', "aujourd'hui", 'heute'].includes(name)) return original;
    found = true;
    return ' ';
  });
  if (!found && (!time || time <= now.toTimeString().slice(0, 5))) date.setDate(date.getDate() + 1);
  title = title
    .replace(
      /^(?:(?:please )?(?:remind me|set a reminder|lembra-me|recorda-me|cria um lembrete|recuérdame|rappelle-moi|erinnere mich)(?:\s+(?:to|de|for|an))?|(?:book|schedule|marca|agenda|agendar|planifie|programa)\s+(?:a|an|uma|um|une|una)?)(?=\s|$)/iu,
      ''
    )
    .replace(/\s+/g, ' ')
    .trim();
  return { title, date: localDay(date), time: time ?? '09:00' };
}

export function routineFields(text: string, now = new Date()) {
  const daily = /(?:^|\s)(?:daily|every day|todos os dias|diária|todos los días|cada día|chaque jour|täglich)(?=\s|$)/iu;
  const { title, date, time } = scheduleFields(text.replace(daily, ' '), now);
  const frequency = daily.test(text) ? { kind: 'daily' as const, time } : { kind: 'once' as const, date, time };
  return { title, prompt: title, frequency };
}

export function codeFields(text: string) {
  const [request, ...description] = text.split(/:\s+/u);
  const folder = request?.match(/(?:^|\s)(?:folder|pasta|carpeta|dossier|ordner)\s+(.+)$/iu)?.[1]?.trim();
  return { folder, task: description.join(': ') };
}

export function queryOf(text: string) {
  const before = text.match(/^(?:find|search|procura|pesquisa)\s+(.+?)\s+(?:in|nas|nos)\s+(?:my\s+)?(?:chats|notes|conversas|notas)$/iu);
  if (before) return before[1]!;
  return text.replace(/^.*?\b(?:chats|notes|conversas|notas|conversations|notizen)(?:\s+(?:and|e|y|et|und)\s+(?:chats|notes|conversas|notas|conversations|notizen))?\b(?:\s+(?:for|por|sobre|about|pour|nach)\b)?[:\s]*/iu, '').trim();
}

export function noteTitle(text: string) {
  return text.replace(/^.*?\b(?:note|nota|notiz)\b(?:\s+(?:about|called|sobre|chamada|sur|zu)\b)?[:\s]*/iu, '').trim();
}

export function noteFields(text: string) {
  const body = noteTitle(text);
  // Only the suggested filename is shortened. Keep Markdown and line breaks in the editor.
  const first = body.split(/[\r\n]/u, 1)[0]!.replace(/[\\/:*?"<>|]/gu, ' ');
  return {
    name: Array.from(first)
      .slice(0, 60)
      .join('')
      .trim()
      .replace(/[. ]+$/u, ''),
    body,
  };
}

/** Prefer the longest complete name. Ambiguous names must never choose a target. */
export function matchName<T>(text: string, items: T[], name: (item: T) => string): T | undefined {
  const source = ` ${text.toLowerCase().replace(/:(?=\s)|[.!?]+$/g, '')} `;
  const matches = items.filter((item) => name(item) && source.includes(` ${name(item).toLowerCase()} `)).sort((a, b) => name(b).length - name(a).length);
  return matches[0] && (!matches[1] || name(matches[0]).length !== name(matches[1]).length) ? matches[0] : undefined;
}
