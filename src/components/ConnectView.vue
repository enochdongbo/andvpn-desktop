<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import {
  formatDataBytes,
  formatPacketCount,
  formatRate,
} from "../services/trafficFormat";
import type { NetworkSettings } from "../services/networkSettings";
import {
  looksConnectedButUnusable,
  shouldOfferV2RayFallback,
} from "../services/vpnApi";
import type { ProtocolCapability, VpnStatusSnapshot } from "../types/andvpn";
import { protoLabel } from "../types/andvpn";
import SubscriptionCard from "./SubscriptionCard.vue";

const props = defineProps<{
  status: VpnStatusSnapshot;
  protocol: string;
  serverName: string;
  busy: boolean;
  duration: string | null;
  profileName: string | null;
  expiresAt?: string | null;
  now: number;
  canConnect: boolean;
  capability: ProtocolCapability | null;
  configuredProtocolIds?: readonly string[];
  appVersion: string;
  windowPinned: boolean;
  canPinWindow: boolean;
  windowPinError: string | null;
  /** Optional tunnel/DNS prefs for quiet status chips (existing pill language). */
  networkSettings?: NetworkSettings | null;
}>();

const emit = defineEmits<{
  toggle: [];
  pickProtocol: [];
  pickServer: [];
  pickProfile: [];
  importProfile: [];
  scanQr: [];
  addProfile: [];
  openPrivacy: [];
  fallbackV2ray: [];
  togglePin: [];
}>();

const { t } = useI18n();
const brandLogoSrc = "/andvpn.png";

const label = computed(() => {
  switch (props.status.state) {
    case "connected":
      return t("connect.connected");
    case "connecting":
      return t("connect.connecting");
    case "disconnecting":
      return t("connect.disconnecting");
    case "failed":
      return t("connect.failed");
    default:
      return t("connect.ready");
  }
});

const isOn = computed(() => props.status.state === "connected");
const actionLabel = computed(() =>
  isOn.value || props.status.state === "connecting"
    ? t("connect.actionDisconnect")
    : t("connect.actionConnect"),
);

/** Hide backend echo that duplicates the headline (e.g. both say "Ready to connect"). */
const statusDetail = computed(() => {
  if (props.status.state === "connected") return null;
  const msg = (props.status.message || "").trim();
  if (!msg) return null;
  const normalized = msg.toLowerCase().replace(/…/g, "...");
  const headline = label.value.toLowerCase().replace(/…/g, "...");
  if (normalized === headline) return null;
  if (normalized === "ready to connect" && props.status.state === "disconnected") {
    return null;
  }
  return msg;
});

/**
 * Only surface banners that matter. The old "import a config first" and generic
 * "engine may be missing" banners were removed — they pushed Connect off-screen;
 * the no-profile hint now lives in the one-line status subtitle instead.
 */
const banner = computed(() => {
  if (props.canConnect && props.capability?.readiness === "planned") {
    return t("connect.plannedBanner", {
      protocol: protoLabel(props.protocol),
    });
  }
  return null;
});

/** Connect is blocked only because there is no profile for the selected protocol. */
const needsProfile = computed(
  () =>
    !props.canConnect &&
    props.status.state !== "connected" &&
    props.status.state !== "connecting" &&
    props.status.state !== "disconnecting",
);

/** One-line subtitle: the no-profile hint wins over backend echo while idle. */
const showHint = computed(
  () => needsProfile.value && props.status.state === "disconnected",
);

/** Disabled-by-choice (no profile) vs. disabled-while-working (disconnecting). */
const connectDisabled = computed(
  () =>
    (props.busy && props.status.state === "disconnecting") ||
    (needsProfile.value && !isOn.value),
);
const readinessText = computed(() => {
  const r = props.capability?.readiness;
  if (r === "ready") return t("protocol.ready");
  if (r === "untested") return t("protocol.untested");
  if (r === "planned") return t("protocol.planned");
  if (r) return t("protocol.unavailable");
  return null;
});

const showTraffic = computed(
  () =>
    props.status.state === "connected" ||
    props.status.bytesRx != null ||
    props.status.bytesTx != null ||
    (props.status.bytesRxToday ?? 0) > 0 ||
    (props.status.bytesTxToday ?? 0) > 0,
);

const rxRate = computed(() =>
  props.status.rxBps != null ? formatRate(props.status.rxBps) : null,
);
const txRate = computed(() =>
  props.status.txBps != null ? formatRate(props.status.txBps) : null,
);
const rxTotal = computed(() =>
  props.status.bytesRx != null ? formatDataBytes(props.status.bytesRx) : null,
);
const txTotal = computed(() =>
  props.status.bytesTx != null ? formatDataBytes(props.status.bytesTx) : "—",
);
const rxToday = computed(() =>
  props.status.bytesRxToday != null ? formatDataBytes(props.status.bytesRxToday) : "—",
);
const txToday = computed(() =>
  props.status.bytesTxToday != null ? formatDataBytes(props.status.bytesTxToday) : "—",
);
const rxPackets = computed(() =>
  props.status.packetsRx != null ? formatPacketCount(props.status.packetsRx) : null,
);
const txPackets = computed(() =>
  props.status.packetsTx != null ? formatPacketCount(props.status.packetsTx) : null,
);

const showV2RayFallback = computed(() =>
  shouldOfferV2RayFallback(
    props.status.state,
    props.protocol,
    props.status.message,
    props.configuredProtocolIds ?? [],
  ),
);

const showTunnelHealthWarn = computed(
  () =>
    props.status.state === "connected" &&
    looksConnectedButUnusable(props.status.message),
);

const showKillChip = computed(() => Boolean(props.networkSettings?.tunnel.killSwitch));
const showDnsChip = computed(() =>
  Boolean(props.networkSettings?.dns.applyToV2Ray && props.networkSettings.dns.servers.some((s) => s.enabled)),
);
const showRoutingChip = computed(() =>
  Boolean(props.networkSettings?.routing.manageRules),
);
const showStatusChips = computed(
  () => showKillChip.value || showDnsChip.value || showRoutingChip.value,
);
</script>

<template>
  <section class="view connect-view">
    <div class="brand-row" data-tauri-drag-region>
      <div class="brand-lockup" data-tauri-drag-region>
        <img class="brand-mark" :src="brandLogoSrc" alt="" aria-hidden="true" />
        <h1 class="brand" data-tauri-drag-region>{{ t("brand") }}</h1>
      </div>
      <div class="quick-actions">
        <button
          type="button"
          class="icon-btn"
          :class="{ pinned: windowPinned }"
          :aria-label="windowPinned ? t('connect.unpinWindow') : t('connect.pinWindow')"
          :aria-pressed="windowPinned"
          :title="windowPinned ? t('connect.unpinWindow') : t('connect.pinWindow')"
          :disabled="!canPinWindow"
          data-testid="pin-window"
          @click="emit('togglePin')"
        >
          <svg viewBox="0 0 24 24" aria-hidden="true">
            <!-- Stroke outline so WebKit/macOS does not blank a fill-only path -->
            <path d="M15 4h-6l1 4.5L7 12.5V14h4.5v5.5L12 21l.5-1.5V14H17v-1.5L14 8.5 15 4Z" />
          </svg>
        </button>
        <button
          type="button"
          class="icon-btn"
          :aria-label="t('connect.scanQr')"
          :title="t('connect.scanQr')"
          data-testid="quick-scan-qr"
          @click="emit('scanQr')"
        >
          <svg viewBox="0 0 24 24" aria-hidden="true">
            <path d="M4 8V5a1 1 0 0 1 1-1h3M16 4h3a1 1 0 0 1 1 1v3M20 16v3a1 1 0 0 1-1 1h-3M8 20H5a1 1 0 0 1-1-1v-3" />
            <rect x="8" y="8" width="3" height="3" rx=".5" />
            <rect x="13" y="8" width="3" height="3" rx=".5" />
            <rect x="8" y="13" width="3" height="3" rx=".5" />
            <path d="M13.5 14.5h2.5v1.5" />
          </svg>
        </button>
        <button
          type="button"
          class="icon-btn"
          :aria-label="t('connect.addProfile')"
          :title="t('connect.addProfile')"
          data-testid="quick-add-profile"
          @click="emit('addProfile')"
        >
          <svg viewBox="0 0 24 24" aria-hidden="true">
            <path d="M12 5v14M5 12h14" />
          </svg>
        </button>
      </div>
    </div>
    <p v-if="windowPinError" class="pin-error" role="alert">{{ windowPinError }}</p>
    <div class="tagline-row" data-tauri-drag-region>
      <p class="tagline" data-tauri-drag-region>{{ t("tagline") }}</p>
      <button
        v-if="profileName"
        type="button"
        class="profile-pill"
        :aria-label="t('connect.switchProfile')"
        :title="t('connect.switchProfile')"
        @click="emit('pickProfile')"
      >
        <span class="profile-pill__name">{{ profileName }}</span>
        <span class="selector-chip__chevron" aria-hidden="true">▾</span>
      </button>
    </div>

    <p
      v-if="banner"
      class="banner"
    >
      {{ banner }}
    </p>

    <p class="status-label" :class="{ failed: status.state === 'failed' }">
      {{ label }}
    </p>
    <p
      v-if="status.state !== 'connected' || showTunnelHealthWarn"
      class="status-sub"
      :class="{
        'status-sub--hint': showHint,
        'status-sub--warn': showTunnelHealthWarn,
      }"
      data-testid="status-sub"
    >
      <template v-if="showTunnelHealthWarn">{{ t("connect.tunnelHealthWarn") }}</template>
      <template v-else-if="showHint">{{ t("connect.importHint") }}</template>
      <template v-else-if="statusDetail">{{ statusDetail }}</template>
      <template v-else>&nbsp;</template>
    </p>

    <div class="connect-wrap">
      <button
        class="connect-btn"
        :class="{
          on: isOn,
          busy,
          failed: status.state === 'failed',
          blocked: connectDisabled && !busy,
        }"
        :disabled="connectDisabled"
        :aria-busy="busy"
        type="button"
        @click="emit('toggle')"
      >
        {{ actionLabel }}
      </button>
    </div>

    <div class="chip-row">
      <button
        class="selector-chip"
        type="button"
        :aria-label="t('protocol.choose')"
        @click="emit('pickProtocol')"
      >
        <span class="selector-chip__label">{{ t("connect.protocol") }}</span>
        <span class="selector-chip__value">{{ protoLabel(protocol) }}</span>
        <span
          v-if="readinessText"
          class="selector-chip__state"
          :data-readiness="capability?.readiness"
        >{{ readinessText }}</span>
        <span class="selector-chip__chevron" aria-hidden="true">▾</span>
      </button>
      <button
        class="selector-chip selector-chip--server"
        type="button"
        :aria-label="t('nav.servers')"
        @click="emit('pickServer')"
      >
        <span class="selector-chip__label">{{ t("connect.server") }}</span>
        <span class="selector-chip__value">{{ serverName }}</span>
        <span class="selector-chip__chevron" aria-hidden="true">▾</span>
      </button>
    </div>

    <div
      v-if="showStatusChips"
      class="status-chip-row"
      data-testid="network-status-chips"
      aria-label="Network protections"
    >
      <span v-if="showKillChip" class="status-chip">{{ t("connect.killSwitchOn") }}</span>
      <span v-if="showDnsChip" class="status-chip">{{ t("connect.dnsChip") }}</span>
      <span v-if="showRoutingChip" class="status-chip">{{ t("connect.routingChip") }}</span>
    </div>

    <div v-if="showV2RayFallback" class="fallback-wrap" data-testid="v2ray-fallback">
      <button
        type="button"
        class="fallback-btn"
        :disabled="busy"
        @click="emit('fallbackV2ray')"
      >
        {{ t("connect.switchToV2Ray") }}
      </button>
    </div>

    <div v-if="showTraffic" class="traffic-panel" data-testid="traffic-strip">
      <div class="traffic-panel__heading">
        <span>{{ t("connect.traffic") }}</span>
        <span v-if="duration" class="traffic-duration">
          {{ t("connect.duration") }} {{ duration }}
        </span>
      </div>
      <div class="traffic-grid">
        <div class="traffic-direction">
          <div class="traffic-direction__heading">
            <span>↓ {{ t("connect.received") }}</span>
            <span v-if="isOn" class="traffic-rate">{{ rxRate ?? "—" }}</span>
          </div>
          <div class="traffic-totals">
            <span>
              <small>{{ t("connect.session") }}</small>
              {{ rxTotal }}
            </span>
            <span>
              <small>{{ t("connect.today") }}</small>
              {{ rxToday }}
            </span>
          </div>
          <div v-if="rxPackets != null" class="traffic-packets">
            {{ t("connect.packets") }} <strong>{{ rxPackets }}</strong>
          </div>
        </div>
        <div class="traffic-direction">
          <div class="traffic-direction__heading">
            <span>↑ {{ t("connect.sent") }}</span>
            <span v-if="isOn" class="traffic-rate">{{ txRate ?? "—" }}</span>
          </div>
          <div class="traffic-totals">
            <span>
              <small>{{ t("connect.session") }}</small>
              {{ txTotal }}
            </span>
            <span>
              <small>{{ t("connect.today") }}</small>
              {{ txToday }}
            </span>
          </div>
          <div v-if="txPackets != null" class="traffic-packets">
            {{ t("connect.packets") }} <strong>{{ txPackets }}</strong>
          </div>
        </div>
      </div>
    </div>

    <div class="connect-foot">
      <SubscriptionCard
        :profile-name="profileName"
        :expires-at="expiresAt"
        :now="now"
        @import="emit('importProfile')"
      />
      <div class="foot-links">
        <button type="button" class="privacy-link" @click="emit('openPrivacy')">
          {{ t("connect.privacy") }}
        </button>
        <span class="version-foot">AndVPN Desktop v{{ appVersion }}</span>
      </div>
    </div>
  </section>
</template>