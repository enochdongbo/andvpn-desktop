import { IS_STORE } from "./edition";
import { computed, ref } from "vue";
import { APP_VERSION } from "../version";
import {
  EMPTY_PROGRESS,
  autoUpdateEnabled,
  isNoticeVisible,
  normalizeVersion,
  reduceDownloadEvent,
  shouldOfferUpdate,
  summarizeNotes,
  type DownloadProgress,
  type LastCheck,
  type UpdatePhase,
} from "./updateState";

/** Minimal slice of `Update` from @tauri-apps/plugin-updater we depend on. */
interface PendingUpdate {
  version: string;
  /** Version the plugin believes is installed (may diverge from UI `APP_VERSION`). */
  currentVersion?: string;
  body?: string;
  download: (onEvent?: (event: never) => void) => Promise<void>;
  install: () => Promise<void>;
  close: () => Promise<void>;
}

const isTauri = () =>
  typeof window !== "undefined" &&
  ("__TAURI_INTERNALS__" in window || "__TAURI__" in window);

/** Delay before the silent startup check so first paint / status polling win. */
export const STARTUP_CHECK_DELAY_MS = 6_000;
/** Background re-check while the app stays open (Connect / Profiles / etc.). */
export const PERIODIC_CHECK_INTERVAL_MS = 3 * 60 * 60 * 1000; // 3 hours
/** Ignore rapid visibility/focus flaps when deciding to re-check on resume. */
export const RESUME_CHECK_MIN_GAP_MS = 15 * 60 * 1000; // 15 minutes
const CHECK_TIMEOUT_MS = 15_000;

export interface UpdaterOptions {
  /** True while a VPN tunnel is up or coming up. */
  isTunnelActive: () => boolean;
  /** Cleanly tear down the tunnel; resolves once disconnected. */
  disconnectTunnel: () => Promise<void>;
}

/**
 * In-app updater state machine.
 *
 *   idle → checking → (idle | available | error)
 *   available → downloading → ready → installing → (app relaunches)
 *
 * The package is downloaded with progress first and only *installed* when the user
 * confirms "Restart AndVPN" — on Windows installing exits the app, so we never do it
 * unprompted, and we disconnect any live tunnel right before.
 */
export function useUpdater(options: UpdaterOptions) {
  const phase = ref<UpdatePhase>("idle");
  const version = ref("");
  const notes = ref("");
  const progress = ref<DownloadProgress>(EMPTY_PROGRESS);
  const lastCheck = ref<LastCheck | null>(null);
  const dismissedVersion = ref<string | null>(null);
  /** Failure caused by a user action (manual check, download, install). */
  const userInitiatedError = ref(false);
  const errorDetail = ref("");

  let pending: PendingUpdate | null = null;
  let checking = false;

  const noticeVisible = computed(() =>
    isNoticeVisible({
      phase: phase.value,
      version: version.value,
      dismissedVersion: dismissedVersion.value,
      userInitiated: userInitiatedError.value,
    }),
  );

  const tunnelActive = computed(() => {
    // Re-evaluated whenever phase changes (notice re-renders), cheap callback.
    void phase.value;
    return options.isTunnelActive();
  });

  async function releasePending() {
    const old = pending;
    pending = null;
    try {
      await old?.close();
    } catch {
      /* resource already gone */
    }
  }

  /**
   * Ask the release feed for a newer version.
   * `manual` checks surface failures; background checks stay silent.
   */
  async function checkNow(manual = false): Promise<void> {
    // The App Store installs updates itself.
    if (IS_STORE) return;
    if (checking || phase.value === "downloading" || phase.value === "installing") return;
    if (phase.value === "ready") return;
    if (!isTauri()) {
      lastCheck.value = { at: Date.now(), result: "upToDate" };
      return;
    }
    checking = true;
    if (manual) {
      dismissedVersion.value = null;
      userInitiatedError.value = false;
      errorDetail.value = "";
      phase.value = "checking";
    }
    try {
      const { check } = await import("@tauri-apps/plugin-updater");
      const update = (await check({ timeout: CHECK_TIMEOUT_MS })) as PendingUpdate | null;
      const markUpToDate = async () => {
        await releasePending();
        version.value = "";
        notes.value = "";
        phase.value = "idle";
        lastCheck.value = { at: Date.now(), result: "upToDate" };
      };
      if (!update) {
        await markUpToDate();
        return;
      }
      const remote = normalizeVersion(update.version);
      // Belt-and-suspenders: Tauri should already filter equals, but Mac installs have
      // shown "Update available" for the same build the UI reports. Compare against both
      // the baked UI version and the plugin's currentVersion; only newer → offer install.
      if (!shouldOfferUpdate(remote, [APP_VERSION, update.currentVersion ?? ""])) {
        await markUpToDate();
        return;
      }
      await releasePending();
      pending = update;
      version.value = remote;
      notes.value = summarizeNotes(update.body);
      phase.value = "available";
      lastCheck.value = { at: Date.now(), result: "available", version: remote };
      // Fetched now, applied when the person presses Restart.
      if (autoUpdateEnabled()) void downloadUpdate(true);
    } catch (err) {
      lastCheck.value = { at: Date.now(), result: "error" };
      if (manual) {
        const raw = err instanceof Error ? err.message : String(err);
        // Empty Latest (assets not published yet) surfaces as missing/invalid JSON.
        errorDetail.value = /valid release JSON|latest\.json|404|Not Found/i.test(raw)
          ? "Update feed is still publishing installers for the latest tag. Try again in a few minutes."
          : raw;
        userInitiatedError.value = true;
        phase.value = "error";
      } else {
        phase.value = "idle";
      }
    } finally {
      checking = false;
    }
  }

  /**
   * Silent discovery while using the app — does **not** replace Settings → Check for updates.
   * - One delayed check after launch (marquee appears without visiting Settings)
   * - Periodic re-check every few hours
   * - Re-check when the window becomes visible again (resume), throttled
   * Failures stay silent; same-version guard is shared with the manual path.
   */
  function scheduleBackgroundChecks(): () => void {
    const timers: number[] = [];
    timers.push(window.setTimeout(() => void checkNow(false), STARTUP_CHECK_DELAY_MS));
    timers.push(
      window.setInterval(() => void checkNow(false), PERIODIC_CHECK_INTERVAL_MS),
    );

    const onVisibility = () => {
      if (document.visibilityState !== "visible") return;
      const lastAt = lastCheck.value?.at ?? 0;
      if (Date.now() - lastAt < RESUME_CHECK_MIN_GAP_MS) return;
      void checkNow(false);
    };
    document.addEventListener("visibilitychange", onVisibility);

    return () => {
      for (const id of timers) {
        window.clearTimeout(id);
        window.clearInterval(id);
      }
      document.removeEventListener("visibilitychange", onVisibility);
    };
  }

  /** @deprecated Use scheduleBackgroundChecks — kept as alias for older call sites. */
  function scheduleStartupCheck(): () => void {
    return scheduleBackgroundChecks();
  }

  /** "Update now": download with real progress, then wait for the restart prompt. */
  async function downloadUpdate(quiet = false): Promise<void> {
    if (!pending || phase.value === "downloading") return;
    userInitiatedError.value = false;
    errorDetail.value = "";
    progress.value = EMPTY_PROGRESS;
    phase.value = "downloading";
    try {
      await pending.download((event) => {
        progress.value = reduceDownloadEvent(progress.value, event as never);
      });
      progress.value = { ...progress.value, percent: 100 };
      phase.value = "ready";
    } catch (err) {
      // A download nobody asked for fails quietly and stays on offer.
      if (quiet) {
        phase.value = "available";
        return;
      }
      errorDetail.value = err instanceof Error ? err.message : String(err);
      userInitiatedError.value = true;
      phase.value = "error";
    }
  }

  /** "Restart AndVPN": disconnect any tunnel, install, relaunch the app (not the PC). */
  async function restartApp(): Promise<void> {
    if (!pending || phase.value === "installing") return;
    phase.value = "installing";
    try {
      if (options.isTunnelActive()) {
        await options.disconnectTunnel();
      }
      await pending.install();
      // Windows exits the app inside install(); other platforms need an explicit relaunch.
      const { relaunch } = await import("@tauri-apps/plugin-process");
      await relaunch();
    } catch (err) {
      errorDetail.value = err instanceof Error ? err.message : String(err);
      userInitiatedError.value = true;
      phase.value = "error";
    }
  }

  /** "Later" on the card: hide it for this session without nagging. */
  function dismiss(): void {
    dismissedVersion.value = version.value;
  }

  /** Reopen the card (Settings → "Restart to update" / "Update now"). */
  function reopen(): void {
    dismissedVersion.value = null;
  }

  /** Retry after an error: re-check (or retry the staged download). */
  async function retry(): Promise<void> {
    userInitiatedError.value = false;
    errorDetail.value = "";
    if (pending) {
      phase.value = "available";
      await downloadUpdate();
      return;
    }
    phase.value = "idle";
    await checkNow(true);
  }

  return {
    phase,
    version,
    notes,
    progress,
    lastCheck,
    errorDetail,
    noticeVisible,
    tunnelActive,
    checkNow,
    scheduleBackgroundChecks,
    scheduleStartupCheck,
    downloadUpdate,
    restartApp,
    dismiss,
    reopen,
    retry,
  };
}

export type Updater = ReturnType<typeof useUpdater>;
