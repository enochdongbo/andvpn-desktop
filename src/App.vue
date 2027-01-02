<script setup lang="ts">
import { computed, onMounted, onUnmounted, reactive, ref, watch } from "vue";
import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useI18n } from "vue-i18n";
import AddProfileSheet from "./components/AddProfileSheet.vue";
import ConfirmSheet from "./components/ConfirmSheet.vue";
import ConnectView from "./components/ConnectView.vue";
import ProfilesView from "./components/ProfilesView.vue";
import ProtocolPicker from "./components/ProtocolPicker.vue";
import QrScanner from "./components/QrScanner.vue";
import ServersView from "./components/ServersView.vue";
import SettingsView from "./components/SettingsView.vue";
import { protoLabel } from "./types/andvpn";
import { hiddenProtocols } from "./services/offered";
import DataNotice from "./components/DataNotice.vue";
import { connectWithFallback, loadAutomatic, saveAutomatic } from "./services/autoConnect";
import { IS_STORE } from "./services/edition";
import InstallPermissionSheet from "./components/InstallPermissionSheet.vue";
import ImportFormatSheet from "./components/ImportFormatSheet.vue";
import UpdateMarquee from "./components/UpdateMarquee.vue";
import UpdateNotice from "./components/UpdateNotice.vue";
import { isManifestV2, parseAndVpnJson, protocolConfigBlob } from "./services/configParse";
import {
  applyNetworkSettingsToV2RayConfig,
  loadNetworkSettings,
  speedTestEndpointHost,
  type NetworkSettings,
} from "./services/networkSettings";
import {
  activeProfile,
  configuredProtocols,
  EMPTY_PROFILES,
  profileProbeTarget,
} from "./services/profiles";
import type { PingUi } from "./components/ProfilesView.vue";
import { fallbackImportChoices, nativeAndVpnFile, type ImportFormatChoice } from "./services/importPolicy";
import { useUpdater } from "./services/updater";
import * as vpnApi from "./services/vpnApi";
import { shownName } from "./services/profileNames";
import type {
  AndVpnConfig,
  AndVpnServerInfo,
  OpenFilePayload,
  ProfilesState,
  ProtocolCapability,
  VpnStatusSnapshot,
} from "./types/andvpn";
import { ALL_PROTOCOL_IDS, PRIVACY_POLICY_URL } from "./types/andvpn";
import { APP_VERSION } from "./version";

type Tab = "connect" | "profiles" | "servers" | "settings";

/** Pre-0.1.4 single-profile storage; migrated into the profile store once. */
const LEGACY_STORAGE_KEY = "andvpn.importedConfig";
/** First-run Continue anyway sheet for interim unsigned installs. */
const INSTALL_ALLOW_KEY = "andvpn.installAllow.dismissed";

const { t, locale } = useI18n();
watch(
  locale,
  () => {
    void vpnApi.setTrayLabels({
      show: t("tray.show"),
      connect: t("tray.connect"),
      disconnect: t("tray.disconnect"),
      quit: t("tray.quit"),
    });
  },
  { immediate: true },
);
const tab = ref<Tab>("connect");
const installAllowOpen = ref(false);
const installAllowBusy = ref(false);
const installAllowPlatform = ref("other");
const installAllowSettingsUrl = ref<string | null>(null);
const status = ref<VpnStatusSnapshot>({
  state: "disconnected",
  message: "",
  stub: true,
});
const demoServers = ref<AndVpnServerInfo[]>([]);
const capabilities = ref<ProtocolCapability[]>([]);
const selectedServerId = ref<string | null>(null);
const selectedProtocol = ref("V2RAY");
const windowPinned = ref(false);
const windowPinError = ref<string | null>(null);
const canPinWindow = isTauri();
const profilesState = ref<ProfilesState>(EMPTY_PROFILES);
const importError = ref<string | null>(null);
const protocolPickerOpen = ref(false);
const automatic = ref(loadAutomatic());
const pending = ref<{ kind: "switch" | "remove"; id: string; name: string } | null>(null);
const now = ref(Date.now());
const profilePings = reactive<Record<string, PingUi>>({});
const pingingAll = ref(false);
let tick: number | undefined;
let statusPollInFlight = false;
let connectSeq = 0;
let stopStartupCheck: (() => void) | undefined;
let unlistenOpenFile: (() => void) | undefined;
let unlistenOpenFileError: (() => void) | undefined;
let unlistenDragDrop: (() => void) | undefined;
const fallbackImport = ref<{ raw: string; fileName: string; choices: ImportFormatChoice[] } | null>(null);

const busy = computed(
  () => status.value.state === "connecting" || status.value.state === "disconnecting",
);
const tunnelUp = computed(
  () => status.value.state === "connected" || status.value.state === "connecting",
);

/** Quick-action sheets opened from the Connect header (+ and QR buttons). */
const sheet = ref<"none" | "add" | "qr">("none");
const networkSettings = ref<NetworkSettings>(loadNetworkSettings());

watch(tab, (next) => {
  if (next === "connect" || next === "settings") {
    networkSettings.value = loadNetworkSettings();
  }
});

const fullConfig = computed<AndVpnConfig | null>(() => activeProfile(profilesState.value));

const servers = computed(() => {
  if (fullConfig.value?.servers?.length) return fullConfig.value.servers;
  return demoServers.value;
});

const selectedServer = computed(
  () =>
    servers.value.find((s) => s.id === selectedServerId.value) ??
    servers.value.find((s) => s.isCurrent) ??
    servers.value[0] ??
    null,
);

const profileName = computed(() => {
  const cfg = fullConfig.value;
  return cfg ? shownName(cfg, profilesState.value.profiles) : null;
});

/** Any protocol with a config blob can attempt connect; backend returns honest errors if not ready. */
const canConnect = computed(() => {
  const cfg = fullConfig.value;
  if (!cfg) return false;
  return Boolean(protocolConfigBlob(cfg, selectedProtocol.value));
});

const selectedCapability = computed(() =>
  capabilities.value.find(
    (c) => c.id.toUpperCase() === selectedProtocol.value.toUpperCase(),
  ),
);

const hiddenIds = computed(() =>
  hiddenProtocols(fullConfig.value?.connection?.fetchUrl),
);

const configuredProtocolIds = computed(() =>
  fullConfig.value
    ? configuredProtocols(fullConfig.value).filter(
        (id) => !hiddenIds.value.includes(id.toUpperCase()),
      )
    : [],
);

const duration = computed(() => {
  const since = status.value.connectedSinceMs;
  if (!since || status.value.state !== "connected") return null;
  const total = Math.max(0, Math.floor((now.value - since) / 1000));
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  return [h, m, s].map((n) => String(n).padStart(2, "0")).join(":");
});

const confirmCopy = computed(() => {
  const p = pending.value;
  if (!p) return { title: "", body: "", confirm: "", danger: false };
  if (p.kind === "switch") {
    return {
      title: t("profiles.switchTitle"),
      body: t("profiles.switchBody", { name: p.name }),
      confirm: t("profiles.switchConfirm"),
      danger: false,
    };
  }
  const connectedActive = tunnelUp.value && p.id === profilesState.value.activeId;
  return {
    title: t("profiles.removeTitle"),
    body: t(connectedActive ? "profiles.removeBodyConnected" : "profiles.removeBody", {
      name: p.name,
    }),
    confirm: t("profiles.removeConfirm"),
    danger: true,
  };
});

/** Reset protocol + server choice to what the active profile offers. */
function syncSelectionToActive() {
  const cfg = fullConfig.value;
  if (!cfg) {
    selectedServerId.value = null;
    return;
  }
  selectedServerId.value =
    cfg.servers?.find((s) => s.isCurrent)?.id ?? cfg.servers?.[0]?.id ?? null;
  const hidden = hiddenProtocols(cfg.connection?.fetchUrl);
  const configured = configuredProtocols(cfg).filter((id) => !hidden.includes(id));
  // Prefer V2Ray when the profile includes it — works on filtered Wi‑Fi without
  // admin tools; OpenVPN/WireGuard remain one click away in the protocol picker.
  const preferred = cfg.activeProtocol?.toUpperCase();
  if (configured.includes("V2RAY")) {
    selectedProtocol.value = "V2RAY";
  } else if (preferred && configured.includes(preferred)) {
    selectedProtocol.value = preferred;
  } else if (configured[0]) {
    selectedProtocol.value = configured[0];
  } else if (cfg.protocols[0]) {
    selectedProtocol.value = cfg.protocols[0].protocol.toUpperCase();
  }
}

function applyProfiles(next: ProfilesState, forceSync = false) {
  const changed = next.activeId !== profilesState.value.activeId;
  profilesState.value = next;
  if (changed || forceSync) syncSelectionToActive();
}

async function refreshProfiles(forceSync = false) {
  applyProfiles(await vpnApi.getProfiles(), forceSync);
}

async function onImportText(raw: string, fileName?: string) {
  if (fileName && !nativeAndVpnFile(fileName)) {
    const choices = fallbackImportChoices(fileName);
    if (choices.length > 0) {
      fallbackImport.value = { raw, fileName, choices };
      return;
    }
  }
  await onImportTextConfirmed(raw, fileName);
}

async function onImportTextConfirmed(raw: string, fileName?: string, formatHint?: string) {
  importError.value = null;
  try {
    const result = await vpnApi.importConfig(raw, fileName, formatHint);
    if (!result.ok) {
      importError.value = result.message;
      return;
    }
    await refreshProfiles(true);
    tab.value = "connect";
  } catch (err) {
    importError.value = err instanceof Error ? err.message : String(err);
  }
}

function openAddSheet() {
  importError.value = null;
  sheet.value = "add";
}

async function confirmFallbackImport(format: string) {
  const pending = fallbackImport.value;
  fallbackImport.value = null;
  if (!pending) return;
  await onImportTextConfirmed(pending.raw, pending.fileName, format);
}

function openQrSheet() {
  importError.value = null;
  sheet.value = "qr";
}

/** Import from a quick-action sheet; stay open (showing the error) if it fails. */
async function onQuickImport(raw: string, fileName?: string) {
  await onImportText(raw, fileName);
  sheet.value = importError.value === null ? "none" : "add";
}

async function onOpenedFile(file: OpenFilePayload) {
  tab.value = "profiles";
  await onImportText(file.raw, file.name);
}

async function disconnectNow() {
  connectSeq += 1;
  status.value = {
    ...status.value,
    state: "disconnecting",
    message: "Disconnecting…",
  };
  const result = await vpnApi.disconnect();
  status.value = result.status;
}

function profileNameOf(id: string): string {
  const cfg = profilesState.value.profiles.find((p) => p.deviceId === id);
  return cfg ? shownName(cfg, profilesState.value.profiles) : id;
}

async function runSwitch(id: string) {
  const res = await vpnApi.selectProfileById(id);
  applyProfiles(res.state);
  if (!res.ok) importError.value = res.message || t("profiles.switchFailed");
}

function requestSwitch(id: string) {
  if (id === profilesState.value.activeId) {
    tab.value = "connect";
    return;
  }
  importError.value = null;
  if (tunnelUp.value || busy.value) {
    pending.value = { kind: "switch", id, name: profileNameOf(id) };
    return;
  }
  void runSwitch(id).then(() => {
    tab.value = "connect";
  });
}

function requestRemove(id: string) {
  importError.value = null;
  pending.value = { kind: "remove", id, name: profileNameOf(id) };
}

async function runRename(id: string, name: string) {
  importError.value = null;
  if (tunnelUp.value && id === profilesState.value.activeId) {
    importError.value = t("profiles.renameBlocked");
    return;
  }
  const res = await vpnApi.renameProfileById(id, name);
  applyProfiles(res.state);
  if (!res.ok) importError.value = res.message || t("profiles.renameFailed");
}

async function runProfilePing(id: string) {
  const cfg = profilesState.value.profiles.find((p) => p.deviceId === id);
  if (!cfg) return;
  profilePings[id] = { status: "loading" };
  const net = loadNetworkSettings();
  const timeoutMs = Math.round((net.speedTest.timeoutSec || 3) * 1000);
  const method = net.speedTest.method;
  const connectedActive = tunnelUp.value && id === profilesState.value.activeId;

  // Connected + connection/http/icmp: HTTP to speed-test host (traffic flow).
  // ICMP has no desktop socket API here — use HTTP, never fake success.
  // Otherwise (or method=tcp): TCP handshake to the profile node.
  let result: vpnApi.PingResult;
  if (connectedActive && method !== "tcp") {
    const host = speedTestEndpointHost(net.speedTest.endpointKey);
    result = await vpnApi.pingTarget({ method: "http", target: host, timeoutMs });
  } else {
    const probe = profileProbeTarget(cfg);
    if (!probe) {
      profilePings[id] = { status: "fail", message: t("common.noEndpoint") };
      return;
    }
    result = await vpnApi.pingTarget({
      method: "tcp",
      target: probe.host,
      port: probe.port,
      timeoutMs,
    });
  }

  profilePings[id] =
    result.ok && result.latencyMs != null
      ? { status: "ok", ms: result.latencyMs }
      : { status: "fail", message: result.message || t("profiles.pingFail") };
}

async function runPingAll() {
  if (pingingAll.value) return;
  pingingAll.value = true;
  try {
    const ids = profilesState.value.profiles.map((p) => p.deviceId);
    const net = loadNetworkSettings();
    const concurrent = Math.max(1, Math.min(15, net.speedTest.concurrent || 5));
    for (let i = 0; i < ids.length; i += concurrent) {
      const batch = ids.slice(i, i + concurrent);
      await Promise.all(batch.map((id) => runProfilePing(id)));
    }
  } finally {
    pingingAll.value = false;
  }
}

async function confirmPending() {
  const p = pending.value;
  if (!p) return;
  pending.value = null;
  const touchesTunnel =
    (tunnelUp.value || busy.value) &&
    (p.kind === "switch" || p.id === profilesState.value.activeId);
  if (touchesTunnel) await disconnectNow();
  if (p.kind === "switch") {
    await runSwitch(p.id);
    tab.value = "connect";
    return;
  }
  const res = await vpnApi.removeProfileById(p.id);
  applyProfiles(res.state);
  if (!res.ok) importError.value = res.message;
}

async function refresh() {
  status.value = await vpnApi.getStatus();
  demoServers.value = await vpnApi.listServers();
  const protoRes = await vpnApi.listProtocols();
  capabilities.value =
    protoRes.protocols.length > 0
      ? protoRes.protocols
      : ALL_PROTOCOL_IDS.map((id) => ({
          id,
          displayName: id,
          readiness: "ready",
          helper: "",
          configShape: "",
          systemEngine: "",
        }));
  if (!selectedServerId.value && servers.value.length) {
    selectedServerId.value =
      servers.value.find((s) => s.isCurrent)?.id ?? servers.value[0].id;
  }
}

async function toggleConnect() {
  if (status.value.state === "connected" || status.value.state === "connecting") {
    await disconnectNow();
    return;
  }

  const cfg = fullConfig.value;
  const blob = cfg ? protocolConfigBlob(cfg, selectedProtocol.value) : null;
  if (!blob) {
    status.value = {
      state: "failed",
      message: t("connect.needConfig"),
      stub: true,
    };
    tab.value = "profiles";
    return;
  }

  networkSettings.value = loadNetworkSettings();
  const attempt = ++connectSeq;
  const first = selectedProtocol.value;
  const { protocol, result } = await connectWithFallback({
    first,
    others: configuredProtocolIds.value,
    automatic: automatic.value,
    stopped: () => attempt !== connectSeq,
    connect: (id) => connectProtocol(id),
  });
  // Ignore stale results if the user clicked Disconnect while Connecting.
  if (attempt !== connectSeq) return;
  let msg = vpnApi.sanitizeConnectMessage(result.status.message ?? result.message, t);
  if (result.ok && protocol !== first.toUpperCase()) {
    msg = t("connect.switched", { name: protoLabel(protocol) });
  }
  status.value = { ...result.status, message: msg };
}

/** One attempt with one protocol of the active profile. */
async function connectProtocol(id: string) {
  const cfg = fullConfig.value;
  const blob = cfg ? protocolConfigBlob(cfg, id) : null;
  const server = selectedServer.value;
  const protoEntry = cfg?.protocols.find(
    (p) => p.protocol.toUpperCase() === id.toUpperCase(),
  );
  selectedProtocol.value = id.toUpperCase();
  status.value = {
    state: "connecting",
    protocol: id,
    message: t("common.connectingVia", { protocol: protoLabel(id) }),
    stub: true,
  };
  return vpnApi.connect({
    protocol: id,
    endpoint: protoEntry?.endpoint || server?.endpoint || "vs.andgroupco.com",
    port: protoEntry?.port || 51820,
    deviceId: cfg?.deviceId ?? null,
    deviceToken: cfg?.connection?.fetchToken ?? null,
    config:
      blob && id.toUpperCase() === "V2RAY"
        ? applyNetworkSettingsToV2RayConfig(blob, networkSettings.value)
        : blob,
  });
}

function selectServer(id: string) {
  selectedServerId.value = id;
  const server = servers.value.find((s) => s.id === id);
  if (server?.protocols?.length) {
    const available = server.protocols
      .map((p) => p.toUpperCase())
      .filter((p) => configuredProtocolIds.value.includes(p));
    const preferred =
      available.find((p) => p === "V2RAY") ??
      available[0] ??
      server.protocols[0]?.toUpperCase();
    if (preferred) selectedProtocol.value = preferred;
  }
  tab.value = "connect";
}

function selectProtocol(id: string) {
  // Naming a protocol means that one and no other.
  automatic.value = id === "AUTO";
  saveAutomatic(automatic.value);
  if (id !== "AUTO") selectedProtocol.value = id.toUpperCase();
  protocolPickerOpen.value = false;
}

async function switchToV2RayAndConnect() {
  if (busy.value || status.value.state === "connected") return;
  selectedProtocol.value = "V2RAY";
  await toggleConnect();
}

function openPrivacy() {
  void vpnApi.openExternal(PRIVACY_POLICY_URL);
}

async function toggleWindowPin() {
  if (!canPinWindow) return;
  const next = !windowPinned.value;
  try {
    await getCurrentWindow().setAlwaysOnTop(next);
    windowPinned.value = next;
    windowPinError.value = null;
  } catch (error) {
    console.error("Could not change window pin state", error);
    windowPinError.value = t("connect.pinError");
  }
}

/** One-time move of the old single `andvpn.importedConfig` into the profile store. */
async function migrateLegacyConfig() {
  const raw = localStorage.getItem(LEGACY_STORAGE_KEY);
  if (!raw) return;
  try {
    if (profilesState.value.profiles.length === 0) {
      const parsed = parseAndVpnJson(raw);
      if (!isManifestV2(parsed)) {
        const res = await vpnApi.addProfile(parsed);
        applyProfiles(res.state, true);
      }
    }
  } catch {
    /* unreadable legacy blob — drop it */
  }
  localStorage.removeItem(LEGACY_STORAGE_KEY);
}

/** In-app updater: silent startup check, progress card, app-only restart. */
const up = reactive(
  useUpdater({
    isTunnelActive: () => tunnelUp.value || busy.value,
    disconnectTunnel: disconnectNow,
  }),
);

function updateNowFromSettings() {
  up.reopen();
  void up.downloadUpdate();
}

async function runInstallAllowFlow() {
  if (IS_STORE) return;
  if (localStorage.getItem(INSTALL_ALLOW_KEY) === "1") return;
  try {
    installAllowBusy.value = true;
    const status = await vpnApi.prepareInstallPermission();
    installAllowPlatform.value = status.platform;
    installAllowSettingsUrl.value = status.settingsUrl;
    if (status.interim) {
      installAllowOpen.value = true;
    } else {
      localStorage.setItem(INSTALL_ALLOW_KEY, "1");
    }
  } catch {
    /* non-fatal — user can still use the app */
  } finally {
    installAllowBusy.value = false;
  }
}

async function continueInstallAllow() {
  installAllowBusy.value = true;
  try {
    await vpnApi.prepareInstallPermission();
  } catch {
    /* ignore */
  }
  localStorage.setItem(INSTALL_ALLOW_KEY, "1");
  installAllowOpen.value = false;
  installAllowBusy.value = false;
}

async function openInstallAllowSettings() {
  const url = installAllowSettingsUrl.value;
  if (!url) return;
  try {
    await vpnApi.openExternal(url);
  } catch {
    /* ignore */
  }
}

const marqueeVisible = computed(() => {
  const phase = up.phase;
  if (phase !== "available" && phase !== "downloading" && phase !== "ready") {
    return false;
  }
  return up.noticeVisible;
});

function onMarqueeOpen() {
  if (up.phase === "ready") {
    void up.restartApp();
    return;
  }
  if (up.phase === "available") {
    void up.downloadUpdate();
  }
}

onMounted(async () => {
  try {
    if (navigator.userAgent.includes("Mac")) {
      document.documentElement.dataset.platform = "macos";
    } else if (navigator.userAgent.includes("Windows")) {
      document.documentElement.dataset.platform = "windows";
    } else {
      document.documentElement.dataset.platform = "other";
    }
  } catch {
    /* ignore */
  }
  // Auto marquee discovery (launch + periodic + resume). Settings still has manual Check.
  stopStartupCheck = up.scheduleBackgroundChecks();
  unlistenOpenFile = await vpnApi.onOpenFile((file) => void onOpenedFile(file));
  unlistenOpenFileError = await vpnApi.onOpenFileError((message) => {
    importError.value = message;
    tab.value = "profiles";
  });
  if (isTauri()) {
    const { getCurrentWebview } = await import("@tauri-apps/api/webview");
    unlistenDragDrop = await getCurrentWebview().onDragDropEvent((event) => {
      if (event.payload.type !== "drop") return;
      const paths = event.payload.paths ?? [];
      if (paths.length !== 1) {
        importError.value = paths.length === 0
          ? "No file was dropped."
          : "Drop one VPN configuration file at a time.";
        tab.value = "profiles";
        return;
      }
      void vpnApi.readImportPath(paths[0]).then(onOpenedFile).catch((err) => {
        importError.value = err instanceof Error ? err.message : String(err);
        tab.value = "profiles";
      });
    });
  }
  await refreshProfiles(true);
  await migrateLegacyConfig();
  await refresh();
  void runInstallAllowFlow();
  tick = window.setInterval(() => {
    now.value = Date.now();
    // Poll live traffic counters ONLY while Connected — never while Connecting.
    if (status.value.state === "connected" && !statusPollInFlight) {
      statusPollInFlight = true;
      void vpnApi
        .getStatus()
        .then((snap) => {
          if (status.value.state === "connected" && snap.state === "connected") {
            status.value = snap;
          }
        })
        .catch(() => {
          /* ignore transient poll error */
        })
        .finally(() => {
          statusPollInFlight = false;
        });
    }
  }, 1000);
  const launched = await vpnApi.getLaunchFile();
  if (launched) await onOpenedFile(launched);
});

onUnmounted(() => {
  stopStartupCheck?.();
  if (tick) window.clearInterval(tick);
  unlistenOpenFile?.();
  unlistenOpenFileError?.();
  unlistenDragDrop?.();
});
</script>

<template>
  <div class="app-shell">
    <!-- Overlay titlebar: real hit-target for Mac/Windows drag (padding alone is not draggable). -->
    <div class="window-drag-region" data-tauri-drag-region aria-hidden="true"></div>
    <UpdateMarquee
      :visible="marqueeVisible"
      :phase="up.phase"
      :version="up.version"
      @open="onMarqueeOpen"
      @dismiss="up.dismiss()"
    />
    <main class="app-main">
      <ConnectView
        v-if="tab === 'connect'"
        :status="status"
        :protocol="selectedProtocol"
        :automatic="automatic"
        :server-name="selectedServer?.name ?? '—'"
        :busy="busy"
        :duration="duration"
        :profile-name="profileName"
        :profile-id="fullConfig?.deviceId"
        :expires-at="fullConfig?.expiresAt"
        :now="now"
        :can-connect="canConnect"
        :capability="selectedCapability ?? null"
        :configured-protocol-ids="configuredProtocolIds"
        :app-version="APP_VERSION"
        :window-pinned="windowPinned"
        :can-pin-window="canPinWindow"
        :window-pin-error="windowPinError"
        :network-settings="networkSettings"
        @toggle="toggleConnect"
        @toggle-pin="toggleWindowPin"
        @pick-protocol="protocolPickerOpen = true"
        @pick-server="tab = 'servers'"
        @pick-profile="tab = 'profiles'"
        @import-profile="openAddSheet"
        @scan-qr="openQrSheet"
        @add-profile="openAddSheet"
        @open-privacy="openPrivacy"
        @fallback-v2ray="switchToV2RayAndConnect"
      />
      <ProfilesView
        v-else-if="tab === 'profiles'"
        :profiles="profilesState.profiles"
        :active-id="profilesState.activeId"
        :tunnel-up="tunnelUp"
        :import-error="importError"
        :now="now"
        :pings="profilePings"
        :pinging-all="pingingAll"
        @select="requestSwitch"
        @remove="requestRemove"
        @rename="runRename"
        @ping="runProfilePing"
        @ping-all="runPingAll"
        @import-text="onImportText"
      />
      <ServersView
        v-else-if="tab === 'servers'"
        :servers="servers"
        :selected-id="selectedServerId"
        @select="selectServer"
      />
      <SettingsView
        v-else
        :capabilities="capabilities"
        :app-version="APP_VERSION"
        :update-phase="up.phase"
        :last-check="up.lastCheck"
        @open-privacy="openPrivacy"
        @check-updates="up.checkNow(true)"
        @update-now="updateNowFromSettings"
        @restart-for-update="up.reopen()"
      />
    </main>

    <nav class="bottom-nav" :aria-label="t('common.mainMenu')">
      <button
        type="button"
        class="nav-btn"
        :class="{ active: tab === 'connect' }"
        @click="tab = 'connect'"
      >
        {{ t("nav.connect") }}
      </button>
      <button
        type="button"
        class="nav-btn"
        :class="{ active: tab === 'profiles' }"
        @click="tab = 'profiles'"
      >
        {{ t("nav.profiles") }}
      </button>
      <button
        type="button"
        class="nav-btn"
        :class="{ active: tab === 'servers' }"
        @click="tab = 'servers'"
      >
        {{ t("nav.servers") }}
      </button>
      <button
        type="button"
        class="nav-btn"
        :class="{ active: tab === 'settings' }"
        @click="tab = 'settings'"
      >
        {{ t("nav.settings") }}
      </button>
    </nav>

    <ProtocolPicker
      :open="protocolPickerOpen"
      :selected="selectedProtocol"
      :automatic="automatic"
      :hidden-ids="hiddenIds"
      :capabilities="capabilities"
      :configured-ids="configuredProtocolIds"
      @close="protocolPickerOpen = false"
      @select="selectProtocol"
    />

    <ConfirmSheet
      :open="pending !== null"
      :title="confirmCopy.title"
      :body="confirmCopy.body"
      :confirm-label="confirmCopy.confirm"
      :danger="confirmCopy.danger"
      @confirm="confirmPending"
      @cancel="pending = null"
    />

    <AddProfileSheet
      :open="sheet === 'add'"
      :error="importError"
      @close="sheet = 'none'"
      @import-text="onQuickImport"
      @scan-qr="openQrSheet"
    />
    <ImportFormatSheet
      :open="fallbackImport !== null"
      :file-name="fallbackImport?.fileName ?? ''"
      :choices="fallbackImport?.choices ?? []"
      @confirm="confirmFallbackImport"
      @cancel="fallbackImport = null"
    />

    <QrScanner
      v-if="sheet === 'qr'"
      @result="(text: string) => onQuickImport(text, 'qr-code')"
      @close="sheet = 'none'"
    />

    <UpdateNotice
      v-if="up.noticeVisible"
      :phase="up.phase"
      :version="up.version"
      :notes="up.notes"
      :progress="up.progress"
      :tunnel-active="up.tunnelActive"
      :error-detail="up.errorDetail"
      @update-now="up.downloadUpdate()"
      @later="up.dismiss()"
      @restart="up.restartApp()"
      @retry="up.retry()"
    />

    <DataNotice v-if="IS_STORE" @open-privacy="openPrivacy" />

    <InstallPermissionSheet
      :open="installAllowOpen"
      :platform="installAllowPlatform"
      :busy="installAllowBusy"
      @continue="continueInstallAllow"
      @open-settings="openInstallAllowSettings"
    />
  </div>
</template>
