<script setup lang="ts">
import { ref } from "vue";
import { useI18n } from "vue-i18n";

/** App Review 5.4: say what data is used before the VPN service is. */
const ACCEPTED_KEY = "andvpn.dataNotice.v1";

const emit = defineEmits<{ openPrivacy: [] }>();
const { t } = useI18n();
const open = ref(localStorage.getItem(ACCEPTED_KEY) !== "1");

function accept() {
  localStorage.setItem(ACCEPTED_KEY, "1");
  open.value = false;
}
</script>

<template>
  <div v-if="open" class="picker-backdrop" role="presentation">
    <div class="picker-sheet confirm-sheet" role="alertdialog" :aria-label="t('dataNotice.title')">
      <header class="picker-head">
        <h2>{{ t("dataNotice.title") }}</h2>
      </header>
      <div class="confirm-body">
        <p>{{ t("dataNotice.collected") }}</p>
        <p>{{ t("dataNotice.use") }}</p>
        <div class="confirm-actions">
          <button type="button" class="lang-btn" @click="emit('openPrivacy')">
            {{ t("settings.privacy") }}
          </button>
          <button
            type="button"
            class="primary-btn primary-btn--inline"
            data-testid="data-notice-accept"
            @click="accept"
          >
            {{ t("dataNotice.accept") }}
          </button>
        </div>
      </div>
    </div>
  </div>
</template>
