<script setup lang="ts">
import { ref } from "vue";
import { useI18n } from "vue-i18n";

defineProps<{
  open: boolean;
  error: string | null;
}>();

const emit = defineEmits<{
  close: [];
  importText: [raw: string, fileName?: string];
  scanQr: [];
}>();

const { t } = useI18n();
const paste = ref("");
const fileInput = ref<HTMLInputElement | null>(null);

async function onFile(ev: Event) {
  const input = ev.target as HTMLInputElement;
  const file = input.files?.[0];
  input.value = "";
  if (!file) return;
  emit("importText", await file.text(), file.name);
}

function applyPaste() {
  emit("importText", paste.value);
}
</script>

<template>
  <div
    v-if="open"
    class="picker-backdrop"
    role="presentation"
    @click.self="emit('close')"
    @keydown.esc="emit('close')"
  >
    <div class="picker-sheet add-sheet" role="dialog" :aria-label="t('import.title')">
      <header class="picker-head">
        <h2>{{ t("import.title") }}</h2>
        <button type="button" class="picker-done" @click="emit('close')">
          {{ t("qr.close") }}
        </button>
      </header>
      <div class="add-body">
        <p v-if="error" class="import-error" role="alert">{{ error }}</p>

        <div class="import-stack">
          <button type="button" class="import-option" data-testid="add-import-file" @click="fileInput?.click()">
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
          <button type="button" class="import-option" @click="emit('scanQr')">
            <svg class="import-option__icon" viewBox="0 0 24 24" aria-hidden="true">
              <path d="M4 8V5a1 1 0 0 1 1-1h3M16 4h3a1 1 0 0 1 1 1v3M20 16v3a1 1 0 0 1-1 1h-3M8 20H5a1 1 0 0 1-1-1v-3" />
              <path d="M7 12h10" />
            </svg>
            <span class="import-option__text">
              <strong>{{ t("import.scanTitle") }}</strong>
              <small>{{ t("import.scanSub") }}</small>
            </span>
          </button>
        </div>

        <div class="import-divider" role="separator">
          <span>{{ t("import.or") }}</span>
        </div>

        <label class="import-label" for="andvpn-quick-paste">{{ t("import.pasteLabel") }}</label>
        <textarea
          id="andvpn-quick-paste"
          v-model="paste"
          class="import-textarea"
          rows="3"
          :placeholder="t('import.pastePlaceholder')"
          spellcheck="false"
        />
        <button type="button" class="primary-btn" :disabled="!paste.trim()" @click="applyPaste">
          {{ t("import.apply") }}
        </button>
      </div>
    </div>
  </div>
</template>
