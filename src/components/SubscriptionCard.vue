<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import { describeExpiry, formatExpiry, localeTagFor } from "../services/expiry";

const props = defineProps<{
  /** `null` = no profile imported yet. */
  profileName: string | null;
  expiresAt?: string | null;
  now: number;
}>();

const emit = defineEmits<{ import: [] }>();

const { t, locale } = useI18n();

const info = computed(() => describeExpiry(props.expiresAt, props.now));
const text = computed(() =>
  formatExpiry(info.value, (k, p) => t(k, p ?? {}), localeTagFor(locale.value)),
);
const glyph = computed(() => {
  switch (info.value.kind) {
    case "none":
      return "∞";
    case "expired":
      return "!";
    case "today":
      return "!";
    default:
      return info.value.tone === "warn" ? "!" : "◷";
  }
});
</script>

<template>
  <div
    v-if="profileName"
    class="sub-card"
    :data-tone="info.tone"
    :data-kind="info.kind"
    role="status"
    :aria-label="t('subscription.title')"
  >
    <span class="sub-card__main">
      <span class="sub-card__headline">
        <span class="sub-card__glyph" aria-hidden="true">{{ glyph }}</span>
        {{ text.headline }}
      </span>
      <span class="sub-card__detail">{{ text.detail }}</span>
    </span>
    <span class="sub-card__profile" :title="profileName">{{ profileName }}</span>
  </div>
  <div
    v-else
    class="sub-card sub-card--empty"
    data-tone="muted"
    :aria-label="t('subscription.title')"
  >
    <span class="sub-card__main">
      <span class="sub-card__headline">
        <span class="sub-card__glyph" aria-hidden="true">+</span>
        {{ t("subscription.empty") }}
      </span>
      <span class="sub-card__detail">{{ t("subscription.title") }}</span>
    </span>
    <button type="button" class="sub-card__cta" @click="emit('import')">
      {{ t("subscription.importCta") }}
    </button>
  </div>
</template>