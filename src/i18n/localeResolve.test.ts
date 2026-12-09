import { describe, expect, it } from "vitest";
import {
  detectSystemLocale,
  mapSystemLanguageTag,
  resolveInitialLocale,
} from "./index";

describe("mapSystemLanguageTag", () => {
  it("maps French tags", () => {
    expect(mapSystemLanguageTag("fr")).toBe("fr");
    expect(mapSystemLanguageTag("fr-FR")).toBe("fr");
    expect(mapSystemLanguageTag("fr_CA")).toBe("fr");
    expect(mapSystemLanguageTag("FR-be")).toBe("fr");
  });

  it("maps Chinese tags", () => {
    expect(mapSystemLanguageTag("zh")).toBe("zh");
    expect(mapSystemLanguageTag("zh-CN")).toBe("zh");
    expect(mapSystemLanguageTag("zh-Hans-CN")).toBe("zh");
    expect(mapSystemLanguageTag("zh_TW")).toBe("zh");
  });

  it("maps English tags", () => {
    expect(mapSystemLanguageTag("en")).toBe("en");
    expect(mapSystemLanguageTag("en-US")).toBe("en");
    expect(mapSystemLanguageTag("en-GB")).toBe("en");
  });

  it("falls back to English for unsupported tags", () => {
    expect(mapSystemLanguageTag("de-DE")).toBe("en");
    expect(mapSystemLanguageTag("ja")).toBe("en");
    expect(mapSystemLanguageTag("")).toBe("en");
    expect(mapSystemLanguageTag(null)).toBe("en");
    expect(mapSystemLanguageTag(undefined)).toBe("en");
  });
});

describe("detectSystemLocale", () => {
  it("uses the first supported primary language in navigator.languages", () => {
    expect(detectSystemLocale(["fr-FR", "en-US"], "en-US")).toBe("fr");
    expect(detectSystemLocale(["zh-CN"], "en")).toBe("zh");
    expect(detectSystemLocale(["de-DE", "en-US"], "de-DE")).toBe("en");
  });

  it("falls back to the language arg when languages is empty", () => {
    expect(detectSystemLocale([], "zh-TW")).toBe("zh");
    expect(detectSystemLocale([], "fr-CA")).toBe("fr");
    expect(detectSystemLocale(null, "en-GB")).toBe("en");
  });
});

describe("resolveInitialLocale", () => {
  it("prefers a saved Settings preference over the OS locale", () => {
    expect(resolveInitialLocale("en", ["fr-FR"], "fr-FR")).toBe("en");
    expect(resolveInitialLocale("zh", ["en-US"], "en-US")).toBe("zh");
    expect(resolveInitialLocale("fr", ["zh-CN"], "zh-CN")).toBe("fr");
  });

  it("detects from OS when nothing is saved", () => {
    expect(resolveInitialLocale(null, ["fr-FR"], "fr-FR")).toBe("fr");
    expect(resolveInitialLocale(undefined, ["zh-CN"], "zh-CN")).toBe("zh");
    expect(resolveInitialLocale("", ["en-GB"], "en-GB")).toBe("en");
    expect(resolveInitialLocale("nope", ["de-DE"], "de-DE")).toBe("en");
  });
});
