<script setup lang="ts">
/** All published versions, so someone can go back if a new one does not work. */
import { ref } from "vue";
import { useI18n } from "vue-i18n";
import * as vpnApi from "../services/vpnApi";
import { loadReleases, RELEASES_PAGE, type Release } from "../services/releases";

const props = defineProps<{ installed: string }>();
const { t } = useI18n();

const releases = ref<Release[]>([]);
const state = ref<"closed" | "loading" | "open" | "failed">("closed");
const chosen = ref("");
const installing = ref("");
const problem = ref("");

async function open(): Promise<void> {
  state.value = "loading";
  try {
    releases.value = await loadReleases();
    state.value = releases.value.length ? "open" : "failed";
  } catch {
    state.value = "failed";
  }
}

async function install(version: string): Promise<void> {
  installing.value = version;
  problem.value = "";
  try {
    // Installing replaces the app, so the tunnel is closed first.
    await vpnApi.disconnect();
    const { invoke } = await import("@tauri-apps/api/core");
    await invoke("install_release", { version });
    const { relaunch } = await import("@tauri-apps/plugin-process");
    await relaunch();
  } catch (error) {
    problem.value = t("releases.installFailed");
    console.error(error);
  } finally {
    installing.value = "";
  }
}
</script>

<template>
  <div class="settings-block" data-testid="settings-releases">
    <h3>{{ t("releases.title") }}</h3>
    <p>{{ t("releases.hint") }}</p>
    <button
      v-if="state === 'closed' || state === 'loading'"
      type="button"
      class="lang-btn"
      :disabled="state === 'loading'"
      data-testid="settings-releases-open"
      @click="open"
    >
      {{ state === "loading" ? t("releases.loading") : t("releases.show") }}
    </button>
    <template v-if="state === 'failed'">
      <p class="update-status update-status--bad">{{ t("releases.loadFailed") }}</p>
      <div class="update-row">
        <button type="button" class="lang-btn" @click="open">{{ t("update.retry") }}</button>
        <button type="button" class="lang-btn" @click="vpnApi.openExternal(RELEASES_PAGE)">
          {{ t("releases.page") }}
        </button>
      </div>
    </template>
    <ul v-if="state === 'open'" class="cap-list">
      <li v-for="release in releases" :key="release.version">
        <strong>v{{ release.version }}</strong>
        <span class="cap-engine">{{ release.date }}</span>
        <span v-if="release.version === props.installed" class="cap-ready">
          {{ t("releases.installed") }}
        </span>
        <template v-else>
          <button
            v-if="chosen !== release.version"
            type="button"
            class="lang-btn"
            :disabled="installing !== ''"
            @click="chosen = release.version"
          >
            {{ t("releases.installThis") }}
          </button>
          <button
            v-else
            type="button"
            class="primary-btn primary-btn--inline"
            :disabled="installing !== ''"
            @click="install(release.version)"
          >
            {{ installing ? t("releases.installing") : t("releases.confirm") }}
          </button>
        </template>
        <p v-if="chosen === release.version && release.notes" class="update-status--meta">
          {{ release.notes }}
        </p>
      </li>
    </ul>
    <p v-if="problem" class="update-status update-status--bad" role="alert">{{ problem }}</p>
  </div>
</template>
