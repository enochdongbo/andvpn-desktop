/**
 * Pure state + formatting helpers for the in-app updater. No Tauri imports here so
 * everything stays unit-testable (see updateState.test.ts).
 */

export type UpdatePhase =
  | "idle"
  | "checking"
  | "available"
  | "downloading"
  | "ready"
  | "installing"
  | "error";

export type LastCheckResult = "upToDate" | "available" | "error";

export interface LastCheck {
  /** Epoch ms of the last completed check. */
  at: number;
  result: LastCheckResult;
  /** Version offered by the server when `result === "available"`. */
  version?: string;
}

/** Phases that surface the floating update card (unless the user said "Later"). */
const NOTICE_PHASES: ReadonlySet<UpdatePhase> = new Set([
  "available",
  "downloading",
  "ready",
  "installing",
  "error",
]);

export interface NoticeVisibilityInput {
  phase: UpdatePhase;
  /** Version the card refers to ("" when unknown). */
  version: string;
  /** Version the user dismissed with "Later" this session. */
  dismissedVersion: string | null;
  /** True when the failure came from a user-initiated action (download / manual check). */
  userInitiated: boolean;
}

/**
 * Whether the floating card should be on screen.
 *
 * - Background (startup) failures never show a card.
 * - "Later" hides the card for that version until the user checks manually again.
 * - Once a download is running / staged the card always shows, so progress is never hidden.
 */
export function isNoticeVisible(input: NoticeVisibilityInput): boolean {
  const { phase, version, dismissedVersion, userInitiated } = input;
  if (!NOTICE_PHASES.has(phase)) return false;
  if (phase === "error") return userInitiated && dismissedVersion !== version;
  if (phase === "downloading" || phase === "installing") return true;
  return dismissedVersion === null || dismissedVersion !== version;
}

/** Shape of the tauri-plugin-updater download events we care about. */
export type DownloadEventLike =
  | { event: "Started"; data: { contentLength?: number | null } }
  | { event: "Progress"; data: { chunkLength: number } }
  | { event: "Finished" };

export interface DownloadProgress {
  downloaded: number;
  total: number | null;
  /** 0-100, or null when the server did not send a content length. */
  percent: number | null;
}

export const EMPTY_PROGRESS: DownloadProgress = { downloaded: 0, total: null, percent: null };

export function percentOf(downloaded: number, total: number | null): number | null {
  if (!total || total <= 0) return null;
  return Math.min(100, Math.max(0, Math.floor((downloaded / total) * 100)));
}

/** Fold one updater download event into the running progress. */
export function reduceDownloadEvent(
  prev: DownloadProgress,
  event: DownloadEventLike,
): DownloadProgress {
  switch (event.event) {
    case "Started": {
      const total = event.data.contentLength ?? null;
      return { downloaded: 0, total, percent: total ? 0 : null };
    }
    case "Progress": {
      const downloaded = prev.downloaded + event.data.chunkLength;
      return { downloaded, total: prev.total, percent: percentOf(downloaded, prev.total) };
    }
    case "Finished":
      return { ...prev, percent: 100 };
  }
}

/** "12.3 MB" / "840 KB" for download progress copy. */
export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes < 0) return "0 B";
  if (bytes < 1024) return `${Math.round(bytes)} B`;
  if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

/**
 * Turn markdown-ish release notes into a short plain-text summary for the card.
 * Takes the first few meaningful lines, strips markdown decoration and clamps length.
 */
export function summarizeNotes(body: string | undefined | null, maxChars = 220): string {
  if (!body) return "";
  const lines = body
    .split(/\r?\n/)
    .map((line) =>
      line
        .replace(/^#{1,6}\s+/, "")
        .replace(/^\s*[-*+]\s+/, "• ")
        .replace(/\*\*(.+?)\*\*/g, "$1")
        .replace(/`([^`]+)`/g, "$1")
        .replace(/\[([^\]]+)\]\([^)]*\)/g, "$1")
        .trim(),
    )
    .filter((line) => line.length > 0);
  const text = lines.slice(0, 4).join("\n");
  if (text.length <= maxChars) return text;
  return `${text.slice(0, maxChars - 1).trimEnd()}…`;
}

/** Strip a leading "v" so "v0.1.5" and "0.1.5" compare / render the same. */
export function normalizeVersion(version: string): string {
  return version.trim().replace(/^v/i, "");
}

/** Which i18n key describes the last check (and its params) for Settings. */
export function describeLastCheck(
  last: LastCheck | null,
  phase: UpdatePhase,
): { key: string; params: Record<string, string> } {
  if (phase === "checking") return { key: "update.statusChecking", params: {} };
  if (phase === "downloading") return { key: "update.statusDownloading", params: {} };
  if (phase === "ready") return { key: "update.statusReady", params: {} };
  if (phase === "installing") return { key: "update.statusInstalling", params: {} };
  if (!last) return { key: "update.statusNever", params: {} };
  if (last.result === "available" && last.version) {
    return { key: "update.statusAvailable", params: { version: normalizeVersion(last.version) } };
  }
  return {
    key: last.result === "error" ? "update.statusFailed" : "update.statusUpToDate",
    params: {},
  };
}

/** Locale-aware "Dec 4, 2026, 1:33 AM" style stamp for the last check. */
export function formatCheckTime(at: number, localeTag: string): string {
  return new Intl.DateTimeFormat(localeTag, { dateStyle: "medium", timeStyle: "short" }).format(
    new Date(at),
  );
}
