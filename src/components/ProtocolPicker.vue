<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import {
  PROTO_LABELS,
  protoLabel,
  type ProtocolCapability,
} from "../types/andvpn";

const props = defineProps<{
  open: boolean;
  selected: string;
  /** "Automatic" is chosen: the app tries the others itself. */
  automatic?: boolean;
  /** Types not to list. */
  hiddenIds?: string[];
  capabilities: ProtocolCapability[];
  /** Protocol IDs that have an imported config blob (empty = none imported). */
  configuredIds: string[];
}>();

const emit = defineEmits<{
  close: [];
  select: [id: string];
}>();

const { t } = useI18n();

const protocolOrder = [
  "V2RAY",
  "OPENVPN",
  "WIREGUARD",
  "AMNEZIAWG",
  "IPSEC",
  "OPENCONNECT",
  "SOFTETHER",
] as const;

const rows = computed(() => {
  const capsById = new Map(
    props.capabilities.map((c) => [c.id.toUpperCase(), c]),
  );
  const shown = protocolOrder.filter((id) => !props.hiddenIds?.includes(id));
  return shown.map((id) => {
    const cap = capsById.get(id);
    const configured =
      props.configuredIds.length === 0
        ? false
        : props.configuredIds.some((c) => c.toUpperCase() === id);
    return {
      id,
      label: PROTO_LABELS[id] ?? protoLabel(id),
      readiness: cap?.readiness ?? "unavailable",
      configured,
      accent: protocolAccent(id),
    };
  });
});

function protocolAccent(id: string): string {
  switch (id.toUpperCase()) {
    case "WIREGUARD":
      return "#2563eb";
    case "AMNEZIAWG":
      return "#4f46e5";
    case "OPENVPN":
      return "#f97316";
    case "IPSEC":
      return "#8b5cf6";
    case "OPENCONNECT":
      return "#06b6d4";
    case "SOFTETHER":
      return "#10b981";
    case "V2RAY":
      return "#ec4899";
    default:
      return "#2563eb";
  }
}

function readinessLabel(readiness: string): string {
  switch (readiness) {
    case "ready":
      return t("protocol.ready");
    case "planned":
      return t("protocol.planned");
    default:
      return t("protocol.unavailable");
  }
}

function onSelect(id: string) {
  emit("select", id);
  emit("close");
}
</script>

<template>
  <div
    v-if="open"
    class="picker-backdrop"
    role="presentation"
    @click.self="emit('close')"
  >
    <div
      class="picker-sheet"
      role="dialog"
      :aria-label="t('protocol.choose')"
      @keydown.esc="emit('close')"
    >
      <header class="picker-head">
        <h2>{{ t("protocol.choose") }}</h2>
        <button type="button" class="picker-done" @click="emit('close')">
          {{ t("protocol.done") }}
        </button>
      </header>

      <ul class="picker-list">
        <li>
          <button
            type="button"
            class="proto-card"
            :class="{ selected: automatic }"
            style="--proto-accent: #22c55e"
            data-testid="protocol-auto"
            @click="onSelect('AUTO')"
          >
            <span class="proto-swatch" aria-hidden="true" />
            <span class="proto-body">
              <span class="proto-title-row">
                <span class="proto-name">{{ t("protocol.auto") }}</span>
              </span>
              <span class="proto-auto-hint">{{ t("protocol.autoHint") }}</span>
            </span>
            <span v-if="automatic" class="proto-check" aria-hidden="true">✓</span>
          </button>
        </li>
        <li v-for="row in rows" :key="row.id">
          <button
            type="button"
            class="proto-card"
            :class="{ selected: !automatic && selected.toUpperCase() === row.id }"
            :style="{ '--proto-accent': row.accent }"
            @click="onSelect(row.id)"
          >
            <span class="proto-swatch" aria-hidden="true" />
            <span class="proto-body">
              <span class="proto-title-row">
                <span class="proto-name">{{ row.label }}</span>
                <span
                  v-if="row.readiness !== 'untested'"
                  class="proto-badge"
                  :data-readiness="row.readiness"
                >{{ readinessLabel(row.readiness) }}</span>
                <span
                  v-if="configuredIds.length > 0"
                  class="proto-badge"
                  :data-config="row.configured ? 'yes' : 'no'"
                >{{
                  row.configured
                    ? t("protocol.inConfig")
                    : t("protocol.missingConfig")
                }}</span>
              </span>
            </span>
            <span
              v-if="!automatic && selected.toUpperCase() === row.id"
              class="proto-check"
              aria-hidden="true"
            >✓</span>
          </button>
        </li>
      </ul>
    </div>
  </div>
</template>

<style scoped>
.proto-auto-hint {
  display: block;
  font-size: 0.78rem;
  opacity: 0.75;
}
</style>
