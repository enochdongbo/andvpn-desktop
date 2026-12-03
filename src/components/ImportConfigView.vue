<script setup lang="ts">
import { ref } from "vue";
import { useI18n } from "vue-i18n";
import { decodeQrFromFile } from "../services/qr";
import QrScanner from "./QrScanner.vue";

defineProps<{
  error: string | null;
}>();

const emit = defineEmits<{
  importText: [raw: string, fileName?: string];
}>();

const { t } = useI18n();
const paste = ref("");
const fileInput = ref<HTMLInputElement | null>(null);
const imageInput = ref<HTMLInputElement | null>(null);
const scanning = ref(false);
const localError = ref<string | null>(null);

async function onFile(ev: Event) {
  const input = ev.target as HTMLInputElement;
  const file = input.files?.[0];
  input.value = "";
  if (!file) return;
  localError.value = null;
  emit("importText", await file.text(), file.name);
}

async function onQrImage(ev: Event) {
  const input = ev.target as HTMLInputElement;
  const file = input.files?.[0];
  input.value = "";
  if (!file) return;
  localError.value = null;
  try {
    emit("importText", await decodeQrFromFile(file), "qr-code");
  } catch (err) {
    const key = err instanceof Error ? err.message : "";
    localError.value = key.startsWith("qr.") ? t(key) : t("qr.badImage");
  }
}

function onScanned(text: string) {
  scanning.value = false;
  localError.value = null;
  emit("importText", text, "qr-code");
}

function applyPaste() {
  localError.value = null;
  emit("importText", paste.value);
}
</script>

<template>
  <div class="settings-block import-block">
    <h3>{{ t("import.title") }}</h3>
    <p>{{ t("import.hint") }}</p>

    <p v-if="localError || error" class="import-error" role="alert">
      {{ localError || error }}
    </p>

    <div class="import-stack">
      <button type="button" class="import-option" @click="fileInput?.click()">
        <svg class="import-option__icon" viewBox="0 0 24 24" aria-hidden="true">
          <path d="M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8z" />
          <path d="M14 3v5h5" />
        </svg>
        <span class="import-option__text">
          <strong>{{ t("import.fileTitle") }}</strong>
          <small>{{ t("import.fileSub") }}</small>
        </span>
      </button>
      <input
        ref="fileInput"
        type="file"
        accept=".andvpn,.conf,.ovpn,.json,.txt,text/plain,application/json"
        hidden
        @change="onFile"
      />

      <button type="button" class="import-option" @click="scanning = true">
        <svg class="import-option__icon" viewBox="0 0 24 24" aria-hidden="true">
          <path d="M4 8V5a1 1 0 0 1 1-1h3M16 4h3a1 1 0 0 1 1 1v3M20 16v3a1 1 0 0 1-1 1h-3M8 20H5a1 1 0 0 1-1-1v-3" />
          <path d="M7 12h10" />
        </svg>
        <span class="import-option__text">
          <strong>{{ t("import.scanTitle") }}</strong>
          <small>{{ t("import.scanSub") }}</small>
        </span>
      </button>

      <button type="button" class="import-option" @click="imageInput?.click()">
        <svg class="import-option__icon" viewBox="0 0 24 24" aria-hidden="true">
          <rect x="3.5" y="4.5" width="17" height="15" rx="2" />
          <circle cx="9" cy="10" r="1.6" />
          <path d="m4 17 5-5 4 4 2.5-2.5L20 18" />
        </svg>
        <span class="import-option__text">
          <strong>{{ t("import.imageTitle") }}</strong>
          <small>{{ t("import.imageSub") }}</small>
        </span>
      </button>
      <input
        ref="imageInput"
        type="file"
        accept="image/png,image/jpeg,image/webp,image/bmp,image/gif"
        hidden
        @change="onQrImage"
      />
    </div>

    <div class="import-divider" role="separator">
      <span>{{ t("import.or") }}</span>
    </div>

    <label class="import-label" for="andvpn-paste">{{ t("import.pasteLabel") }}</label>
    <textarea
      id="andvpn-paste"
      v-model="paste"
      class="import-textarea"
      rows="4"
      :placeholder="t('import.pastePlaceholder')"
      spellcheck="false"
    />
    <button
      type="button"
      class="primary-btn"
      :disabled="!paste.trim()"
      @click="applyPaste"
    >
      {{ t("import.apply") }}
    </button>

    <QrScanner v-if="scanning" @result="onScanned" @close="scanning = false" />
  </div>
</template>
