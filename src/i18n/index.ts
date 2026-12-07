import { createI18n } from "vue-i18n";
import en from "./locales/en";
import fr from "./locales/fr";
import zh from "./locales/zh";

export type AppLocale = "en" | "zh" | "fr";

const stored = typeof localStorage !== "undefined" ? localStorage.getItem("andvpn.locale") : null;
const initialLocale: AppLocale =
  stored === "zh" || stored === "fr" ? stored : "en";

export const i18n = createI18n({
  legacy: false,
  locale: initialLocale,
  fallbackLocale: "en",
  messages: { en, zh, fr },
});

export function setLocale(locale: AppLocale) {
  i18n.global.locale.value = locale;
  localStorage.setItem("andvpn.locale", locale);
}
