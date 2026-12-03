<script setup lang="ts">
import { useI18n } from "vue-i18n";

defineProps<{
  open: boolean;
  title: string;
  body: string;
  confirmLabel: string;
  danger?: boolean;
}>();

const emit = defineEmits<{
  confirm: [];
  cancel: [];
}>();

const { t } = useI18n();
</script>

<template>
  <div
    v-if="open"
    class="picker-backdrop"
    role="presentation"
    @click.self="emit('cancel')"
    @keydown.esc="emit('cancel')"
  >
    <div class="picker-sheet confirm-sheet" role="alertdialog" :aria-label="title">
      <header class="picker-head">
        <h2>{{ title }}</h2>
      </header>
      <div class="confirm-body">
        <p>{{ body }}</p>
        <div class="confirm-actions">
          <button type="button" class="lang-btn" @click="emit('cancel')">
            {{ t("profiles.cancel") }}
          </button>
          <button
            type="button"
            class="primary-btn primary-btn--inline"
            :class="{ danger }"
            @click="emit('confirm')"
          >
            {{ confirmLabel }}
          </button>
        </div>
      </div>
    </div>
  </div>
</template>
