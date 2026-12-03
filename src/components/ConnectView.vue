<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import type { VpnStatusSnapshot } from "../types/andvpn";
import { protoLabel } from "../types/andvpn";

const props = defineProps<{
  status: VpnStatusSnapshot;
  protocol: string;
  serverName: string;
  busy: boolean;
  duration: string | null;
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
</script>

<template>
  <section class="view">
    <div class="brand-row">
      <h1 class="brand">{{ t("brand") }}</h1>
    </div>
    <p class="tagline">{{ t("tagline") }}</p>

    <p v-if="status.stub" class="banner">{{ t("connect.stubBanner") }}</p>

    <p class="status-label">{{ label }}</p>
    <p class="status-sub">{{ status.message || "&nbsp;" }}</p>

    <div class="connect-wrap">
      <button
        class="connect-btn"
        :class="{ on: isOn, busy }"
        :disabled="busy && status.state === 'disconnecting'"
        type="button"
        @click="emit('toggle')"
      >
        {{ actionLabel }}
      </button>
    </div>

    <div class="chip-row">
      <button class="chip active" type="button" @click="emit('pickProtocol')">
        {{ t("connect.protocol") }} · {{ protoLabel(protocol) }}
      </button>
      <span class="chip">{{ serverName }}</span>
    </div>

    <div class="meta-grid">
      <div class="meta-item">
        <span>{{ t("connect.subscription") }}</span>
        <span>{{ t("connect.noConfig") }}</span>
      </div>
      <div v-if="duration" class="meta-item">
        <span>{{ t("connect.duration") }}</span>
        <span>{{ duration }}</span>
      </div>
    </div>
  </section>
</template>
