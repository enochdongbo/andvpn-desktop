<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { describeExpiry, formatExpiry, localeTagFor } from "../services/expiry";
import {
  maskHost,
  profileProbeTarget,
  profileProtoTag,
} from "../services/profiles";
import type { AndVpnConfig } from "../types/andvpn";
import ImportConfigView from "./ImportConfigView.vue";
import ShareProfileSheet from "./ShareProfileSheet.vue";

export type PingUi =
  | { status: "idle" }
  | { status: "loading" }
  | { status: "ok"; ms: number }
  | { status: "fail"; message: string };

export type ProfileSort = "default" | "name" | "ping";

const SORT_ORDER: ProfileSort[] = ["default", "name", "ping"];
const SORT_STORAGE_KEY = "andvpn.profiles.sort";

function loadSort(): ProfileSort {
  try {
    const raw = localStorage.getItem(SORT_STORAGE_KEY);
    if (raw === "name" || raw === "ping" || raw === "default") return raw;
  } catch {
    /* ignore */
  }
  return "default";
}

const props = defineProps<{
  profiles: AndVpnConfig[];
  activeId: string | null;
  /** True while the active profile owns a live / starting tunnel. */
  tunnelUp: boolean;
  importError: string | null;
  now: number;
  /** deviceId → ping UI state (owned by parent so Ping All can drive it). */
  pings: Record<string, PingUi>;
  pingingAll: boolean;
}>();

const emit = defineEmits<{
  select: [id: string];
  remove: [id: string];
  rename: [id: string, name: string];
  ping: [id: string];
  pingAll: [];
  importText: [raw: string, fileName?: string];
}>();

const { t, locale } = useI18n();

const sortBy = ref<ProfileSort>(loadSort());
const editingId = ref<string | null>(null);
const draftName = ref("");
const renameError = ref<string | null>(null);
const shareProfile = ref<AndVpnConfig | null>(null);

watch(sortBy, (next) => {
  try {
    localStorage.setItem(SORT_STORAGE_KEY, next);
  } catch {
    /* ignore */
  }
});

function cycleSort() {
  const i = SORT_ORDER.indexOf(sortBy.value);
  sortBy.value = SORT_ORDER[(i + 1) % SORT_ORDER.length] ?? "default";
}

function sortLabel(mode: ProfileSort): string {
  switch (mode) {
    case "name":
      return t("profiles.sortName");
    case "ping":
      return t("profiles.sortPing");
    default:
      return t("profiles.sortDefault");
  }
}

function pingRank(id: string): number {
  const p = props.pings[id];
  if (p?.status === "ok") return p.ms;
  if (p?.status === "fail") return Number.POSITIVE_INFINITY - 1;
  if (p?.status === "loading") return Number.POSITIVE_INFINITY - 2;
  return Number.POSITIVE_INFINITY;
}

const sortedProfiles = computed(() => {
  const list = [...props.profiles];
  if (sortBy.value === "name") {
    list.sort((a, b) =>
      (a.deviceName || a.deviceId).localeCompare(b.deviceName || b.deviceId, undefined, {
        sensitivity: "base",
      }),
    );
  } else if (sortBy.value === "ping") {
    list.sort((a, b) => {
      const d = pingRank(a.deviceId) - pingRank(b.deviceId);
      if (d !== 0) return d;
      return (a.deviceName || a.deviceId).localeCompare(b.deviceName || b.deviceId, undefined, {
        sensitivity: "base",
      });
    });
  }
  return list;
});

function expiryText(cfg: AndVpnConfig): { tone: string; text: string } {
  const info = describeExpiry(cfg.expiresAt, props.now);
  const text = formatExpiry(info, (k, p) => t(k, p ?? {}), localeTagFor(locale.value));
  // One clear line — never “No expiry · Lifetime access…”.
  return { tone: info.tone, text: text.headline };
}

function metaLine(cfg: AndVpnConfig): { host: string | null; expiry: { tone: string; text: string } } {
  const probe = profileProbeTarget(cfg);
  return {
    host: probe ? `${maskHost(probe.host)}:${probe.port}` : null,
    expiry: expiryText(cfg),
  };
}

function isConnectedProfile(id: string): boolean {
  return props.tunnelUp && id === props.activeId;
}

function renameBlockedReason(id: string): string | null {
  if (!isConnectedProfile(id)) return null;
  return t("profiles.renameBlocked");
}

function startRename(cfg: AndVpnConfig) {
  if (renameBlockedReason(cfg.deviceId)) return;
  editingId.value = cfg.deviceId;
  draftName.value = cfg.deviceName || cfg.deviceId;
  renameError.value = null;
}

function cancelRename() {
  editingId.value = null;
  draftName.value = "";
  renameError.value = null;
}

function commitRename(id: string) {
  const name = draftName.value.trim();
  if (!name) {
    renameError.value = t("profiles.renameEmpty");
    return;
  }
  const blocked = renameBlockedReason(id);
  if (blocked) {
    renameError.value = blocked;
    return;
  }
  emit("rename", id, name);
  cancelRename();
}

function pingLabel(id: string): string {
  const p = props.pings[id];
  if (!p || p.status === "idle") return t("profiles.ping");
  if (p.status === "loading") return "…";
  if (p.status === "ok") return `${p.ms}ms`;
  return t("profiles.pingFail");
}

function pingTone(id: string): string {
  const p = props.pings[id];
  if (!p) return "idle";
  return p.status;
}

function pingTitle(id: string): string {
  const p = props.pings[id];
  if (p?.status === "fail") return p.message;
  if (p?.status === "ok") return `${p.ms} ms`;
  return t("profiles.ping");
}

const localCount = computed(() => props.profiles.length);
</script>

<template>
  <section class="view profiles-view">
    <div class="profiles-head">
      <h2 class="section-title profiles-title">{{ t("profiles.title") }}</h2>
      <div class="profiles-toolbar">
        <button
          type="button"
          class="profiles-sort"
          data-testid="profiles-sort"
          :title="t('profiles.sortHint')"
          @click="cycleSort"
        >
          {{ t("profiles.sortBy", { mode: sortLabel(sortBy) }) }}
        </button>
        <button
          type="button"
          class="profiles-ping-all"
          data-testid="profiles-ping-all"
          :disabled="pingingAll || profiles.length === 0"
          @click="emit('pingAll')"
        >
          {{ pingingAll ? t("profiles.pinging") : t("profiles.pingAll") }}
        </button>
      </div>
      <div class="profiles-group-row">
        <span class="profiles-group">{{ t("profiles.localGroup", { n: localCount }) }}</span>
      </div>
    </div>

    <div v-if="profiles.length === 0" class="settings-block">
      <p>{{ t("profiles.empty") }}</p>
    </div>

    <ul v-else class="profile-list" data-testid="profile-list">
      <li
        v-for="cfg in sortedProfiles"
        :key="cfg.deviceId"
        class="profile-row"
        :class="{ active: cfg.deviceId === activeId }"
        data-testid="profile-row"
      >
        <button
          type="button"
          class="profile-select"
          :aria-pressed="cfg.deviceId === activeId"
          :aria-label="`${t('profiles.use')}: ${cfg.deviceName || cfg.deviceId}`"
          @click="emit('select', cfg.deviceId)"
        >
          <span class="profile-proto" aria-hidden="true">{{ profileProtoTag(cfg) }}</span>
          <span class="profile-body">
            <template v-if="editingId === cfg.deviceId">
              <span class="profile-rename-row" @click.stop>
                <input
                  v-model="draftName"
                  class="profile-rename-input"
                  type="text"
                  maxlength="64"
                  :aria-label="t('profiles.rename')"
                  @keydown.enter.prevent="commitRename(cfg.deviceId)"
                  @keydown.escape.prevent="cancelRename"
                />
                <button type="button" class="profile-icon-btn" @click="commitRename(cfg.deviceId)">
                  {{ t("profiles.renameSave") }}
                </button>
                <button type="button" class="profile-icon-btn muted" @click="cancelRename">
                  {{ t("profiles.cancel") }}
                </button>
              </span>
              <span v-if="renameError" class="profile-rename-err">{{ renameError }}</span>
            </template>
            <template v-else>
              <span class="profile-name-row">
                <span class="profile-name">{{ cfg.deviceName || cfg.deviceId }}</span>
                <span
                  v-if="cfg.deviceId === activeId"
                  class="profile-active-dot"
                  :title="t('profiles.active')"
                />
              </span>
              <!-- V2Box: one muted host:port line; expiry only when not lifetime -->
              <span class="profile-meta">
                <span v-if="metaLine(cfg).host">{{ metaLine(cfg).host }}</span>
                <span
                  v-else-if="metaLine(cfg).expiry.tone !== 'muted'"
                  class="profile-expiry-chip"
                  :data-tone="metaLine(cfg).expiry.tone"
                >{{ metaLine(cfg).expiry.text }}</span>
                <span
                  v-else
                  class="profile-expiry-chip"
                  data-tone="muted"
                >{{ metaLine(cfg).expiry.text }}</span>
              </span>
            </template>
          </span>
          <button
            type="button"
            class="profile-ping"
            :data-tone="pingTone(cfg.deviceId)"
            :title="pingTitle(cfg.deviceId)"
            :disabled="pings[cfg.deviceId]?.status === 'loading' || pingingAll"
            @click.stop="emit('ping', cfg.deviceId)"
          >
            {{ pingLabel(cfg.deviceId) }}
          </button>
        </button>

        <div class="profile-actions">
          <button
            type="button"
            class="profile-icon-btn"
            :disabled="!!renameBlockedReason(cfg.deviceId)"
            :title="renameBlockedReason(cfg.deviceId) ?? t('profiles.rename')"
            :aria-label="t('profiles.rename')"
            @click.stop="startRename(cfg)"
          >
            ✎
          </button>
          <button
            type="button"
            class="profile-icon-btn"
            data-testid="profile-share"
            :title="t('share.title')"
            :aria-label="`${t('share.title')}: ${cfg.deviceName || cfg.deviceId}`"
            @click.stop="shareProfile = cfg"
          >
            <svg class="profile-share-icon" viewBox="0 0 24 24" aria-hidden="true">
              <path
                d="M4 12v6a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-6"
                fill="none"
                stroke="currentColor"
                stroke-width="1.8"
                stroke-linecap="round"
              />
              <path
                d="M12 4v11M8 8l4-4 4 4"
                fill="none"
                stroke="currentColor"
                stroke-width="1.8"
                stroke-linecap="round"
                stroke-linejoin="round"
              />
            </svg>
          </button>
          <button
            type="button"
            class="profile-icon-btn danger"
            :aria-label="`${t('profiles.remove')}: ${cfg.deviceName || cfg.deviceId}`"
            :title="t('profiles.remove')"
            @click.stop="emit('remove', cfg.deviceId)"
          >
            ×
          </button>
        </div>
      </li>
    </ul>

    <ImportConfigView
      :error="importError"
      @import-text="(raw, name) => emit('importText', raw, name)"
    />

    <ShareProfileSheet
      :open="!!shareProfile"
      :profile="shareProfile"
      @close="shareProfile = null"
    />
  </section>
</template>
