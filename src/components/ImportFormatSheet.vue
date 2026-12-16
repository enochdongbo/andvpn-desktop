<script setup lang="ts">
import { ref, watch } from "vue";
import type { ImportFormatChoice } from "../services/importPolicy";

const props = defineProps<{
  open: boolean;
  fileName: string;
  choices: ImportFormatChoice[];
}>();

const emit = defineEmits<{
  confirm: [format: string];
  cancel: [];
}>();

const selected = ref(props.choices[0]?.id ?? "andvpn");
watch(
  () => props.choices,
  (choices) => {
    selected.value = choices[0]?.id ?? "andvpn";
  },
);
</script>

<template>
  <div
    v-if="open"
    class="picker-backdrop"
    role="presentation"
    @click.self="emit('cancel')"
    @keydown.esc="emit('cancel')"
  >
    <div class="picker-sheet confirm-sheet" role="dialog" :aria-label="`Open ${fileName}`">
      <header class="picker-head">
        <h2>How should this file open?</h2>
      </header>
      <div class="confirm-body">
        <p>{{ fileName }}</p>
        <div class="import-format-options" role="radiogroup" aria-label="File format">
          <label v-for="choice in choices" :key="choice.id" class="import-format-option">
            <input v-model="selected" type="radio" name="import-format" :value="choice.id" />
            <span>{{ choice.label }}</span>
          </label>
        </div>
        <div class="confirm-actions">
          <button type="button" class="lang-btn" @click="emit('cancel')">Cancel</button>
          <button type="button" class="primary-btn primary-btn--inline" @click="emit('confirm', selected)">
            Open selected format
          </button>
        </div>
      </div>
    </div>
  </div>
</template>
