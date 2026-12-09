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
    class="sub-card mx-auto grid w-full max-w-[28rem] grid-cols-[minmax(0,1fr)_auto] items-center gap-x-[10px] gap-y-[3px] rounded-xl px-3 py-[6px]"
    :data-tone="info.tone"
    :data-kind="info.kind"
    role="status"
    :aria-label="t('subscription.title')"
  >
    <div class="sub-card__heading col-span-full flex min-w-0 items-center justify-between gap-[10px]">
      <span class="sub-card__headline inline-flex items-center gap-[7px] whitespace-nowrap text-[0.88rem] font-bold text-[var(--tone)]">
        <span class="sub-card__glyph inline-grid h-[1.3em] min-w-[1.3em] place-items-center rounded-full bg-[color-mix(in_srgb,var(--tone)_18%,transparent)] text-[0.8em] leading-none" aria-hidden="true">{{ glyph }}</span>
        {{ text.headline }}
      </span>
      <span class="sub-card__profile max-w-[42%] min-w-0 shrink overflow-hidden text-ellipsis whitespace-nowrap text-[0.76rem] font-semibold text-foreground opacity-[0.85]" :title="profileName">{{ profileName }}</span>
    </div>
    <span
      v-if="text.detail"
      class="sub-card__detail col-span-full w-full overflow-hidden text-ellipsis whitespace-nowrap text-center text-[0.74rem] text-muted"
    >{{ text.detail }}</span>
  </div>
  <div
    v-else
    class="sub-card sub-card--empty mx-auto flex w-full max-w-[28rem] items-center justify-between gap-[10px] rounded-xl px-3 py-[6px]"
    data-tone="muted"
    :aria-label="t('subscription.title')"
  >
    <span class="sub-card__main min-w-0 flex flex-col gap-px">
      <span class="sub-card__headline inline-flex items-center gap-[7px] whitespace-nowrap text-[0.88rem] font-bold text-[var(--tone)]">
        <span class="sub-card__glyph inline-grid h-[1.3em] min-w-[1.3em] place-items-center rounded-full bg-[color-mix(in_srgb,var(--tone)_18%,transparent)] text-[0.8em] leading-none" aria-hidden="true">+</span>
        {{ t("subscription.empty") }}
      </span>
      <span class="sub-card__detail overflow-hidden text-ellipsis whitespace-nowrap text-[0.74rem] text-muted">{{ t("subscription.title") }}</span>
    </span>
    <button type="button" class="sub-card__cta shrink-0 rounded-full bg-primary px-[14px] py-[6px] text-[0.78rem] font-semibold text-white" @click="emit('import')">
      {{ t("subscription.importCta") }}
    </button>
  </div>
</template>