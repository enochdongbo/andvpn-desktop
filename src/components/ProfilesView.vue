<script setup lang="ts">
import { useI18n } from "vue-i18n";
import { describeExpiry, formatExpiry, localeTagFor } from "../services/expiry";
import { configuredProtocols } from "../services/profiles";
import type { AndVpnConfig } from "../types/andvpn";
import { protoLabel } from "../types/andvpn";
import ImportConfigView from "./ImportConfigView.vue";

const props = defineProps<{
  profiles: AndVpnConfig[];
  activeId: string | null;
  importError: string | null;
  now: number;
}>();

const emit = defineEmits<{
  select: [id: string];
  remove: [id: string];
  importText: [raw: string, fileName?: string];
}>();

const { t, locale } = useI18n();

function summary(cfg: AndVpnConfig) {
  const info = describeExpiry(cfg.expiresAt, props.now);
  const text = formatExpiry(info, (k, p) => t(k, p ?? {}), localeTagFor(locale.value));
  return { tone: info.tone, headline: text.headline, detail: text.detail };
}
</script>

<template>
  <section class="view">
    <h2 class="section-title">{{ t("profiles.title") }}</h2>
    <p class="section-sub">{{ t("profiles.subtitle") }}</p>

    <div v-if="profiles.length === 0" class="settings-block">
      <p>{{ t("profiles.empty") }}</p>
    </div>

    <ul v-else class="profile-list">
      <li
        v-for="cfg in profiles"
        :key="cfg.deviceId"
        class="profile-card"
        :class="{ active: cfg.deviceId === activeId }"
      >
        <button
          type="button"
          class="profile-main"
          :aria-pressed="cfg.deviceId === activeId"
          @click="emit('select', cfg.deviceId)"
        >
          <span class="profile-radio" aria-hidden="true" />
          <span class="profile-body">
            <span class="profile-name-row">
              <span class="profile-name">{{ cfg.deviceName || cfg.deviceId }}</span>
              <span v-if="cfg.deviceId === activeId" class="proto-badge" data-readiness="ready">
                {{ t("profiles.active") }}
              </span>
            </span>
            <span class="profile-expiry" :data-tone="summary(cfg).tone">
              {{ summary(cfg).headline }} · {{ summary(cfg).detail }}
            </span>
            <span class="profile-protos">
              <span
                v-for="id in configuredProtocols(cfg)"
                :key="id"
                class="proto-badge"
                data-config="yes"
              >{{ protoLabel(id) }}</span>
            </span>
          </span>
        </button>
        <button
          type="button"
          class="profile-remove"
          :aria-label="`${t('profiles.remove')}: ${cfg.deviceName || cfg.deviceId}`"
          @click="emit('remove', cfg.deviceId)"
        >
          {{ t("profiles.remove") }}
        </button>
      </li>
    </ul>

    <ImportConfigView
      :error="importError"
      @import-text="(raw, name) => emit('importText', raw, name)"
    />
  </section>
</template>
