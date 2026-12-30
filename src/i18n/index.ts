import { createI18n } from "vue-i18n";
import { LANGUAGES, type AppLocale } from "./languages";

export { LANGUAGES, type AppLocale };

/** localStorage key for the user's Appearance language override. */
export const LOCALE_STORAGE_KEY = "andvpn.locale";

function isAppLocale(value: string | null | undefined): value is AppLocale {
  return LANGUAGES.some((language) => language.code === value);
}

function primaryOf(tag: string): string {
  return tag.trim().toLowerCase().replace(/_/g, "-").split("-")[0] ?? "";
}

/**
 * Map a BCP 47 / OS language tag to an app locale.
 * A tag whose language we have maps to it; anything else to English.
 */
export function mapSystemLanguageTag(tag: string | null | undefined): AppLocale {
  const primary = tag ? primaryOf(tag) : "";
  return isAppLocale(primary) ? primary : "en";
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
    // Walk the preference list until we hit a language we have.
    if (isAppLocale(primaryOf(tag))) return mapSystemLanguageTag(tag);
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
  messages: Object.fromEntries(
    LANGUAGES.map((language) => [language.code, language.messages]),
  ),
});

/** Right to left for the languages written that way. */
export function applyDirection(locale: string) {
  if (typeof document === "undefined") return;
  const language = LANGUAGES.find((entry) => entry.code === locale);
  document.documentElement.lang = locale;
  document.documentElement.dir = language?.rtl ? "rtl" : "ltr";
}

applyDirection(initialLocale);

/** Persist an explicit user choice from Settings (Appearance). */
export function setLocale(locale: AppLocale) {
  if (!isAppLocale(locale)) return;
  i18n.global.locale.value = locale;
  applyDirection(locale);
  try {
    localStorage.setItem(LOCALE_STORAGE_KEY, locale);
  } catch {
    // Ignore quota / private-mode failures; in-memory locale still updates.
  }
}
