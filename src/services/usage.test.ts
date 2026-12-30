import { describe, expect, it } from "vitest";
import { EMPTY_USAGE, usageBars } from "./usage";

const now = new Date(2026, 11, 30, 14, 5);
const usage = {
  days: { "2025-12-31": [1, 1], "2026-12-01": [10, 2], "2026-12-30": [100, 20] },
  hours: { "2026-12-30T13": [100, 20] },
} as const;
const sum = (bars: { received: number }[]) => bars.reduce((total, b) => total + b.received, 0);
const data = JSON.parse(JSON.stringify(usage));

describe("usage bars", () => {
  it("draws every hour, day and month, including empty ones", () => {
    expect(usageBars(data, "day", now)).toHaveLength(24);
    expect(usageBars(data, "day", now)[13]).toMatchObject({ received: 100, sent: 20 });
    expect(usageBars(data, "week", now)).toHaveLength(7);
    expect(sum(usageBars(data, "week", now))).toBe(100);
    expect(usageBars(data, "month", now)).toHaveLength(30);
    expect(sum(usageBars(data, "month", now))).toBe(110);
    expect(usageBars(data, "all", now)).toHaveLength(13);
    expect(sum(usageBars(data, "all", now))).toBe(111);
  });

  it("switches to years after two years of history", () => {
    const long = { days: { "2023-05-02": [5, 5] as [number, number] }, hours: {} };
    const bars = usageBars(long, "all", now);
    expect(bars.map((b) => b.start.getFullYear())).toEqual([2023, 2024, 2025, 2026]);
    expect(bars[0].received).toBe(5);
  });

  it("has no bars for all time when nothing was counted", () => {
    expect(usageBars(EMPTY_USAGE, "all", now)).toEqual([]);
  });
});
