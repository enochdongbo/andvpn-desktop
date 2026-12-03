<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import { decodeImageData, decodeQrFromFile } from "../services/qr";

const emit = defineEmits<{
  result: [text: string];
  close: [];
}>();

const { t } = useI18n();
const video = ref<HTMLVideoElement | null>(null);
const error = ref<string | null>(null);
const starting = ref(false);
/** Branded AndVPN consent before getUserMedia — avoids WebView "tauri.localhost" UI. */
const needsConsent = ref(true);
const imageInput = ref<HTMLInputElement | null>(null);

/** Decode at a modest size — plenty for QR and keeps CPU low. */
const SCAN_SIDE = 720;
const SCAN_INTERVAL_MS = 140;

let stream: MediaStream | null = null;
let timer: number | undefined;
let stopped = false;
const work = document.createElement("canvas");

function stop() {
  stopped = true;
  if (timer) window.clearTimeout(timer);
  stream?.getTracks().forEach((track) => track.stop());
  stream = null;
}

function cameraError(err: unknown): string {
  const name = (err as { name?: string })?.name ?? "";
  const message = String((err as { message?: string })?.message ?? err ?? "");
  if (name === "NotAllowedError" || name === "SecurityError") return t("qr.denied");
  if (name === "NotFoundError" || name === "OverconstrainedError" || name === "DevicesNotFoundError") {
    return t("qr.noCamera");
  }
  if (name === "NotReadableError" || name === "TrackStartError" || /in use|busy/i.test(message)) {
    return t("qr.inUse");
  }
  if (name === "AbortError") return t("qr.cameraError");
  return t("qr.cameraError");
}

async function scanOnce(): Promise<void> {
  if (stopped) return;
  const el = video.value;
  if (el && el.readyState >= 2 && el.videoWidth > 0) {
    const scale = Math.min(1, SCAN_SIDE / Math.max(el.videoWidth, el.videoHeight));
    const w = Math.round(el.videoWidth * scale);
    const h = Math.round(el.videoHeight * scale);
    work.width = w;
    work.height = h;
    const ctx = work.getContext("2d", { willReadFrequently: true });
    if (ctx) {
      ctx.drawImage(el, 0, 0, w, h);
      const text = await decodeImageData(ctx.getImageData(0, 0, w, h));
      if (text && !stopped) {
        stop();
        emit("result", text);
        return;
      }
    }
  }
  if (!stopped) timer = window.setTimeout(scanOnce, SCAN_INTERVAL_MS);
}

async function startCamera() {
  needsConsent.value = false;
  error.value = null;
  starting.value = true;
  stopped = false;

  if (!navigator.mediaDevices?.getUserMedia) {
    error.value = t("qr.noCamera");
    starting.value = false;
    return;
  }

  try {
    // Prefer environment camera when present; fall back to any video device.
    let media: MediaStream;
    try {
      media = await navigator.mediaDevices.getUserMedia({
        video: { facingMode: { ideal: "environment" }, width: { ideal: 1280 } },
        audio: false,
      });
    } catch (first) {
      // Retry with unconstrained video — some desktops reject facingMode.
      if ((first as { name?: string })?.name === "OverconstrainedError" ||
          (first as { name?: string })?.name === "NotFoundError") {
        media = await navigator.mediaDevices.getUserMedia({ video: true, audio: false });
      } else {
        throw first;
      }
    }
    if (stopped) {
      media.getTracks().forEach((track) => track.stop());
      return;
    }
    stream = media;
    // Wait a tick so <video> is mounted after consent → scanning UI swap.
    await new Promise<void>((r) => requestAnimationFrame(() => r()));
    const el = video.value;
    if (!el) {
      error.value = t("qr.cameraError");
      starting.value = false;
      media.getTracks().forEach((track) => track.stop());
      return;
    }
    el.srcObject = media;
    await el.play();
    starting.value = false;
    void scanOnce();
  } catch (err) {
    error.value = cameraError(err);
    starting.value = false;
  }
}

onMounted(() => {
  // Stay on consent screen until the user taps Allow — WebView camera is
  // pre-granted in Rust so they never see "http://tauri.localhost".
});

onBeforeUnmount(stop);

/** Fallback / alternative to the camera: decode a QR screenshot or photo. */
async function onImage(ev: Event) {
  const input = ev.target as HTMLInputElement;
  const file = input.files?.[0];
  input.value = "";
  if (!file) return;
  try {
    const text = await decodeQrFromFile(file);
    stop();
    emit("result", text);
  } catch (err) {
    const key = err instanceof Error ? err.message : "";
    error.value = key.startsWith("qr.") ? t(key) : t("qr.badImage");
    needsConsent.value = false;
  }
}

function close() {
  stop();
  emit("close");
}
</script>

<template>
  <div
    class="picker-backdrop"
    role="presentation"
    @click.self="close"
    @keydown.esc="close"
  >
    <div class="picker-sheet qr-sheet" role="dialog" :aria-label="t('qr.title')">
      <header class="picker-head">
        <h2>{{ t("qr.title") }}</h2>
        <button type="button" class="picker-done" @click="close">
          {{ t("qr.close") }}
        </button>
      </header>
      <div class="qr-body">
        <div v-if="needsConsent && !error" class="qr-consent">
          <p class="qr-consent__title">{{ t("qr.consentTitle") }}</p>
          <p class="qr-hint">{{ t("qr.consentBody") }}</p>
          <button type="button" class="connect-btn qr-allow" @click="startCamera">
            {{ t("qr.allowCamera") }}
          </button>
        </div>
        <div v-else-if="!error" class="qr-viewport">
          <video ref="video" class="qr-video" muted playsinline />
          <span class="qr-frame" aria-hidden="true" />
          <p v-if="starting" class="qr-overlay">{{ t("qr.starting") }}</p>
        </div>
        <p v-if="error" class="import-error">{{ error }}</p>
        <p v-else-if="!needsConsent" class="qr-hint">{{ t("qr.hint") }}</p>
        <button type="button" class="lang-btn qr-alt" @click="imageInput?.click()">
          {{ t("qr.uploadInstead") }}
        </button>
        <input
          ref="imageInput"
          type="file"
          accept="image/png,image/jpeg,image/webp,image/bmp,image/gif"
          hidden
          @change="onImage"
        />
      </div>
    </div>
  </div>
</template>
