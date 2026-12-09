import { describe, expect, it } from "vitest";
import { describeExpiry, formatExpiry, localeTagFor } from "./expiry";
import en from "../i18n/locales/en";
import fr from "../i18n/locales/fr";
import zh from "../i18n/locales/zh";

const NOW = Date.parse("2026-12-04T00:00:00Z");
const DAY = 24 * 60 * 60 * 1000;
const iso = (ms: number) => new Date(ms).toISOString();

/** Tiny translator over the real locale files so copy changes are covered. */
function translator(messages: typeof en | typeof zh | typeof fr) {
  return (key: string, params: Record<string, unknown> = {}) => {
    const value = key
      .split(".")
      .reduce<unknown>((o, k) => (o as Record<string, unknown>)?.[k], messages);
    if (typeof value !== "string") throw new Error(`missing i18n key ${key}`);
    return value.replace(/\{(\w+)\}/g, (_, k) => String(params[k]));
  };
}

describe("describeExpiry", () => {
  it("treats null / blank / invalid as no expiry (muted)", () => {
    for (const v of [null, undefined, "", "   ", "not-a-date"]) {
      expect(describeExpiry(v, NOW)).toMatchObject({ kind: "none", tone: "muted", days: null });
    }
  });

  it("treats far-future sentinel dates as lifetime", () => {
    expect(describeExpiry("2099-01-01T00:00:00Z", NOW).kind).toBe("none");
    expect(describeExpiry("9999-12-31T00:00:00Z", NOW).kind).toBe("none");
  });

  it("counts whole days like Android and warns under 7", () => {
    expect(describeExpiry(iso(NOW + 30 * DAY + 1000), NOW)).toMatchObject({
      kind: "days",
      days: 30,
      tone: "ok",
    });
    expect(describeExpiry(iso(NOW + 7 * DAY + 1000), NOW).tone).toBe("ok");
    expect(describeExpiry(iso(NOW + 6 * DAY + 1000), NOW).tone).toBe("warn");
    expect(describeExpiry(iso(NOW + 1.5 * DAY), NOW).days).toBe(1);
  });

  it("flags today and expired", () => {
    expect(describeExpiry(iso(NOW + 3600_000), NOW)).toMatchObject({ kind: "today", tone: "warn" });
    expect(describeExpiry(iso(NOW - 3600_000), NOW)).toMatchObject({ kind: "expired", tone: "bad" });
  });
});

describe("formatExpiry", () => {
  const t = translator(en);

  it("shows a single no-expiry line (no redundant lifetime copy)", () => {
    const text = formatExpiry(describeExpiry(null, NOW), t, "en-US");
    expect(text.headline).toBe("No expiry");
    expect(text.detail).toBe("");
  });

  it("shows days remaining plus the expiration date", () => {
    const text = formatExpiry(describeExpiry("2026-12-31T12:00:00Z", NOW), t, "en-US");
    expect(text.headline).toBe("27 days left");
    expect(text.detail).toBe("Expires Dec 31, 2026");
  });

  it("singular day, today, expired", () => {
    expect(formatExpiry(describeExpiry(iso(NOW + 1.2 * DAY), NOW), t, "en-US").headline).toBe(
      "1 day left",
    );
    expect(formatExpiry(describeExpiry(iso(NOW + 3600_000), NOW), t, "en-US").headline).toBe(
      "Expires today",
    );
    const expired = formatExpiry(describeExpiry("2026-11-01T00:00:00Z", NOW), t, "en-US");
    expect(expired.headline).toBe("Expired");
    expect(expired.detail).toBe("Expired Nov 1, 2026");
  });

  it("is fully translated in zh-CN", () => {
    const tz = translator(zh);
    const text = formatExpiry(describeExpiry("2026-12-31T12:00:00Z", NOW), tz, localeTagFor("zh"));
    expect(text.headline).toBe("剩余 27 天");
    expect(text.detail).toContain("到期日");
    expect(formatExpiry(describeExpiry(null, NOW), tz, "zh-CN").headline).toBe("无到期时间");
  });

  it("formats expiry text and dates in French", () => {
    const tf = translator(fr);
    const text = formatExpiry(
      describeExpiry("2026-12-31T12:00:00Z", NOW),
      tf,
      localeTagFor("fr"),
    );
    expect(text.headline).toBe("27 jours restants");
    expect(text.detail).toContain("déc.");
  });
});

describe("i18n parity", () => {
  const keys = (o: unknown, prefix = ""): string[] =>
    Object.entries(o as Record<string, unknown>).flatMap(([k, v]) =>
      typeof v === "object" && v !== null ? keys(v, `${prefix}${k}.`) : [`${prefix}${k}`],
    );

  it("en, zh, and fr define exactly the same keys", () => {
    expect(keys(zh).sort()).toEqual(keys(en).sort());
    expect(keys(fr).sort()).toEqual(keys(en).sort());
  });
});
