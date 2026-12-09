import { createI18n } from "vue-i18n";
import en from "./locales/en";
import fr from "./locales/fr";
import zh from "./locales/zh";

export type AppLocale = "en" | "zh" | "fr";

/** localStorage key for the user's Appearance language override. */
export const LOCALE_STORAGE_KEY = "andvpn.locale";

const APP_LOCALES: readonly AppLocale[] = ["en", "zh", "fr"];

function isAppLocale(value: string | null | undefined): value is AppLocale {
  return value === "en" || value === "zh" || value === "fr";
}

/**
 * Map a BCP 47 / OS language tag to an app locale.
 * fr* → fr, zh* → zh, en* → en, anything else → en.
 */
export function mapSystemLanguageTag(tag: string | null | undefined): AppLocale {
  if (!tag) return "en";
  const primary = tag.trim().toLowerCase().replace(/_/g, "-").split("-")[0] ?? "";
  if (primary === "fr") return "fr";
  if (primary === "zh") return "zh";
  if (primary === "en") return "en";
  return "en";
}

/**
 * Prefer the first entry in `languages`; if that list is empty/missing, use
 * `language`. When both args are omitted, read `navigator.languages` /
 * `navigator.language` (Tauri webview mirrors the OS/device locale).
 */
export function detectSystemLocale(
  languages?: readonly string[] | null,
  language?: string | null,
): AppLocale {
  const fromNavigator = typeof navigator !== "undefined";
  const list =
    languages === undefined
      ? fromNavigator
        ? navigator.languages
        : undefined
      : languages;
  const single =
    language === undefined
      ? fromNavigator
        ? navigator.language
        : undefined
      : language;
  const tags = list?.length ? [...list] : single ? [single] : [];
  for (const tag of tags) {
    const primary = tag.trim().toLowerCase().replace(/_/g, "-").split("-")[0] ?? "";
    // Walk the preference list until we hit a supported primary (fr/zh/en).
    if (primary === "fr" || primary === "zh" || primary === "en") {
      return mapSystemLanguageTag(tag);
    }
  }
  return "en";
}

/**
 * Resolve the UI locale:
 * - Valid saved preference (Settings → Appearance) always wins.
 * - Otherwise map the OS/device locale (first run / no preference yet).
 */
export function resolveInitialLocale(
  stored: string | null | undefined,
  systemLanguages?: readonly string[],
  systemLanguage?: string,
): AppLocale {
  if (isAppLocale(stored)) return stored;
  return detectSystemLocale(systemLanguages, systemLanguage);
}

function readStoredLocale(): string | null {
  if (typeof localStorage === "undefined") return null;
  try {
    return localStorage.getItem(LOCALE_STORAGE_KEY);
  } catch {
    return null;
  }
}

const initialLocale = resolveInitialLocale(readStoredLocale());

export const i18n = createI18n({
  legacy: false,
  locale: initialLocale,
  fallbackLocale: "en",
  messages: { en, zh, fr },
});

/** Persist an explicit user choice from Settings (Appearance). */
export function setLocale(locale: AppLocale) {
  if (!APP_LOCALES.includes(locale)) return;
  i18n.global.locale.value = locale;
  try {
    localStorage.setItem(LOCALE_STORAGE_KEY, locale);
  } catch {
    // Ignore quota / private-mode failures; in-memory locale still updates.
  }
}
