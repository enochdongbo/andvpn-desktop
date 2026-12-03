<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import ConnectView from "./components/ConnectView.vue";
import ProtocolPicker from "./components/ProtocolPicker.vue";
import ServersView from "./components/ServersView.vue";
import SettingsView from "./components/SettingsView.vue";
import {
  daysRemainingLabel,
  isManifestV2,
  parseImportInput,
  protocolConfigBlob,
} from "./services/configParse";
import * as vpnApi from "./services/vpnApi";
import type {
  AndVpnConfig,
  AndVpnManifest,
  AndVpnServerInfo,
  ProtocolCapability,
  VpnStatusSnapshot,
} from "./types/andvpn";
import { ALL_PROTOCOL_IDS } from "./types/andvpn";
import { APP_VERSION } from "./version";

type Tab = "connect" | "servers" | "settings";

const STORAGE_KEY = "andvpn.importedConfig";

const { t } = useI18n();
const tab = ref<Tab>("connect");
const status = ref<VpnStatusSnapshot>({
  state: "disconnected",
  message: "",
  stub: true,
});
const demoServers = ref<AndVpnServerInfo[]>([]);
const capabilities = ref<ProtocolCapability[]>([]);
const selectedServerId = ref<string | null>(null);
const selectedProtocol = ref("WIREGUARD");
const imported = ref<AndVpnConfig | AndVpnManifest | null>(null);
const importError = ref<string | null>(null);
const protocolPickerOpen = ref(false);
const now = ref(Date.now());
let tick: number | undefined;

const busy = computed(
  () => status.value.state === "connecting" || status.value.state === "disconnecting",
);

const fullConfig = computed(() => {
  const cfg = imported.value;
  if (!cfg || isManifestV2(cfg)) return null;
  return cfg as AndVpnConfig;
});

const servers = computed(() => {
  if (imported.value?.servers?.length) return imported.value.servers;
  return demoServers.value;
});

const selectedServer = computed(
  () =>
    servers.value.find((s) => s.id === selectedServerId.value) ??
    servers.value.find((s) => s.isCurrent) ??
    servers.value[0] ??
    null,
);

const deviceLabel = computed(() => {
  if (!imported.value) return null;
  return imported.value.deviceName || imported.value.deviceId;
});

const subscriptionLabel = computed(() => {
  if (!imported.value) return t("connect.noConfig");
  return `${imported.value.deviceName || imported.value.deviceId} · ${daysRemainingLabel(imported.value.expiresAt)}`;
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

const configuredProtocolIds = computed(() => {
  const cfg = fullConfig.value;
  if (!cfg?.protocols?.length) return [] as string[];
  return cfg.protocols
    .filter((p) => Boolean(p.config?.trim()))
    .map((p) => p.protocol.toUpperCase());
});

const duration = computed(() => {
  const since = status.value.connectedSinceMs;
  if (!since || status.value.state !== "connected") return null;
  const total = Math.max(0, Math.floor((now.value - since) / 1000));
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  return [h, m, s].map((n) => String(n).padStart(2, "0")).join(":");
});

function applyImported(cfg: AndVpnConfig) {
  imported.value = cfg;
  importError.value = null;
  if (cfg.servers?.length) {
    selectedServerId.value = cfg.servers.find((s) => s.isCurrent)?.id ?? cfg.servers[0].id;
  }
  if (cfg.activeProtocol) {
    selectedProtocol.value = cfg.activeProtocol;
  } else if (cfg.protocols[0]) {
    selectedProtocol.value = cfg.protocols[0].protocol;
  }
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(cfg));
  } catch {
    /* ignore quota */
  }
}

function clearImported() {
  imported.value = null;
  importError.value = null;
  localStorage.removeItem(STORAGE_KEY);
}

async function onImportText(raw: string, fileName?: string) {
  importError.value = null;
  try {
    const remote = await vpnApi.importConfig(raw);
    if (remote.ok && remote.config) {
      applyImported(remote.config);
      tab.value = "connect";
      return;
    }
    if (remote.message && !remote.message.includes("Tauri")) {
      const parsed = parseImportInput(raw, fileName);
      if (isManifestV2(parsed)) {
        importError.value =
          remote.message ||
          "Manifest v2 needs HTTPS hydration — run the desktop app or paste a full v1 .andvpn.";
        return;
      }
      applyImported(parsed);
      tab.value = "connect";
      return;
    }
    const parsed = parseImportInput(raw, fileName);
    if (isManifestV2(parsed)) {
      importError.value =
        remote.message ||
        "Manifest v2 needs the Tauri app to hydrate from the API.";
      return;
    }
    applyImported(parsed);
    tab.value = "connect";
  } catch (err) {
    importError.value = err instanceof Error ? err.message : String(err);
  }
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
    status.value = {
      ...status.value,
      state: "disconnecting",
      message: "Disconnecting…",
    };
    const result = await vpnApi.disconnect();
    status.value = result.status;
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
    tab.value = "settings";
    return;
  }

  const server = selectedServer.value;
  const protoEntry = cfg?.protocols.find(
    (p) => p.protocol.toUpperCase() === selectedProtocol.value.toUpperCase(),
  );
  const endpoint =
    protoEntry?.endpoint || server?.endpoint || "vs.andgroupco.com";
  const port = protoEntry?.port || 51820;

  status.value = {
    state: "connecting",
    protocol: selectedProtocol.value,
    message: `Connecting via ${selectedProtocol.value}…`,
    stub: true,
  };

  const result = await vpnApi.connect({
    protocol: selectedProtocol.value,
    endpoint,
    port,
    deviceId: cfg?.deviceId ?? null,
    deviceToken: cfg?.connection?.fetchToken ?? null,
    config: blob,
  });
  status.value = result.status;
}

function selectServer(id: string) {
  selectedServerId.value = id;
  const server = servers.value.find((s) => s.id === id);
  if (server?.protocols?.length) {
    const preferred = server.protocols.find((p) =>
      configuredProtocolIds.value.includes(p.toUpperCase()),
    );
    selectedProtocol.value = preferred ?? server.protocols[0];
  }
  tab.value = "connect";
}

function selectProtocol(id: string) {
  selectedProtocol.value = id.toUpperCase();
  protocolPickerOpen.value = false;
}

onMounted(async () => {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (raw) {
      const parsed = JSON.parse(raw) as AndVpnConfig | AndVpnManifest;
      if (!isManifestV2(parsed)) imported.value = parsed;
    }
  } catch {
    localStorage.removeItem(STORAGE_KEY);
  }
  await refresh();
  tick = window.setInterval(() => {
    now.value = Date.now();
  }, 1000);
});

onUnmounted(() => {
  if (tick) window.clearInterval(tick);
});
</script>

<template>
  <div class="app-shell">
    <ConnectView
      v-if="tab === 'connect'"
      :status="status"
      :protocol="selectedProtocol"
      :server-name="selectedServer?.name ?? '—'"
      :busy="busy"
      :duration="duration"
      :subscription-label="subscriptionLabel"
      :can-connect="canConnect"
      :capability="selectedCapability ?? null"
      :app-version="APP_VERSION"
      @toggle="toggleConnect"
      @pick-protocol="protocolPickerOpen = true"
      @pick-server="tab = 'servers'"
    />
    <ServersView
      v-else-if="tab === 'servers'"
      :servers="servers"
      :selected-id="selectedServerId"
      @select="selectServer"
    />
    <SettingsView
      v-else
      :has-config="Boolean(fullConfig)"
      :device-label="deviceLabel"
      :import-error="importError"
      :capabilities="capabilities"
      :app-version="APP_VERSION"
      @import-text="onImportText"
      @clear-config="clearImported"
    />

    <ProtocolPicker
      :open="protocolPickerOpen"
      :selected="selectedProtocol"
      :capabilities="capabilities"
      :configured-ids="configuredProtocolIds"
      @close="protocolPickerOpen = false"
      @select="selectProtocol"
    />

    <nav class="bottom-nav" aria-label="Primary">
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
  </div>
</template>
