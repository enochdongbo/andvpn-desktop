/** Data usage bars for a period. Same rules as the phone app. */

/** "2026-12-30" or "2026-12-30T13" -> [received, sent] */
export type UsageBuckets = Record<string, [number, number]>;

export interface ProfileUsage {
  days: UsageBuckets;
  hours: UsageBuckets;
}

export type UsagePeriod = "day" | "week" | "month" | "all";

export const USAGE_PERIODS: UsagePeriod[] = ["day", "week", "month", "all"];

/** Data moved in one bar of the chart: an hour, a day, a month or a year. */
export interface UsageBar {
  start: Date;
  received: number;
  sent: number;
}

export const EMPTY_USAGE: ProfileUsage = { days: {}, hours: {} };

const two = (value: number) => String(value).padStart(2, "0");
export const dayKey = (t: Date) => `${t.getFullYear()}-${two(t.getMonth() + 1)}-${two(t.getDate())}`;
const hourKey = (t: Date) => `${dayKey(t)}T${two(t.getHours())}`;

function bar(start: Date, value?: [number, number]): UsageBar {
  return { start, received: value?.[0] ?? 0, sent: value?.[1] ?? 0 };
}

/** The bars for a period, oldest first. Empty hours and days are included. */
export function usageBars(usage: ProfileUsage, period: UsagePeriod, now: Date): UsageBar[] {
  const [y, m, d] = [now.getFullYear(), now.getMonth(), now.getDate()];
  const lastDays = (count: number) =>
    Array.from({ length: count }, (_, i) => {
      const day = new Date(y, m, d - (count - 1 - i));
      return bar(day, usage.days[dayKey(day)]);
    });

  if (period === "day") {
    return Array.from({ length: 24 }, (_, hour) => {
      const start = new Date(y, m, d, hour);
      return bar(start, usage.hours[hourKey(start)]);
    });
  }
  if (period === "week") return lastDays(7);
  if (period === "month") return lastDays(30);

  const keys = Object.keys(usage.days).sort();
  if (keys.length === 0) return [];
  const [firstYear, firstMonth] = keys[0].split("-").map(Number);
  const months = (y - firstYear) * 12 + m - (firstMonth - 1) + 1;
  const byYear = months > 24;
  const sums = new Map<number, UsageBar>();
  // The month may run past December, so work out the real date first.
  const startOf = (year: number, month: number) => {
    const date = new Date(year, month, 1);
    return byYear ? new Date(date.getFullYear(), 0, 1) : date;
  };
  for (let i = 0; i < months; i++) {
    const start = startOf(firstYear, firstMonth - 1 + i);
    sums.set(start.getTime(), bar(start));
  }
  for (const key of keys) {
    const [year, month] = key.split("-").map(Number);
    const start = startOf(year, month - 1);
    const sum = sums.get(start.getTime()) ?? bar(start);
    sum.received += usage.days[key][0];
    sum.sent += usage.days[key][1];
    sums.set(start.getTime(), sum);
  }
  return [...sums.values()].sort((a, b) => a.start.getTime() - b.start.getTime());
}

export function usageBarLabel(start: Date, period: UsagePeriod, locale: string, byYear: boolean): string {
  if (period === "day") return `${two(start.getHours())}:00`;
  if (period === "week") return start.toLocaleDateString(locale, { weekday: "short" });
  if (period === "month") return start.toLocaleDateString(locale, { month: "short", day: "numeric" });
  return byYear
    ? String(start.getFullYear())
    : start.toLocaleDateString(locale, { month: "short", year: "numeric" });
}
