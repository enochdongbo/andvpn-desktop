<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { toDataURL as qrToDataUrl } from "qrcode";
import type { AndVpnConfig } from "../types/andvpn";
import {
  copyText,
  downloadTextFile,
  profileSharePayload,
} from "../services/profileShare";

const props = defineProps<{
  open: boolean;
  profile: AndVpnConfig | null;
}>();

const emit = defineEmits<{
  close: [];
}>();

const { t } = useI18n();

const qrDataUrl = ref<string | null>(null);
const qrError = ref<string | null>(null);
const flash = ref<string | null>(null);
let flashTimer: ReturnType<typeof setTimeout> | null = null;

const payload = computed(() =>
  props.profile ? profileSharePayload(props.profile) : null,
);

const titleName = computed(
  () => props.profile?.deviceName || props.profile?.deviceId || "",
);

function showFlash(key: string) {
  flash.value = t(key);
  if (flashTimer) clearTimeout(flashTimer);
  flashTimer = setTimeout(() => {
    flash.value = null;
  }, 1600);
}

async function renderQr(uri: string) {
  qrError.value = null;
  qrDataUrl.value = null;
  try {
    qrDataUrl.value = await qrToDataUrl(uri, {
      errorCorrectionLevel: uri.length > 1200 ? "M" : "H",
      margin: 1,
      width: 220,
      color: { dark: "#0f172a", light: "#ffffff" },
    });
  } catch {
    qrError.value = t("share.qrFailed");
  }
}

watch(
  () => [props.open, props.profile?.deviceId, payload.value?.uri] as const,
  ([open, , uri]) => {
    if (!open || !uri) {
      qrDataUrl.value = null;
      qrError.value = null;
      flash.value = null;
      return;
    }
    void renderQr(uri);
  },
  { immediate: true },
);

async function onCopyUri() {
  if (!payload.value) return;
  try {
    await copyText(payload.value.uri);
    showFlash("share.copiedUri");
  } catch {
    showFlash("share.copyFailed");
  }
}

async function onCopyJson() {
  if (!payload.value) return;
  try {
    await copyText(payload.value.configText);
    showFlash("share.copiedJson");
  } catch {
    showFlash("share.copyFailed");
  }
}

function onExport() {
  if (!payload.value) return;
  try {
    downloadTextFile(payload.value.filename, payload.value.json);
    showFlash("share.exported");
  } catch {
    showFlash("share.exportFailed");
  }
}
</script>

<template>
  <div
    v-if="open && profile"
    class="picker-backdrop"
    role="presentation"
    data-testid="share-sheet"
    @click.self="emit('close')"
    @keydown.esc="emit('close')"
  >
    <div class="picker-sheet share-sheet" role="dialog" :aria-label="t('share.title')">
      <header class="picker-head">
        <h2>{{ t("share.title") }}</h2>
        <button type="button" class="picker-done" @click="emit('close')">
          {{ t("qr.close") }}
        </button>
      </header>

      <div class="share-body">
        <p class="share-name" :title="titleName">{{ titleName }}</p>

        <div class="share-qr-wrap" aria-live="polite">
          <img
            v-if="qrDataUrl"
            class="share-qr"
            :src="qrDataUrl"
            :alt="t('share.qrAlt')"
            width="220"
            height="220"
          />
          <p v-else-if="qrError" class="share-status bad">{{ qrError }}</p>
          <p v-else class="share-status">{{ t("share.qrLoading") }}</p>
        </div>

        <p v-if="payload?.qrCrowded" class="share-hint">{{ t("share.qrCrowded") }}</p>

        <div class="share-actions">
          <button
            type="button"
            class="share-action share-action--primary"
            data-testid="share-copy-uri"
            @click="onCopyUri"
          >
            <svg class="share-action__icon" viewBox="0 0 24 24" aria-hidden="true">
              <rect
                x="8"
                y="8"
                width="12"
                height="12"
                rx="2"
                fill="none"
                stroke="currentColor"
                stroke-width="1.7"
              />
              <path
                d="M4 16V6a2 2 0 0 1 2-2h10"
                fill="none"
                stroke="currentColor"
                stroke-width="1.7"
                stroke-linecap="round"
              />
            </svg>
            {{ t("share.copyUri") }}
          </button>
          <button
            type="button"
            class="share-action"
            data-testid="share-copy-json"
            @click="onCopyJson"
          >
            <svg class="share-action__icon" viewBox="0 0 24 24" aria-hidden="true">
              <path
                d="M8 8 4 12l4 4M16 8l4 4-4 4M13 5l-2 14"
                fill="none"
                stroke="currentColor"
                stroke-width="1.7"
                stroke-linecap="round"
                stroke-linejoin="round"
              />
            </svg>
            {{ t("share.copyJson") }}
          </button>
        </div>

        <button
          type="button"
          class="share-export"
          data-testid="share-export"
          @click="onExport"
        >
          {{ t("share.exportFile") }}
        </button>

        <p v-if="flash" class="share-flash" role="status">{{ flash }}</p>
      </div>
    </div>
  </div>
</template>
