<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import type { ProtocolCapability, VpnStatusSnapshot } from "../types/andvpn";
import { protoLabel } from "../types/andvpn";

const props = defineProps<{
  status: VpnStatusSnapshot;
  protocol: string;
  serverName: string;
  busy: boolean;
  duration: string | null;
  subscriptionLabel: string;
  canConnect: boolean;
  capability: ProtocolCapability | null;
}>();

const emit = defineEmits<{
  toggle: [];
  pickProtocol: [];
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
    props.status.state !== "failed"
  ) {
    return t("connect.engineMissingBanner", {
      protocol: protoLabel(props.protocol),
    });
  }
  if (props.status.stub) {
    return t("connect.stubBanner");
  }
  return null;
});
</script>

<template>
  <section class="view">
    <div class="brand-row">
      <h1 class="brand">{{ t("brand") }}</h1>
    </div>
    <p class="tagline">{{ t("tagline") }}</p>

    <p v-if="banner" class="banner" :class="{ live: status.state === 'connected' && !status.stub }">
      {{ banner }}
    </p>

    <p class="status-label" :class="{ failed: status.state === 'failed' }">{{ label }}</p>
    <p class="status-sub">{{ status.message || "&nbsp;" }}</p>

    <div class="connect-wrap">
      <button
        class="connect-btn"
        :class="{ on: isOn, busy, failed: status.state === 'failed' }"
        :disabled="(busy && status.state === 'disconnecting') || (!canConnect && !isOn && status.state !== 'connecting')"
        type="button"
        @click="emit('toggle')"
      >
        {{ actionLabel }}
      </button>
    </div>

    <div class="chip-row">
      <button class="chip active" type="button" @click="emit('pickProtocol')">
        {{ t("connect.protocol") }} · {{ protoLabel(protocol) }}
        <template v-if="capability"> · {{ capability.readiness }}</template>
      </button>
      <span class="chip">{{ serverName }}</span>
    </div>

    <div class="meta-grid">
      <div class="meta-item">
        <span>{{ t("connect.subscription") }}</span>
        <span>{{ subscriptionLabel }}</span>
      </div>
      <div v-if="duration" class="meta-item">
        <span>{{ t("connect.duration") }}</span>
        <span>{{ duration }}</span>
      </div>
    </div>
  </section>
</template>
