import { LANGUAGES } from "../i18n/languages";
/**
 * Subscription expiry helpers — mirrors Android `AndVPNConfig`
 * (`daysRemaining` / `daysRemainingLabel` / badge tones).
 *
 * `null` / blank / unparseable / far-future sentinel = no expiry (lifetime).
 */

export type ExpiryKind = "none" | "expired" | "today" | "days";
export type ExpiryTone = "muted" | "ok" | "warn" | "bad";

export interface ExpiryInfo {
  kind: ExpiryKind;
  /** Whole days left (truncated, like Android `ChronoUnit.DAYS.between`). */
  days: number | null;
  date: Date | null;
  tone: ExpiryTone;
}

const DAY_MS = 24 * 60 * 60 * 1000;
/** Servers sometimes use a year-2099+ date to mean "never expires". */
const LIFETIME_YEAR = 2099;
/** Android warns when fewer than 7 days remain. */
const WARN_DAYS = 7;

export function describeExpiry(
  expiresAt: string | null | undefined,
  now: number = Date.now(),
): ExpiryInfo {
  const none: ExpiryInfo = { kind: "none", days: null, date: null, tone: "muted" };
  if (!expiresAt || !expiresAt.trim()) return none;
  const ms = Date.parse(expiresAt);
  if (Number.isNaN(ms)) return none;
  const date = new Date(ms);
  if (date.getUTCFullYear() >= LIFETIME_YEAR) return none;

  if (ms <= now) return { kind: "expired", days: -1, date, tone: "bad" };
  const days = Math.trunc((ms - now) / DAY_MS);
  if (days === 0) return { kind: "today", days: 0, date, tone: "warn" };
  return { kind: "days", days, date, tone: days < WARN_DAYS ? "warn" : "ok" };
}

export type Translate = (key: string, params?: Record<string, unknown>) => string;

export interface ExpiryText {
  /** e.g. "12 days left", "No expiry" */
  headline: string;
  /** e.g. "Expires Dec 31, 2026" or "Lifetime access" — never empty. */
  detail: string;
}

export function formatExpiry(
  info: ExpiryInfo,
  t: Translate,
  localeTag: string,
): ExpiryText {
  const dateText = info.date
    ? new Intl.DateTimeFormat(localeTag, { dateStyle: "medium" }).format(info.date)
    : "";
  switch (info.kind) {
    case "none":
      // Single clear line — avoid “No expiry / Lifetime access / no expiration date”.
      return { headline: t("subscription.noExpiry"), detail: "" };
    case "expired":
      return {
        headline: t("subscription.expired"),
        detail: t("subscription.expiredOn", { date: dateText }),
      };
    case "today":
      return {
        headline: t("subscription.expiresToday"),
        detail: t("subscription.expiresOn", { date: dateText }),
      };
    default:
      return {
        headline:
          info.days === 1
            ? t("subscription.dayLeft")
            : t("subscription.daysLeft", { n: info.days }),
        detail: t("subscription.expiresOn", { date: dateText }),
      };
  }
}

export function localeTagFor(locale: string): string {
  return LANGUAGES.find((language) => language.code === locale)?.dateTag ?? "en-US";
}
