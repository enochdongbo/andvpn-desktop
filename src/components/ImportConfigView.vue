<script setup lang="ts">
import { ref } from "vue";
import { useI18n } from "vue-i18n";

defineProps<{
  hasConfig: boolean;
  deviceLabel: string | null;
  error: string | null;
}>();

const emit = defineEmits<{
  importText: [raw: string, fileName?: string];
  clear: [];
}>();

const { t } = useI18n();
const paste = ref("");
const fileInput = ref<HTMLInputElement | null>(null);

function openFilePicker() {
  fileInput.value?.click();
}

async function onFile(ev: Event) {
  const input = ev.target as HTMLInputElement;
  const file = input.files?.[0];
  if (!file) return;
  const text = await file.text();
  emit("importText", text, file.name);
  input.value = "";
}

function applyPaste() {
  emit("importText", paste.value);
}
</script>

<template>
  <div class="settings-block import-block">
    <h3>{{ t("import.title") }}</h3>
    <p>{{ t("import.hint") }}</p>

    <p v-if="hasConfig" class="import-status">
      {{ t("import.loaded", { name: deviceLabel || "—" }) }}
      <button type="button" class="link-btn" @click="emit('clear')">
        {{ t("import.clear") }}
      </button>
    </p>

    <p v-if="error" class="import-error">{{ error }}</p>

    <div class="import-actions">
      <button type="button" class="lang-btn" @click="openFilePicker">
        {{ t("import.chooseFile") }}
      </button>
      <input
        ref="fileInput"
        type="file"
        accept=".andvpn,.conf,.json,text/plain,application/json"
        hidden
        @change="onFile"
      />
    </div>

    <label class="import-label" for="andvpn-paste">{{ t("import.pasteLabel") }}</label>
    <textarea
      id="andvpn-paste"
      v-model="paste"
      class="import-textarea"
      rows="5"
      :placeholder="t('import.pastePlaceholder')"
      spellcheck="false"
    />
    <button type="button" class="lang-btn active" :disabled="!paste.trim()" @click="applyPaste">
      {{ t("import.apply") }}
    </button>
  </div>
</template>
