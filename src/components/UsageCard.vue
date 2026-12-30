<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { formatDataBytes } from "../services/trafficFormat";
import {
  EMPTY_USAGE,
  USAGE_PERIODS,
  usageBarLabel,
  usageBars,
  type ProfileUsage,
  type UsageBar,
  type UsagePeriod,
} from "../services/usage";
import { getUsage } from "../services/vpnApi";

const props = defineProps<{ profileId: string; connected: boolean }>();
const { t, locale } = useI18n();

const usage = ref<ProfileUsage>(EMPTY_USAGE);
const period = ref<UsagePeriod>("day");
const selected = ref<number | null>(null);
const now = ref(new Date());

async function refresh() {
  const id = props.profileId;
  try {
    const next = id ? await getUsage(id) : EMPTY_USAGE;
    if (id !== props.profileId) return;
    usage.value = next;
    now.value = new Date();
  } catch (error) {
    console.warn("Usage history could not be read", error);
  }
}

let timer: number | undefined;
onMounted(() => {
  void refresh();
  timer = window.setInterval(() => {
    if (props.connected) void refresh();
  }, 2000);
});
onUnmounted(() => window.clearInterval(timer));
watch(() => [props.profileId, props.connected], () => {
  selected.value = null;
  void refresh();
});
watch(period, () => (selected.value = null));

const bars = computed(() => usageBars(usage.value, period.value, now.value));
const hasData = computed(() => bars.value.some((b) => b.received + b.sent > 0));
const chosen = computed(() => (selected.value == null ? null : (bars.value[selected.value] ?? null)));
const total = (pick: (b: UsageBar) => number) =>
  formatDataBytes(chosen.value ? pick(chosen.value) : bars.value.reduce((sum, b) => sum + pick(b), 0));
const highest = computed(() => Math.max(1, ...bars.value.map((b) => b.received + b.sent)));
const byYear = computed(
  () => bars.value.length > 1 && bars.value[1].start.getFullYear() !== bars.value[0].start.getFullYear()
    && bars.value.every((b) => b.start.getMonth() === 0),
);
const label = (b: UsageBar) => usageBarLabel(b.start, period.value, locale.value, byYear.value);
/** Anything used stays visible, however small beside the highest bar. */
const height = (b: UsageBar) => Math.max(4, (100 * (b.received + b.sent)) / highest.value);
const axis = computed(() => {
  const all = bars.value;
  if (chosen.value) return [label(chosen.value)];
  if (period.value === "week" || all.length < 3) return all.map(label);
  return [label(all[0]), label(all[Math.floor(all.length / 2)]), label(all[all.length - 1])];
});
</script>

<template>
  <div class="usage-card" data-testid="usage-card">
    <div class="usage-card__heading">
      <span>{{ t("usage.title") }}</span>
      <select v-model="period" class="usage-period" data-testid="usage-period" :aria-label="t('usage.title')">
        <option v-for="p in USAGE_PERIODS" :key="p" :value="p">{{ t(`usage.${p}`) }}</option>
      </select>
    </div>
    <p v-if="!hasData" class="usage-empty">{{ t("usage.empty") }}</p>
    <template v-else>
      <div class="usage-totals">
        <div>
          <small><i class="usage-key usage-received"></i>{{ t("connect.received") }}</small>
          <strong data-testid="usage-received">{{ total((b) => b.received) }}</strong>
        </div>
        <div>
          <small><i class="usage-key usage-sent"></i>{{ t("connect.sent") }}</small>
          <strong data-testid="usage-sent">{{ total((b) => b.sent) }}</strong>
        </div>
      </div>
      <div class="usage-chart">
        <button
          v-for="(b, index) in bars"
          :key="b.start.getTime()"
          type="button"
          class="usage-slot"
          :class="{ 'usage-slot--dim': selected != null && selected !== index }"
          :aria-pressed="selected === index"
          :aria-label="`${label(b)}: ${formatDataBytes(b.received)} / ${formatDataBytes(b.sent)}`"
          :title="`${label(b)}: ↓ ${formatDataBytes(b.received)} ↑ ${formatDataBytes(b.sent)}`"
          @click="selected = selected === index ? null : index"
        >
          <span v-if="b.received + b.sent > 0" class="usage-bar" :style="{ height: `${height(b)}%` }">
            <span v-if="b.sent > 0" class="usage-sent" :style="{ flexGrow: b.sent }"></span>
            <span v-if="b.received > 0" class="usage-received" :style="{ flexGrow: b.received }"></span>
          </span>
        </button>
      </div>
      <div class="usage-axis" :class="{ 'usage-axis--one': axis.length === 1 }">
        <span v-for="(text, index) in axis" :key="index">{{ text }}</span>
      </div>
    </template>
  </div>
</template>

<style scoped>
.usage-card {
  width: min(100%, 28rem);
  margin: 6px auto 0;
  padding: 6px 10px 8px;
  border: 1px solid var(--andvpn-hairline);
  border-radius: 12px;
  background: var(--andvpn-panel);
  --usage-received: #3b82f6;
  --usage-sent: #d95926;
}
:global(html[data-theme="light"] .usage-card) {
  --usage-received: #2563eb;
  --usage-sent: #eb6834;
}
.usage-card__heading {
  display: flex;
  align-items: center;
  justify-content: space-between;
  font-size: 0.75rem;
  font-weight: 700;
}
.usage-period {
  border: 0;
  background: transparent;
  color: var(--andvpn-fg);
  font: inherit;
}
.usage-period option {
  background: var(--andvpn-sheet);
}
.usage-empty {
  height: 72px;
  display: grid;
  place-items: center;
  margin: 0;
  color: var(--andvpn-muted);
  font-size: 0.72rem;
}
.usage-totals {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 10px;
  margin: 4px 0 6px;
}
.usage-totals small {
  display: flex;
  align-items: center;
  gap: 5px;
  color: var(--andvpn-muted);
  font-size: 0.66rem;
}
.usage-totals strong {
  font-size: 0.95rem;
}
.usage-key {
  width: 8px;
  height: 8px;
  border-radius: 2px;
}
.usage-received {
  background: var(--usage-received);
}
.usage-sent {
  background: var(--usage-sent);
}
.usage-chart {
  display: flex;
  height: 64px;
  border-bottom: 1px solid var(--andvpn-hairline);
}
.usage-slot {
  flex: 1;
  min-width: 0;
  display: flex;
  align-items: flex-end;
  justify-content: center;
  padding: 0;
  border: 0;
  background: none;
  cursor: pointer;
}
.usage-slot--dim {
  opacity: 0.35;
}
.usage-bar {
  display: flex;
  flex-direction: column;
  gap: 1px;
  width: 72%;
  max-width: 24px;
  border-radius: 3px 3px 0 0;
  overflow: hidden;
}
.usage-axis {
  display: flex;
  justify-content: space-between;
  margin-top: 3px;
  color: var(--andvpn-muted);
  font-size: 0.66rem;
}
.usage-axis--one {
  justify-content: center;
}
</style>
