<script setup lang="ts">
import { useI18n } from "vue-i18n";
import { BASE_URL, type ProtocolCapability } from "../types/andvpn";
import { setLocale, type AppLocale } from "../i18n";
import ImportConfigView from "./ImportConfigView.vue";

defineProps<{
  hasConfig: boolean;
  deviceLabel: string | null;
  importError: string | null;
  capabilities: ProtocolCapability[];
  appVersion: string;
}>();

const emit = defineEmits<{
  importText: [raw: string, fileName?: string];
  clearConfig: [];
}>();

const { t, locale } = useI18n();

function choose(next: AppLocale) {
  setLocale(next);
}
</script>

<template>
  <section class="view">
    <h2 class="section-title">{{ t("settings.title") }}</h2>

    <ImportConfigView
      :has-config="hasConfig"
      :device-label="deviceLabel"
      :error="importError"
      @import-text="(raw, name) => emit('importText', raw, name)"
      @clear="emit('clearConfig')"
    />

    <div class="settings-block">
      <h3>{{ t("settings.protocols") }}</h3>
      <p>{{ t("settings.protocolsHint") }}</p>
      <ul class="cap-list">
        <li v-for="cap in capabilities" :key="cap.id">
          <strong>{{ cap.displayName }}</strong>
          <span class="cap-ready">{{ cap.readiness }}</span>
          <span class="cap-engine">{{ cap.systemEngine }}</span>
        </li>
      </ul>
    </div>

    <div class="settings-block">
      <h3>{{ t("settings.language") }}</h3>
      <p>{{ t("settings.languageHint") }}</p>
      <div class="lang-row">
        <button
          type="button"
          class="lang-btn"
          :class="{ active: locale === 'en' }"
          @click="choose('en')"
        >
          EN
        </button>
        <button
          type="button"
          class="lang-btn"
          :class="{ active: locale === 'zh' }"
          @click="choose('zh')"
        >
          中文
        </button>
      </div>
    </div>

    <div class="settings-block">
      <h3>{{ t("settings.about") }}</h3>
      <p>{{ t("settings.aboutBody") }}</p>
    </div>

    <div class="settings-block">
      <h3>{{ t("settings.privileges") }}</h3>
      <p>{{ t("settings.privilegesBody") }}</p>
    </div>

    <div class="settings-block">
      <h3>{{ t("settings.baseUrl") }}</h3>
      <p>{{ BASE_URL }}</p>
    </div>

    <div class="settings-block">
      <h3>{{ t("settings.version") }}</h3>
      <p>AndVPN Desktop v{{ appVersion }}</p>
    </div>
  </section>
</template>
