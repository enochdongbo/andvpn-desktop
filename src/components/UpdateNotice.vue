<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import { formatBytes, type DownloadProgress, type UpdatePhase } from "../services/updateState";

const props = defineProps<{
  phase: UpdatePhase;
  version: string;
  notes: string;
  progress: DownloadProgress;
  tunnelActive: boolean;
  errorDetail: string;
}>();

const emit = defineEmits<{
  updateNow: [];
  later: [];
  restart: [];
  retry: [];
}>();

const { t } = useI18n();

const title = computed(() => {
  switch (props.phase) {
    case "available":
      return t("update.availableTitle", { version: props.version });
    case "downloading":
      return t("update.downloadingTitle", { version: props.version });
    case "ready":
      return t("update.readyTitle", { version: props.version });
    case "installing":
      return t("update.installingTitle");
    default:
      return t("update.errorTitle");
  }
});

const percent = computed(() => props.progress.percent);

const progressLabel = computed(() => {
  if (percent.value === null) return t("update.downloading");
  const base = t("update.downloadingPct", { percent: percent.value });
  const { downloaded, total } = props.progress;
  return total ? `${base} · ${formatBytes(downloaded)} / ${formatBytes(total)}` : base;
});
</script>

<template>
  <aside
    class="update-card"
    :class="{ 'update-card--error': phase === 'error' }"
    :role="phase === 'error' ? 'alert' : 'status'"
    aria-live="polite"
    :aria-label="t('update.aria')"
    data-testid="update-notice"
  >
    <header class="update-card__head">
      <span class="update-card__badge" aria-hidden="true">{{ phase === "error" ? "!" : "↑" }}</span>
      <h3 class="update-card__title">{{ title }}</h3>
    </header>

    <template v-if="phase === 'available'">
      <p v-if="notes" class="update-card__notes" data-testid="update-notes">{{ notes }}</p>
      <p v-else class="update-card__text">{{ t("update.availableHint") }}</p>
      <div class="update-card__actions">
        <button
          type="button"
          class="lang-btn"
          data-testid="update-later"
          @click="emit('later')"
        >
          {{ t("update.later") }}
        </button>
        <button
          type="button"
          class="primary-btn primary-btn--inline"
          data-testid="update-now"
          @click="emit('updateNow')"
        >
          {{ t("update.updateNow") }}
        </button>
      </div>
    </template>

    <template v-else-if="phase === 'downloading'">
      <progress
        class="update-card__progress"
        :value="percent ?? undefined"
        max="100"
        :aria-label="t('update.progressAria')"
        data-testid="update-progress"
      />
      <p class="update-card__text" data-testid="update-progress-label">{{ progressLabel }}</p>
    </template>

    <template v-else-if="phase === 'ready'">
      <p class="update-card__text">{{ t("update.readyHint") }}</p>
      <p class="update-card__text update-card__text--warn" v-if="tunnelActive" data-testid="update-tunnel-warning">
        {{ t("update.tunnelWarning") }}
      </p>
      <div class="update-card__actions">
        <button
          type="button"
          class="lang-btn"
          data-testid="update-restart-later"
          @click="emit('later')"
        >
          {{ t("update.later") }}
        </button>
        <button
          type="button"
          class="primary-btn primary-btn--inline"
          data-testid="update-restart"
          @click="emit('restart')"
        >
          {{ t("update.restart") }}
        </button>
      </div>
    </template>

    <template v-else-if="phase === 'installing'">
      <p class="update-card__text">{{ t("update.installingHint") }}</p>
    </template>

    <template v-else>
      <p class="update-card__text" data-testid="update-error-detail">
        {{ t("update.errorHint") }}
        <span v-if="errorDetail" class="update-card__detail">{{ errorDetail }}</span>
      </p>
      <div class="update-card__actions">
        <button type="button" class="lang-btn" data-testid="update-error-dismiss" @click="emit('later')">
          {{ t("update.dismiss") }}
        </button>
        <button
          type="button"
          class="primary-btn primary-btn--inline"
          data-testid="update-retry"
          @click="emit('retry')"
        >
          {{ t("update.retry") }}
        </button>
      </div>
    </template>
  </aside>
</template>
