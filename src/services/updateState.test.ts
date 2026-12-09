import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import en from "../i18n/locales/en";
import fr from "../i18n/locales/fr";
import zh from "../i18n/locales/zh";
import {
  EMPTY_PROGRESS,
  compareVersions,
  describeLastCheck,
  formatBytes,
  isNoticeVisible,
  isRemoteNewer,
  normalizeVersion,
  percentOf,
  reduceDownloadEvent,
  shouldOfferUpdate,
  summarizeNotes,
} from "./updateState";

function flatten(obj: unknown, prefix = ""): string[] {
  if (typeof obj !== "object" || obj === null) return [prefix];
  return Object.entries(obj).flatMap(([k, v]) => flatten(v, prefix ? `${prefix}.${k}` : k));
}

function placeholders(s: string): string[] {
  return [...s.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort();
}

function lookup(messages: unknown, key: string): string {
  return key.split(".").reduce<unknown>((o, k) => (o as Record<string, unknown>)?.[k], messages) as string;
}

describe("download progress", () => {
  it("computes clamped percentages and handles unknown totals", () => {
    expect(percentOf(50, 200)).toBe(25);
    expect(percentOf(500, 200)).toBe(100);
    expect(percentOf(10, null)).toBeNull();
    expect(percentOf(10, 0)).toBeNull();
  });

  it("folds started/progress/finished events", () => {
    let p = reduceDownloadEvent(EMPTY_PROGRESS, { event: "Started", data: { contentLength: 1000 } });
    expect(p).toEqual({ downloaded: 0, total: 1000, percent: 0 });
    p = reduceDownloadEvent(p, { event: "Progress", data: { chunkLength: 250 } });
    p = reduceDownloadEvent(p, { event: "Progress", data: { chunkLength: 250 } });
    expect(p.percent).toBe(50);
    p = reduceDownloadEvent(p, { event: "Finished" });
    expect(p.percent).toBe(100);
  });

  it("stays indeterminate without a content length", () => {
    let p = reduceDownloadEvent(EMPTY_PROGRESS, { event: "Started", data: {} });
    p = reduceDownloadEvent(p, { event: "Progress", data: { chunkLength: 4096 } });
    expect(p.percent).toBeNull();
    expect(p.downloaded).toBe(4096);
  });

  it("formats byte sizes", () => {
    expect(formatBytes(512)).toBe("512 B");
    expect(formatBytes(2048)).toBe("2 KB");
    expect(formatBytes(2.5 * 1024 * 1024)).toBe("2.5 MB");
  });
});

describe("release notes + version formatting", () => {
  it("strips markdown and clamps long notes", () => {
    const text = summarizeNotes("## 0.1.5\n\n- **In-app updates** with `progress`\n- [Docs](https://x.y)");
    expect(text).toBe("0.1.5\n• In-app updates with progress\n• Docs");
    expect(summarizeNotes("x".repeat(500), 50).length).toBe(50);
    expect(summarizeNotes(undefined)).toBe("");
  });

  it("normalizes leading v", () => {
    expect(normalizeVersion("v0.1.5")).toBe("0.1.5");
    expect(normalizeVersion(" 0.1.5 ")).toBe("0.1.5");
  });
});

describe("version comparison for updater", () => {
  it("treats equal versions (with or without v) as not newer", () => {
    expect(compareVersions("0.1.21", "0.1.21")).toBe(0);
    expect(compareVersions("v0.1.21", "0.1.21")).toBe(0);
    expect(isRemoteNewer("0.1.21", "0.1.21")).toBe(false);
    expect(isRemoteNewer("v0.1.21", "0.1.21")).toBe(false);
    expect(shouldOfferUpdate("0.1.21", ["0.1.21"])).toBe(false);
    expect(shouldOfferUpdate("v0.1.21", ["0.1.21", "0.1.21"])).toBe(false);
  });

  it("offers only when remote is strictly newer than every installed candidate", () => {
    expect(isRemoteNewer("0.1.22", "0.1.21")).toBe(true);
    expect(isRemoteNewer("0.1.21", "0.1.22")).toBe(false);
    expect(shouldOfferUpdate("0.1.22", ["0.1.21"])).toBe(true);
    expect(shouldOfferUpdate("0.1.21", ["0.1.20", "0.1.21"])).toBe(false);
    expect(shouldOfferUpdate("0.1.22", ["0.1.21", "0.1.20"])).toBe(true);
  });

  it("does not offer when remote is older or unparseable", () => {
    expect(shouldOfferUpdate("0.1.20", ["0.1.21"])).toBe(false);
    expect(shouldOfferUpdate("", ["0.1.21"])).toBe(false);
    expect(shouldOfferUpdate("0.1.22", [])).toBe(false);
    expect(shouldOfferUpdate("not-a-version", ["0.1.21"])).toBe(false);
  });

  it("orders prerelease below the matching release", () => {
    expect(compareVersions("0.1.22-beta", "0.1.22")).toBe(-1);
    expect(isRemoteNewer("0.1.22", "0.1.22-beta")).toBe(true);
    expect(shouldOfferUpdate("0.1.22-beta", ["0.1.22"])).toBe(false);
  });
});

describe("update notice visibility", () => {
  const base = { version: "0.1.5", dismissedVersion: null, userInitiated: false };

  it("shows available / ready, hides idle and checking", () => {
    expect(isNoticeVisible({ ...base, phase: "available" })).toBe(true);
    expect(isNoticeVisible({ ...base, phase: "ready" })).toBe(true);
    expect(isNoticeVisible({ ...base, phase: "idle" })).toBe(false);
    expect(isNoticeVisible({ ...base, phase: "checking" })).toBe(false);
  });

  it("Later hides the card for that version only", () => {
    expect(isNoticeVisible({ ...base, phase: "available", dismissedVersion: "0.1.5" })).toBe(false);
    expect(isNoticeVisible({ ...base, phase: "available", dismissedVersion: "0.1.4" })).toBe(true);
  });

  it("never hides active download / install progress", () => {
    expect(isNoticeVisible({ ...base, phase: "downloading", dismissedVersion: "0.1.5" })).toBe(true);
    expect(isNoticeVisible({ ...base, phase: "installing", dismissedVersion: "0.1.5" })).toBe(true);
  });

  it("never pops an error from a silent background check", () => {
    expect(isNoticeVisible({ ...base, version: "", phase: "error", userInitiated: false })).toBe(false);
    expect(isNoticeVisible({ ...base, phase: "error", userInitiated: true })).toBe(true);
  });
});

describe("last check status", () => {
  it("maps phases and results to i18n keys", () => {
    expect(describeLastCheck(null, "idle").key).toBe("update.statusNever");
    expect(describeLastCheck(null, "checking").key).toBe("update.statusChecking");
    expect(describeLastCheck({ at: 1, result: "upToDate" }, "idle").key).toBe("update.statusUpToDate");
    expect(describeLastCheck({ at: 1, result: "error" }, "idle").key).toBe("update.statusFailed");
    expect(describeLastCheck({ at: 1, result: "available", version: "v0.1.6" }, "available")).toEqual({
      key: "update.statusAvailable",
      params: { version: "0.1.6" },
    });
    expect(describeLastCheck({ at: 1, result: "upToDate" }, "ready").key).toBe("update.statusReady");
  });

  it("every status key exists in all locales", () => {
    const keys = [
      "update.statusNever",
      "update.statusChecking",
      "update.statusUpToDate",
      "update.statusAvailable",
      "update.statusDownloading",
      "update.statusReady",
      "update.statusInstalling",
      "update.statusFailed",
    ];
    for (const messages of [en, zh, fr]) {
      for (const key of keys) {
        expect(typeof lookup(messages, key)).toBe("string");
      }
    }
  });
});

describe("locale parity", () => {
  it("EN, zh-CN, and FR have identical key sets", () => {
    for (const messages of [zh, fr]) {
      expect(flatten(messages).sort()).toEqual(flatten(en).sort());
    }
  });

  it("all locales use the same interpolation placeholders", () => {
    for (const messages of [zh, fr]) {
      for (const key of flatten(en)) {
        expect(placeholders(lookup(messages, key)), key).toEqual(placeholders(lookup(en, key)));
      }
    }
  });

  it("has no raw braces that vue-i18n would fail to compile", () => {
    for (const messages of [en, zh, fr]) {
      for (const key of flatten(messages)) {
        const stripped = lookup(messages, key).replace(/\{(\w+|'[^']*')\}/g, "");
        expect(stripped, key).not.toMatch(/[{}]/);
      }
    }
  });

  it("restart copy says only the app restarts, not the computer", () => {
    expect(en.update.restart).toBe("Restart AndVPN");
    expect(en.update.readyHint).toMatch(/not your computer/i);
    expect(zh.update.readyHint).toContain("不会重启电脑");
  });
});

describe("connect button styling", () => {
  const css = readFileSync(new URL("../styles.css", import.meta.url), "utf8");

  it("never uses the wait cursor and mutes the disabled state", () => {
    expect(css).not.toMatch(/cursor:\s*wait/);
    expect(css).toMatch(/\.connect-btn:disabled\s*\{[^}]*cursor:\s*not-allowed/);
    expect(css).toMatch(/\.connect-btn\.busy:disabled\s*\{[^}]*cursor:\s*progress/);
  });
});
