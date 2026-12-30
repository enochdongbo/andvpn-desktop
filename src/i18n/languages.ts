// Every language of the app. To add one: copy locales/en.ts, translate it,
// add a line here (and to "languages" under nsis in tauri.conf.json).
// English is first: it is used when the device has another language.
import ar from "./locales/ar";
import en from "./locales/en";
import fr from "./locales/fr";
import zh from "./locales/zh";

export const LANGUAGES = [
  { code: "en", name: "English", dateTag: "en-US", rtl: false, messages: en },
  { code: "fr", name: "Français", dateTag: "fr-FR", rtl: false, messages: fr },
  { code: "zh", name: "中文", dateTag: "zh-CN", rtl: false, messages: zh },
  { code: "ar", name: "العربية", dateTag: "ar", rtl: true, messages: ar },
] as const;

export type AppLocale = (typeof LANGUAGES)[number]["code"];
