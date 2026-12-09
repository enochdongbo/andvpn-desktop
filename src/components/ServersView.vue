<script setup lang="ts">
import { useI18n } from "vue-i18n";
import type { AndVpnServerInfo } from "../types/andvpn";
import { flagEmoji, loadLabel } from "../types/andvpn";

defineProps<{
  servers: AndVpnServerInfo[];
  selectedId: string | null;
}>();

const emit = defineEmits<{
  select: [id: string];
}>();

const { t } = useI18n();
</script>

<template>
  <section class="view">
    <h2 class="section-title" data-tauri-drag-region>{{ t("servers.title") }}</h2>
    <p class="section-sub">{{ t("servers.subtitle") }}</p>

    <div v-if="servers.length === 0" class="settings-block">
      <p>{{ t("servers.empty") }}</p>
    </div>

    <div v-else class="server-list">
      <button
        v-for="server in servers"
        :key="server.id"
        type="button"
        class="server-row"
        :class="{ selected: selectedId === server.id }"
        @click="emit('select', server.id)"
      >
        <span class="server-flag" aria-hidden="true">{{ flagEmoji(server.flag) }}</span>
        <div>
          <p class="server-name">
            {{ server.name }}
            <template v-if="server.isCurrent"> · {{ t("servers.current") }}</template>
          </p>
          <p class="server-meta">{{ server.location }} · {{ server.protocols.join(", ") }}</p>
        </div>
        <div class="server-load">
          <div>{{ t("servers.load") }}</div>
          <strong>{{ loadLabel(server.load) }}</strong>
        </div>
      </button>
    </div>
  </section>
</template>
