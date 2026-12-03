<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import { formatDataBytes, formatRate } from "../services/trafficFormat";
import { shouldOfferV2RayFallback } from "../services/vpnApi";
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
}>();

const { t } = useI18n();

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
  if (props.status.state === "connected" && !props.status.stub) {
    return t("connect.liveBanner");
  }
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
  if (r === "planned") return t("protocol.planned");
  if (r) return t("protocol.unavailable");
  return null;
});

const showTraffic = computed(
  () =>
    props.status.state === "connected" &&
    (props.duration != null ||
      props.status.bytesRx != null ||
      props.status.bytesTx != null),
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
  props.status.bytesTx != null ? formatDataBytes(props.status.bytesTx) : null,
);

const showV2RayFallback = computed(() =>
  shouldOfferV2RayFallback(
    props.status.state,
    props.protocol,
    props.status.message,
    props.configuredProtocolIds ?? [],
  ),
);
</script>

<template>
  <section class="view connect-view">
    <div class="brand-row">
      <h1 class="brand">{{ t("brand") }}</h1>
      <div class="quick-actions">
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
    <div class="tagline-row">
      <p class="tagline">{{ t("tagline") }}</p>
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
      :class="{ live: status.state === 'connected' && !status.stub }"
    >
      {{ banner }}
    </p>

    <p class="status-label" :class="{ failed: status.state === 'failed' }">
      {{ label }}
    </p>
    <p
      class="status-sub"
      :class="{ 'status-sub--hint': showHint }"
      data-testid="status-sub"
    >
      <template v-if="showHint">{{ t("connect.importHint") }}</template>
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

    <div v-if="showTraffic" class="traffic-strip" data-testid="traffic-strip">
      <div v-if="duration" class="traffic-pill">
        <span class="traffic-pill__label">{{ t("connect.duration") }}</span>
        <span class="traffic-pill__value">{{ duration }}</span>
      </div>
      <div v-if="rxRate" class="traffic-pill">
        <span class="traffic-pill__label">↓ {{ t("connect.download") }}</span>
        <span class="traffic-pill__value">{{ rxRate }}</span>
      </div>
      <div v-if="txRate" class="traffic-pill">
        <span class="traffic-pill__label">↑ {{ t("connect.upload") }}</span>
        <span class="traffic-pill__value">{{ txRate }}</span>
      </div>
      <div v-if="rxTotal" class="traffic-pill traffic-pill--muted">
        <span class="traffic-pill__label">{{ t("connect.received") }}</span>
        <span class="traffic-pill__value">{{ rxTotal }}</span>
      </div>
      <div v-if="txTotal" class="traffic-pill traffic-pill--muted">
        <span class="traffic-pill__label">{{ t("connect.sent") }}</span>
        <span class="traffic-pill__value">{{ txTotal }}</span>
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