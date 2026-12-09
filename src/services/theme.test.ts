import { describe, expect, it } from "vitest";
import { loadTheme, resolveTheme, saveTheme } from "./theme";

describe("theme", () => {
  it("defaults to system and persists overrides", () => {
    const store = new Map<string, string>();
    const storage = {
      getItem: (k: string) => store.get(k) ?? null,
      setItem: (k: string, v: string) => {
        store.set(k, v);
      },
    };
    expect(loadTheme(storage)).toBe("system");
    saveTheme("light", storage);
    expect(loadTheme(storage)).toBe("light");
  });

  it("resolves system against prefers-color-scheme", () => {
    expect(resolveTheme("system", true)).toBe("light");
    expect(resolveTheme("system", false)).toBe("dark");
    expect(resolveTheme("dark", true)).toBe("dark");
    expect(resolveTheme("light", false)).toBe("light");
  });
});
