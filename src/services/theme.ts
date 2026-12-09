/** Appearance theme preference (persisted). Resolves `system` against OS scheme. */

export type ThemeMode = "system" | "dark" | "light";

export const THEME_STORAGE_KEY = "andvpn.theme";

export function loadTheme(
  storage: Pick<Storage, "getItem"> | null = typeof localStorage !== "undefined"
    ? localStorage
    : null,
): ThemeMode {
  try {
    const raw = storage?.getItem(THEME_STORAGE_KEY);
    if (raw === "light" || raw === "dark" || raw === "system") return raw;
  } catch {
    /* ignore */
  }
  return "system";
}

export function saveTheme(
  mode: ThemeMode,
  storage: Pick<Storage, "setItem"> | null = typeof localStorage !== "undefined"
    ? localStorage
    : null,
): void {
  try {
    storage?.setItem(THEME_STORAGE_KEY, mode);
  } catch {
    /* ignore */
  }
}

export function resolveTheme(
  mode: ThemeMode,
  prefersLight: boolean = typeof window !== "undefined"
    ? window.matchMedia("(prefers-color-scheme: light)").matches
    : false,
): "dark" | "light" {
  if (mode === "light") return "light";
  if (mode === "dark") return "dark";
  return prefersLight ? "light" : "dark";
}

/** Apply resolved theme to `<html data-theme>`. */
export function applyTheme(mode: ThemeMode): "dark" | "light" {
  const resolved = resolveTheme(mode);
  if (typeof document !== "undefined") {
    document.documentElement.dataset.theme = resolved;
    document.documentElement.style.colorScheme = resolved;
  }
  return resolved;
}

export function setTheme(mode: ThemeMode): "dark" | "light" {
  saveTheme(mode);
  return applyTheme(mode);
}
