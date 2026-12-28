/** Watching time by day, and the weeks, months and years made of it. */
import { num } from './text';

export interface Watched { ms: number; name?: string; series?: boolean }
/** By date, such as 2026-12-28, and by the key of the title. "" is what could not be recognized as one. */
export type DayLog = Record<string, Record<string, Watched>>;
export type Span = 'week' | 'month' | 'year';
/** A column of the diagram: a day, or a month in the diagram of a year. */
export interface Column { label: string; name: string; dates: string[]; ms: number; future: boolean }
export interface Sum extends Watched { key: string }

const MONTHS = ['کانوونی دووەم', 'شوبات', 'ئازار', 'نیسان', 'ئایار', 'حوزەیران', 'تەمموز', 'ئاب', 'ئەیلوول', 'تشرینی یەکەم', 'تشرینی دووەم', 'کانوونی یەکەم'];
// The week begins on Saturday.
const DAYS = ['شەممە', 'یەکشەممە', 'دووشەممە', 'سێشەممە', 'چوارشەممە', 'پێنجشەممە', 'هەینی'];
const SHORT = ['شەممە', 'یەک', 'دوو', 'سێ', 'چوار', 'پێنج', 'هەینی'];

const two = (n: number) => String(n).padStart(2, '0');
export const dateKey = (d: Date) => `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())}`;
const plus = (d: Date, days: number) => new Date(d.getFullYear(), d.getMonth(), d.getDate() + days);
const weekday = (d: Date) => (d.getDay() + 1) % 7;
const month = (d: Date) => MONTHS[d.getMonth()]!;
const dayName = (d: Date) => `${DAYS[weekday(d)]}، ${num(d.getDate())}ی ${month(d)}`;

/** The first day of the span that lies `back` spans before the one of `today`. */
function begin(span: Span, back: number, today: Date): Date {
  if (span === 'week') return plus(today, -weekday(today) - 7 * back);
  if (span === 'month') return new Date(today.getFullYear(), today.getMonth() - back, 1);
  return new Date(today.getFullYear() - back, 0, 1);
}

export function totals(log: DayLog, dates: string[]): Sum[] {
  const all = new Map<string, Sum>();
  for (const date of dates) {
    for (const [key, w] of Object.entries(log[date] ?? {})) {
      const old = all.get(key);
      all.set(key, { key, name: w.name || old?.name, series: w.series || old?.series, ms: (old?.ms ?? 0) + w.ms });
    }
  }
  return [...all.values()].sort((a, b) => b.ms - a.ms);
}
const add = (log: DayLog, dates: string[]) => dates.reduce((n, d) => n + Object.values(log[d] ?? {}).reduce((m, w) => m + w.ms, 0), 0);

export interface Period { span: Span; name: string; when: string; columns: Column[]; dates: string[]; ms: number; /** Up to today. */ passed: number; before: number | null; unfinished: boolean }

export function period(log: DayLog, span: Span, back: number, today = new Date()): Period {
  const from = begin(span, back, today);
  const next = begin(span, back - 1, today);
  const now = dateKey(today);
  const dates: string[] = [];
  const columns: Column[] = [];
  for (let d = from; d < next; d = plus(d, 1)) {
    const key = dateKey(d);
    dates.push(key);
    if (span === 'year') {
      const last = columns[d.getMonth()] ?? (columns[d.getMonth()] = { label: num(d.getMonth() + 1), name: `${month(d)}ی ${num(d.getFullYear())}`, dates: [], ms: 0, future: key > now });
      last.dates.push(key);
    } else {
      const n = d.getDate();
      columns.push({ label: span === 'week' ? SHORT[weekday(d)]! : n === 1 || n % 5 === 0 ? num(n) : '', name: dayName(d), dates: [key], ms: 0, future: key > now });
    }
  }
  for (const c of columns) c.ms = add(log, c.dates);
  const passed = dates.filter((d) => d <= now).length;
  // Compared with as many days of the one before, and only if it was recorded.
  const old: string[] = [];
  for (let d = begin(span, back + 1, today); d < from && old.length < passed; d = plus(d, 1)) old.push(dateKey(d));
  const first = Object.keys(log).sort()[0] ?? now;
  const last = plus(next, -1);
  const names = {
    week: ['ئەم هەفتەیە', 'هەفتەی پێشوو', `${num(from.getDate())}${from.getMonth() === last.getMonth() ? '' : `ی ${month(from)}`} تا ${num(last.getDate())}ی ${month(last)}`],
    month: ['ئەم مانگە', 'مانگی پێشوو', `${month(from)}ی ${num(from.getFullYear())}`],
    year: ['ئەمساڵ', 'ساڵی پێشوو', num(from.getFullYear())],
  }[span];
  return { span, name: names[back] ?? names[2]!, when: names[2]!, columns, dates, ms: add(log, dates), passed, before: first <= old[0]! ? add(log, old) : null, unfinished: back === 0 };
}

/** How many spans one can go back until the first day there is. */
export function reach(log: DayLog, span: Span, today = new Date()): number {
  const first = Object.keys(log).sort()[0];
  let back = 0;
  if (first) while (back < 400 && dateKey(begin(span, back, today)) > first) back++;
  return back;
}

/** Lines of the scale: their distance, and the highest one. */
export function scale(most: number): { step: number; top: number; hours: boolean } {
  const minute = 60_000;
  const steps = [5, 10, 15, 30, 60, 120, 180, 240, 300, 360, 600, 720, 1200, 1500, 3000, 6000].map((m) => m * minute);
  const step = steps.find((s) => most <= s * 3) ?? steps.at(-1)!;
  return { step, top: Math.max(1, Math.ceil(most / step)) * step, hours: step >= 60 * minute };
}
