import { createI18n } from "vue-i18n";
import en from "./locales/en";
import zh from "./locales/zh";

export type AppLocale = "en" | "zh";

const stored = (typeof localStorage !== "undefined" &&
  localStorage.getItem("andvpn.locale")) as AppLocale | null;

export const i18n = createI18n({
  legacy: false,
  locale: stored === "zh" ? "zh" : "en",
  fallbackLocale: "en",
  messages: { en, zh },
});

export function setLocale(locale: AppLocale) {
  i18n.global.locale.value = locale;
  localStorage.setItem("andvpn.locale", locale);
}
