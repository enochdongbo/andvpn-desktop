<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import type { UpdatePhase } from "../services/updateState";

const props = defineProps<{
  phase: UpdatePhase;
  version: string;
  visible: boolean;
}>();

const emit = defineEmits<{
  open: [];
  dismiss: [];
}>();

const { t } = useI18n();

const text = computed(() => {
  if (props.phase === "downloading") {
    return t("update.marqueeDownloading", { version: props.version });
  }
  if (props.phase === "ready") {
    return t("update.marqueeReady", { version: props.version });
  }
  return t("update.marqueeAvailable", { version: props.version });
});
</script>

<template>
  <div
    v-if="visible"
    class="update-marquee"
    role="status"
    data-testid="update-marquee"
    data-tauri-drag-region
  >
    <button
      type="button"
      class="update-marquee__track"
      :title="t('update.marqueeTap')"
      @click="emit('open')"
    >
      <span class="update-marquee__scroll">
        <span>{{ text }}</span>
        <span aria-hidden="true">{{ text }}</span>
      </span>
    </button>
    <button
      type="button"
      class="update-marquee__dismiss"
      :aria-label="t('update.later')"
      data-testid="update-marquee-dismiss"
      @click.stop="emit('dismiss')"
    >
      ×
    </button>
  </div>
</template>
