/** Local civil dates and the one outstanding month/day request for a calendar. */
import type { ActivityMonth, DayCounts } from '../core/generated/ipc';
import { localDay } from '../core/tasks';

export const civil = (day: string) => new Date(`${day}T12:00:00`);
export const total = (c?: DayCounts) => (c ? c.chats + c.tasks + c.merges + c.runs : 0);
export const intensity = (n: number) => (n >= 6 ? 3 : n >= 3 ? 2 : n ? 1 : 0);

export function weekStart(locale: string) {
  if (locale === 'pt' || locale === 'pt-PT') return 1;
  const region = new Intl.Locale(locale) as Intl.Locale & { getWeekInfo?(): { firstDay: number }; weekInfo?: { firstDay: number } };
  return ((region.getWeekInfo?.() ?? region.weekInfo)?.firstDay ?? (locale === 'ar' ? 6 : locale === 'en' ? 7 : 1)) % 7;
}

export function moveDay(day: string, key: string, since: string, today: string, rtl = false): string | null {
  const date = civil(day);
  const delta: Record<string, number> = { ArrowRight: rtl ? -1 : 1, ArrowLeft: rtl ? 1 : -1, ArrowDown: 7, ArrowUp: -7 };
  if (key === 'PageUp' || key === 'PageDown') {
    const n = date.getDate();
    date.setMonth(date.getMonth() + (key === 'PageUp' ? -1 : 1), 1);
    date.setDate(Math.min(n, new Date(date.getFullYear(), date.getMonth() + 1, 0).getDate()));
  } else if (delta[key]) date.setDate(date.getDate() + delta[key]);
  else return null;
  const next = localDay(date);
  return next < since ? since : next > today ? today : next;
}

type Read = (day: string | null, project: string | null, offset: number) => Promise<ActivityMonth>;
export class MonthReader {
  private sequence = 0;
  private key: string | null = null;
  status: 'loading' | 'error' | 'empty' | 'quiet' | 'ready' = 'loading';
  data: ActivityMonth | null = null;

  constructor(private read: Read) {}

  cancel() {
    this.sequence++;
    this.key = null;
    this.data = null;
  }

  async load(day: string | null, project: string | null, offset = 0, refresh = false) {
    const key = JSON.stringify([day, project, offset]);
    if (!refresh && this.key === key) return false;
    this.key = key;
    const seq = ++this.sequence;
    this.status = 'loading';
    try {
      const data = await this.read(day, project, offset);
      if (seq !== this.sequence) return false;
      this.data = data;
      this.status = !data.since ? 'empty' : data.items.length ? 'ready' : 'quiet';
    } catch {
      if (seq !== this.sequence) return false;
      this.status = 'error';
      this.key = null;
    }
    return true;
  }
}
