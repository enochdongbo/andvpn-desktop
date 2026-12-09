<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import { localeTagFor } from "../services/expiry";
import {
  loadNetworkSettings,
  patchNetworkSettings,
  type DnsQueryStrategy,
  type DomainStrategy,
  type NetworkSettings,
  type SpeedTestMethod,
  type SubUserAgent,
} from "../services/networkSettings";
import {
  describeLastCheck,
  formatCheckTime,
  type LastCheck,
  type UpdatePhase,
} from "../services/updateState";
import * as vpnApi from "../services/vpnApi";
import { BASE_URL, PRIVACY_POLICY_URL, type ProtocolCapability } from "../types/andvpn";
import { setLocale, type AppLocale } from "../i18n";

const props = defineProps<{
  capabilities: ProtocolCapability[];
  appVersion: string;
  updatePhase: UpdatePhase;
  lastCheck: LastCheck | null;
}>();

const emit = defineEmits<{
  openPrivacy: [];
  checkUpdates: [];
  updateNow: [];
  restartForUpdate: [];
}>();

const { t, locale } = useI18n();

const helperStatus = ref<vpnApi.HelperStatusInfo>({
  status: "unavailable",
  label: "Unavailable",
});
const helperBusy = ref(false);
const net = ref<NetworkSettings>(loadNetworkSettings());

const helperLabel = computed(() => {
  switch (helperStatus.value.status) {
    case "running":
      return t("settings.helperRunning");
    case "needs_permission":
      return t("settings.helperNeedsPermission");
    default:
      return t("settings.helperUnavailable");
  }
});

function persist(
  patch: Parameters<typeof patchNetworkSettings>[0],
) {
  net.value = patchNetworkSettings(patch, net.value);
}

async function refreshHelper() {
  try {
    helperStatus.value = await vpnApi.getHelperStatus();
  } catch {
    helperStatus.value = { status: "unavailable", label: "Unavailable" };
  }
}

async function grantHelper() {
  helperBusy.value = true;
  try {
    helperStatus.value = await vpnApi.installHelper();
  } catch {
    await refreshHelper();
  } finally {
    helperBusy.value = false;
  }
}

onMounted(() => {
  net.value = loadNetworkSettings();
  void refreshHelper();
});

function choose(next: AppLocale) {
  setLocale(next);
}

function openCompanyWebsite() {
  void vpnApi.openExternal("https://ekddigital.com");
}

const checkBusy = computed(() =>
  ["checking", "downloading", "installing"].includes(props.updatePhase),
);

const statusLine = computed(() => {
  const { key, params } = describeLastCheck(props.lastCheck, props.updatePhase);
  return t(key, params);
});

const lastCheckedAt = computed(() =>
  props.lastCheck
    ? t("update.lastChecked", {
        time: formatCheckTime(props.lastCheck.at, localeTagFor(locale.value)),
      })
    : "",
);

const statusFailed = computed(
  () => props.updatePhase === "error" || props.lastCheck?.result === "error",
);

const checkLabel = computed(() => {
  if (props.updatePhase === "checking") return t("update.checking");
  return statusFailed.value ? t("update.retry") : t("update.check");
});

const dnsSummary = computed(() =>
  net.value.dns.servers
    .filter((s) => s.enabled)
    .map((s) => s.address)
    .join(" · "),
);
</script>

<template>
  <section class="view">
    <h2 class="section-title">{{ t("settings.title") }}</h2>

    <div class="settings-block" data-testid="settings-tunnel">
      <h3>{{ t("settings.tunnel") }}</h3>
      <p>{{ t("settings.tunnelHint") }}</p>
      <label class="settings-toggle">
        <span>
          <strong>{{ t("settings.killSwitch") }}</strong>
          <small>{{ t("settings.killSwitchHint") }}</small>
        </span>
        <input
          type="checkbox"
          :checked="net.tunnel.killSwitch"
          data-testid="settings-kill-switch"
          @change="persist({ tunnel: { killSwitch: ($event.target as HTMLInputElement).checked } })"
        />
      </label>
      <label class="settings-toggle">
        <span>
          <strong>{{ t("settings.enforceRoutes") }}</strong>
          <small>{{ t("settings.enforceRoutesHint") }}</small>
        </span>
        <input
          type="checkbox"
          :checked="net.tunnel.enforceRoutes"
          @change="persist({ tunnel: { enforceRoutes: ($event.target as HTMLInputElement).checked } })"
        />
      </label>
      <label class="settings-toggle">
        <span>
          <strong>{{ t("settings.includeAllNetworks") }}</strong>
          <small>{{ t("settings.includeAllNetworksHint") }}</small>
        </span>
        <input
          type="checkbox"
          :checked="net.tunnel.includeAllNetworks"
          @change="persist({ tunnel: { includeAllNetworks: ($event.target as HTMLInputElement).checked } })"
        />
      </label>
      <p class="settings-note">{{ t("settings.reconnectNote") }}</p>
    </div>

    <div class="settings-block" data-testid="settings-dns">
      <h3>{{ t("settings.dns") }}</h3>
      <p>{{ t("settings.dnsHint") }}</p>
      <label class="settings-toggle">
        <span>
          <strong>{{ t("settings.fakeDns") }}</strong>
        </span>
        <input
          type="checkbox"
          :checked="net.dns.fakeDns"
          @change="persist({ dns: { fakeDns: ($event.target as HTMLInputElement).checked } })"
        />
      </label>
      <label class="settings-toggle">
        <span>
          <strong>{{ t("settings.applyDnsV2Ray") }}</strong>
        </span>
        <input
          type="checkbox"
          :checked="net.dns.applyToV2Ray"
          data-testid="settings-dns-v2ray"
          @change="persist({ dns: { applyToV2Ray: ($event.target as HTMLInputElement).checked } })"
        />
      </label>
      <label class="settings-toggle">
        <span>
          <strong>{{ t("settings.applyDnsOpenVpn") }}</strong>
        </span>
        <input
          type="checkbox"
          :checked="net.dns.applyToOpenVpn"
          @change="persist({ dns: { applyToOpenVpn: ($event.target as HTMLInputElement).checked } })"
        />
      </label>
      <label class="settings-field">
        <span>{{ t("settings.queryStrategy") }}</span>
        <select
          :value="net.dns.queryStrategy"
          @change="persist({ dns: { queryStrategy: ($event.target as HTMLSelectElement).value as DnsQueryStrategy } })"
        >
          <option value="UseIP">UseIP</option>
          <option value="UseIPv4">UseIPv4</option>
          <option value="UseIPv6">UseIPv6</option>
        </select>
      </label>
      <p class="settings-meta">
        <span class="settings-meta__label">{{ t("settings.dnsServers") }}</span>
        {{ dnsSummary || "—" }}
      </p>
    </div>

    <div class="settings-block" data-testid="settings-routing">
      <h3>{{ t("settings.routing") }}</h3>
      <p>{{ t("settings.routingHint") }}</p>
      <label class="settings-field">
        <span>{{ t("settings.domainStrategy") }}</span>
        <select
          :value="net.routing.domainStrategy"
          data-testid="settings-domain-strategy"
          @change="persist({ routing: { domainStrategy: ($event.target as HTMLSelectElement).value as DomainStrategy } })"
        >
          <option value="AsIs">AsIs</option>
          <option value="IPIfNonMatch">IPIfNonMatch</option>
          <option value="IPOnDemand">IPOnDemand</option>
        </select>
      </label>
      <label class="settings-toggle">
        <span>
          <strong>{{ t("settings.manageRules") }}</strong>
          <small>{{ t("settings.manageRulesHint") }}</small>
        </span>
        <input
          type="checkbox"
          :checked="net.routing.manageRules"
          data-testid="settings-manage-rules"
          @change="persist({ routing: { manageRules: ($event.target as HTMLInputElement).checked } })"
        />
      </label>
    </div>

    <div class="settings-block" data-testid="settings-speed-test">
      <h3>{{ t("settings.speedTest") }}</h3>
      <p>{{ t("settings.speedTestHint") }}</p>
      <label class="settings-field">
        <span>{{ t("settings.speedMethod") }}</span>
        <select
          :value="net.speedTest.method"
          @change="persist({ speedTest: { method: ($event.target as HTMLSelectElement).value as SpeedTestMethod } })"
        >
          <option value="connection">Connection</option>
          <option value="tcp">TCP</option>
          <option value="icmp">ICMP</option>
        </select>
      </label>
      <label class="settings-field">
        <span>{{ t("settings.speedTimeout") }}</span>
        <input
          type="number"
          min="1"
          max="10"
          :value="net.speedTest.timeoutSec"
          @change="persist({ speedTest: { timeoutSec: Number(($event.target as HTMLInputElement).value) } })"
        />
      </label>
      <label class="settings-field">
        <span>{{ t("settings.speedConcurrent") }}</span>
        <input
          type="number"
          min="1"
          max="15"
          :value="net.speedTest.concurrent"
          @change="persist({ speedTest: { concurrent: Number(($event.target as HTMLInputElement).value) } })"
        />
      </label>
      <label class="settings-field">
        <span>{{ t("settings.speedEndpoint") }}</span>
        <input
          type="text"
          :value="net.speedTest.endpointKey"
          @change="persist({ speedTest: { endpointKey: ($event.target as HTMLInputElement).value } })"
        />
      </label>
    </div>

    <div class="settings-block" data-testid="settings-subscription-opts">
      <h3>{{ t("settings.subscriptionOpts") }}</h3>
      <p>{{ t("settings.subscriptionOptsHint") }}</p>
      <label class="settings-toggle">
        <span>
          <strong>{{ t("settings.autoUpdate") }}</strong>
        </span>
        <input
          type="checkbox"
          :checked="net.subscription.autoUpdate"
          @change="persist({ subscription: { autoUpdate: ($event.target as HTMLInputElement).checked } })"
        />
      </label>
      <label class="settings-toggle">
        <span>
          <strong>{{ t("settings.showAnnouncements") }}</strong>
        </span>
        <input
          type="checkbox"
          :checked="net.subscription.showAnnouncements"
          @change="persist({ subscription: { showAnnouncements: ($event.target as HTMLInputElement).checked } })"
        />
      </label>
      <label class="settings-toggle">
        <span>
          <strong>{{ t("settings.sendHwid") }}</strong>
        </span>
        <input
          type="checkbox"
          :checked="net.subscription.sendHwid"
          @change="persist({ subscription: { sendHwid: ($event.target as HTMLInputElement).checked } })"
        />
      </label>
      <label class="settings-field">
        <span>{{ t("settings.userAgent") }}</span>
        <select
          :value="net.subscription.userAgent"
          @change="persist({ subscription: { userAgent: ($event.target as HTMLSelectElement).value as SubUserAgent } })"
        >
          <option value="andvpn">AndVPN</option>
          <option value="default">Default</option>
          <option value="chrome">Chrome</option>
          <option value="safari">Safari</option>
        </select>
      </label>
    </div>

    <div class="settings-block">
      <h3>{{ t("settings.protocols") }}</h3>
      <p>{{ t("settings.protocolsHint") }}</p>
      <ul class="cap-list">
        <li v-for="cap in capabilities" :key="cap.id">
          <strong>{{ cap.displayName }}</strong>
          <span class="cap-ready">{{ cap.readiness }}</span>
          <span class="cap-engine">{{ cap.systemEngine }}</span>
        </li>
      </ul>
    </div>

    <div class="settings-block">
      <h3>{{ t("settings.language") }}</h3>
      <p>{{ t("settings.languageHint") }}</p>
      <div class="lang-row">
        <button
          type="button"
          class="lang-btn"
          :class="{ active: locale === 'en' }"
          @click="choose('en')"
        >
          EN
        </button>
        <button
          type="button"
          class="lang-btn"
          :class="{ active: locale === 'zh' }"
          @click="choose('zh')"
        >
          中文
        </button>
        <button
          type="button"
          class="lang-btn"
          :class="{ active: locale === 'fr' }"
          @click="choose('fr')"
        >
          FR
        </button>
      </div>
    </div>

    <div class="settings-block">
      <h3>{{ t("settings.about") }}</h3>
      <p>{{ t("settings.aboutBody") }}</p>
      <button type="button" class="link-row" @click="openCompanyWebsite">
        <span class="link-row__url">{{ t("settings.companyWebsite") }}</span>
        <span class="link-row__cta">{{ t("settings.websiteOpen") }} ↗</span>
      </button>
    </div>

    <div class="settings-block">
      <h3>{{ t("settings.privacy") }}</h3>
      <p>{{ t("settings.privacyHint") }}</p>
      <button type="button" class="link-row" @click="emit('openPrivacy')">
        <span class="link-row__url">{{ PRIVACY_POLICY_URL }}</span>
        <span class="link-row__cta">{{ t("settings.privacyOpen") }} ↗</span>
      </button>
    </div>

    <div class="settings-block" data-testid="settings-helper">
      <h3>{{ t("settings.helper") }}</h3>
      <p>{{ t("settings.helperHint") }}</p>
      <p class="update-status" role="status" data-testid="settings-helper-status">
        {{ helperLabel }}
      </p>
      <p
        v-if="helperStatus.status === 'needs_permission'"
        class="update-status update-status--meta"
      >
        {{ t("settings.helperGrantHint") }}
      </p>
      <div class="update-row">
        <button
          v-if="helperStatus.status === 'needs_permission'"
          type="button"
          class="primary-btn primary-btn--inline"
          :disabled="helperBusy"
          data-testid="settings-helper-grant"
          @click="grantHelper"
        >
          {{ t("settings.helperInstall") }}
        </button>
        <button
          type="button"
          class="lang-btn"
          :disabled="helperBusy"
          data-testid="settings-helper-refresh"
          @click="refreshHelper"
        >
          {{ t("servers.load") }}
        </button>
      </div>
    </div>

    <div class="settings-block">
      <h3>{{ t("settings.privileges") }}</h3>
      <p>{{ t("settings.privilegesBody") }}</p>
    </div>

    <div class="settings-block">
      <h3>{{ t("settings.baseUrl") }}</h3>
      <p>{{ BASE_URL }}</p>
    </div>

    <div class="settings-block" data-testid="settings-updates">
      <h3>{{ t("settings.version") }}</h3>
      <p data-testid="settings-version">AndVPN Desktop v{{ appVersion }}</p>
      <p
        class="update-status"
        :class="{ 'update-status--bad': statusFailed }"
        role="status"
        data-testid="settings-update-status"
      >
        {{ statusLine }}
      </p>
      <p v-if="lastCheckedAt" class="update-status update-status--meta">{{ lastCheckedAt }}</p>
      <div class="update-row">
        <button
          v-if="updatePhase === 'ready'"
          type="button"
          class="primary-btn primary-btn--inline"
          data-testid="settings-restart"
          @click="emit('restartForUpdate')"
        >
          {{ t("update.restartNow") }}
        </button>
        <button
          v-else-if="updatePhase === 'available'"
          type="button"
          class="primary-btn primary-btn--inline"
          data-testid="settings-update-now"
          @click="emit('updateNow')"
        >
          {{ t("update.updateNowShort") }}
        </button>
        <button
          v-else
          type="button"
          class="lang-btn"
          :disabled="checkBusy"
          data-testid="settings-check-updates"
          @click="emit('checkUpdates')"
        >
          {{ checkLabel }}
        </button>
      </div>
    </div>
  </section>
</template>
