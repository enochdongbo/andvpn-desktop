<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import ConnectView from "./components/ConnectView.vue";
import ServersView from "./components/ServersView.vue";
import SettingsView from "./components/SettingsView.vue";
import * as vpnApi from "./services/vpnApi";
import type { AndVpnServerInfo, VpnStatusSnapshot } from "./types/andvpn";

type Tab = "connect" | "servers" | "settings";

const { t } = useI18n();
const tab = ref<Tab>("connect");
const status = ref<VpnStatusSnapshot>({
  state: "disconnected",
  message: "Ready to connect",
  stub: true,
});
const servers = ref<AndVpnServerInfo[]>([]);
const selectedServerId = ref<string | null>(null);
const selectedProtocol = ref("WIREGUARD");
const now = ref(Date.now());
let tick: number | undefined;

const busy = computed(
  () => status.value.state === "connecting" || status.value.state === "disconnecting",
);

const selectedServer = computed(
  () =>
    servers.value.find((s) => s.id === selectedServerId.value) ??
    servers.value.find((s) => s.isCurrent) ??
    servers.value[0] ??
    null,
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

async function refresh() {
  status.value = await vpnApi.getStatus();
  servers.value = await vpnApi.listServers();
  if (!selectedServerId.value && servers.value.length) {
    selectedServerId.value =
      servers.value.find((s) => s.isCurrent)?.id ?? servers.value[0].id;
  }
  const server = selectedServer.value;
  if (server?.protocols?.length) {
    if (!server.protocols.includes(selectedProtocol.value)) {
      selectedProtocol.value = server.protocols[0];
    }
  }
}

async function toggleConnect() {
  if (status.value.state === "connected" || status.value.state === "connecting") {
    const result = await vpnApi.disconnect();
    status.value = result.status;
    return;
  }
  const server = selectedServer.value;
  const endpoint = server?.endpoint || "vs.andgroupco.com";
  const result = await vpnApi.connect({
    protocol: selectedProtocol.value,
    endpoint,
    port: selectedProtocol.value === "OPENVPN" ? 9443 : 51820,
  });
  status.value = result.status;
}

function selectServer(id: string) {
  selectedServerId.value = id;
  const server = servers.value.find((s) => s.id === id);
  if (server?.protocols?.length) {
    selectedProtocol.value = server.protocols[0];
  }
  tab.value = "connect";
}

function cycleProtocol() {
  const list = selectedServer.value?.protocols ?? [
    "WIREGUARD",
    "OPENVPN",
    "V2RAY",
  ];
  const idx = list.indexOf(selectedProtocol.value);
  selectedProtocol.value = list[(idx + 1) % list.length];
}

onMounted(async () => {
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
      @toggle="toggleConnect"
      @pick-protocol="cycleProtocol"
    />
    <ServersView
      v-else-if="tab === 'servers'"
      :servers="servers"
      :selected-id="selectedServerId"
      @select="selectServer"
    />
    <SettingsView v-else />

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
