<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";

const props = defineProps<{
  open: boolean;
  platform: string;
  busy?: boolean;
}>();

const emit = defineEmits<{
  continue: [];
  openSettings: [];
}>();

const { t } = useI18n();

const body = computed(() => {
  const p = (props.platform || "").toLowerCase();
  if (p === "macos") return t("installAllow.bodyMac");
  if (p === "windows") return t("installAllow.bodyWin");
  if (p === "linux") return t("installAllow.bodyLinux");
  return t("installAllow.bodyGeneric");
});
</script>

<template>
  <div
    v-if="open"
    class="picker-backdrop"
    role="presentation"
  >
    <div
      class="picker-sheet confirm-sheet install-allow-sheet"
      role="alertdialog"
      :aria-label="t('installAllow.title')"
    >
      <header class="picker-head">
        <h2>{{ t("installAllow.title") }}</h2>
      </header>
      <div class="confirm-body">
        <p>{{ body }}</p>
        <p class="install-allow-hint">{{ t("installAllow.hint") }}</p>
        <div class="confirm-actions">
          <button
            v-if="platform === 'macos' || platform === 'windows'"
            type="button"
            class="lang-btn"
            :disabled="busy"
            @click="emit('openSettings')"
          >
            {{ t("installAllow.openSettings") }}
          </button>
          <button
            type="button"
            class="primary-btn primary-btn--inline"
            :disabled="busy"
            @click="emit('continue')"
          >
            {{ t("installAllow.continue") }}
          </button>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.install-allow-hint {
  margin-top: 0.65rem;
  opacity: 0.78;
  font-size: 0.9em;
}
</style>
