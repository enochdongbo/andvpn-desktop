<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";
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
  appVersion: string;
}>();

const emit = defineEmits<{
  toggle: [];
  pickProtocol: [];
  pickServer: [];
  pickProfile: [];
  importProfile: [];
  openPrivacy: [];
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

const banner = computed(() => {
  if (props.status.state === "connected" && !props.status.stub) {
    return t("connect.liveBanner");
  }
  if (!props.canConnect && props.status.state !== "connected") {
    return t("connect.needConfig");
  }
  if (props.capability?.readiness === "planned") {
    return t("connect.plannedBanner", {
      protocol: protoLabel(props.protocol),
    });
  }
  if (
    props.capability?.readiness === "ready" &&
    props.status.stub &&
    props.status.state !== "failed" &&
    props.canConnect
  ) {
    return t("connect.engineMissingBanner", {
      protocol: protoLabel(props.protocol),
    });
  }
  if (props.status.stub && props.canConnect && props.status.state === "disconnected") {
    return t("connect.stubBanner");
  }
  return null;
});

const readinessText = computed(() => {
  const r = props.capability?.readiness;
  if (r === "ready") return t("protocol.ready");
  if (r === "planned") return t("protocol.planned");
  if (r) return t("protocol.unavailable");
  return null;
});
</script>

<template>
  <section class="view connect-view">
    <div class="brand-row">
      <h1 class="brand">{{ t("brand") }}</h1>
      <button
        v-if="profileName"
        type="button"
        class="profile-pill"
        :aria-label="t('connect.switchProfile')"
        @click="emit('pickProfile')"
      >
        <span class="profile-pill__name">{{ profileName }}</span>
        <span class="selector-chip__chevron" aria-hidden="true">▾</span>
      </button>
    </div>
    <p class="tagline">{{ t("tagline") }}</p>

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
    <p v-if="statusDetail" class="status-sub">{{ statusDetail }}</p>
    <p v-else class="status-sub status-sub--spacer" aria-hidden="true">&nbsp;</p>

    <div class="connect-wrap">
      <button
        class="connect-btn"
        :class="{ on: isOn, busy, failed: status.state === 'failed' }"
        :disabled="
          (busy && status.state === 'disconnecting') ||
          (!canConnect && !isOn && status.state !== 'connecting')
        "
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

    <div v-if="duration" class="meta-grid">
      <div class="meta-item">
        <span>{{ t("connect.duration") }}</span>
        <span>{{ duration }}</span>
      </div>
    </div>

    <div class="connect-foot">
      <SubscriptionCard
        :profile-name="profileName"
        :expires-at="expiresAt"
        :now="now"
        @import="emit('importProfile')"
      />
      <button type="button" class="privacy-link" @click="emit('openPrivacy')">
        {{ t("connect.privacy") }}
      </button>
      <p class="version-foot">AndVPN Desktop v{{ appVersion }}</p>
    </div>
  </section>
</template>
