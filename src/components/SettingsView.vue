<script setup lang="ts">
import { LANGUAGES } from "../i18n/languages";
import { computed, nextTick, onMounted, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { localeTagFor } from "../services/expiry";
import {
  SPEED_TEST_ENDPOINTS,
  createDnsServer,
  createRoutingRule,
  loadNetworkSettings,
  noteGeoAssetImport,
  patchNetworkSettings,
  reorderRoutingRules,
  routingRuleCriteria,
  saveNetworkSettings,
  type DnsQueryStrategy,
  type DnsTransport,
  type DomainStrategy,
  type NetworkSettings,
  type RoutingRule,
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
import ReleaseList from "./ReleaseList.vue";
import { IS_STORE } from "../services/edition";
import { hiddenProtocols } from "../services/offered";
import { autoUpdateEnabled, setAutoUpdate } from "../services/updateState";
import { PRIVACY_POLICY_URL, type ProtocolCapability } from "../types/andvpn";
import { setLocale, type AppLocale } from "../i18n";
import { loadTheme, setTheme, type ThemeMode } from "../services/theme";

type SettingsPage =
  | "hub"
  | "tunnel"
  | "dns"
  | "routing"
  | "subscription"
  | "speedTest"
  | "advanced"
  | "language"
  | "appearance"
  | "about";

type HubLink = {
  id: Exclude<SettingsPage, "hub">;
  titleKey: string;
  hintKey: string;
  testId: string;
};

const props = defineProps<{
  capabilities: ProtocolCapability[];
  appVersion: string;
  updatePhase: UpdatePhase;
  lastCheck: LastCheck | null;
}>();

const automaticUpdates = ref(autoUpdateEnabled());
function changeAutomatic(on: boolean) {
  automaticUpdates.value = on;
  setAutoUpdate(on);
}

const emit = defineEmits<{
  openPrivacy: [];
  checkUpdates: [];
  updateNow: [];
  restartForUpdate: [];
}>();

const { t, locale } = useI18n();

const page = ref<SettingsPage>("hub");
const helperStatus = ref<vpnApi.HelperStatusInfo>({
  status: "unavailable",
  label: "Unavailable",
});
const helperBusy = ref(false);
const net = ref<NetworkSettings>(loadNetworkSettings());
const editingRuleId = ref<string | null>(null);
const draftRule = ref<RoutingRule | null>(null);
const geoUrlDraft = ref("");

const networkLinks: HubLink[] = [
  {
    id: "tunnel",
    titleKey: "settings.navTunnel",
    hintKey: "settings.navTunnelHint",
    testId: "settings-nav-tunnel",
  },
  {
    id: "dns",
    titleKey: "settings.navDns",
    hintKey: "settings.navDnsHint",
    testId: "settings-nav-dns",
  },
  {
    id: "routing",
    titleKey: "settings.navRouting",
    hintKey: "settings.navRoutingHint",
    testId: "settings-nav-routing",
  },
  {
    id: "subscription",
    titleKey: "settings.navSubscription",
    hintKey: "settings.navSubscriptionHint",
    testId: "settings-nav-subscription",
  },
  {
    id: "speedTest",
    titleKey: "settings.navSpeedTest",
    hintKey: "settings.navSpeedTestHint",
    testId: "settings-nav-speed-test",
  },
  {
    id: "advanced",
    titleKey: "settings.navAdvanced",
    hintKey: "settings.navAdvancedHint",
    testId: "settings-nav-advanced",
  },
];

const appLinks: HubLink[] = [
  {
    id: "language",
    titleKey: "settings.navLanguage",
    hintKey: "settings.navLanguageHint",
    testId: "settings-nav-language",
  },
  {
    id: "appearance",
    titleKey: "settings.navAppearance",
    hintKey: "settings.navAppearanceHint",
    testId: "settings-nav-appearance",
  },
  {
    id: "about",
    titleKey: "settings.navAbout",
    hintKey: "settings.navAboutHint",
    testId: "settings-nav-about",
  },
];

const themeMode = ref<ThemeMode>(loadTheme());

const pageTitle = computed(() => {
  switch (page.value) {
    case "tunnel":
      return t("settings.navTunnel");
    case "dns":
      return t("settings.navDns");
    case "routing":
      return t("settings.navRouting");
    case "subscription":
      return t("settings.navSubscription");
    case "speedTest":
      return t("settings.navSpeedTest");
    case "advanced":
      return t("settings.navAdvanced");
    case "language":
      return t("settings.navLanguage");
    case "appearance":
      return t("settings.navAppearance");
    case "about":
      return t("settings.navAbout");
    default:
      return t("settings.title");
  }
});

const pageHint = computed(() => {
  switch (page.value) {
    case "tunnel":
      return t("settings.tunnelHint");
    case "dns":
      return t("settings.dnsHint");
    case "routing":
      return t("settings.routingHint");
    case "subscription":
      return t("settings.subscriptionOptsHint");
    case "speedTest":
      return t("settings.speedTestHint");
    case "advanced":
      return t("settings.advancedHint");
    case "language":
      return t("settings.languageHint");
    case "appearance":
      return t("settings.appearanceHint");
    case "about":
      return t("settings.navAboutHint");
    default:
      return t("settings.hubHint");
  }
});

function chooseTheme(mode: ThemeMode) {
  themeMode.value = mode;
  setTheme(mode);
}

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

// The store build lists only what has connected to AndVPN.
const listedCapabilities = computed(() => {
  const hidden = hiddenProtocols("andgroupco.com");
  return props.capabilities.filter((cap) => !hidden.includes(cap.id.toUpperCase()));
});

const privilegesCopy = computed(() => {
  const platform = document.documentElement.dataset.platform;
  if (IS_STORE) return t("settings.privilegesBodyStore");
  if (platform === "macos") return t("settings.privilegesBodyMacos");
  if (platform === "windows") return t("settings.privilegesBodyWindows");
  if (platform === "other") return t("settings.privilegesBodyLinux");
  return t("settings.privilegesBodyOther");
});

// Every page shares one scrolling area. Without this the Mac's web view keeps the
// long menu's position and shows a short page scrolled into nothing.
const scroller = ref<HTMLElement | null>(null);
watch(page, async () => {
  await nextTick();
  if (scroller.value) scroller.value.scrollTop = 0;
});

function openPage(next: Exclude<SettingsPage, "hub">) {
  page.value = next;
}

function goHub() {
  page.value = "hub";
  cancelRuleEdit();
}

function persist(
  patch: Parameters<typeof patchNetworkSettings>[0],
) {
  net.value = patchNetworkSettings(patch, net.value);
}

function replaceRules(rules: RoutingRule[]) {
  persist({ routing: { rules } });
}

function toggleDnsEnabled(id: string, enabled: boolean) {
  persist({
    dns: {
      servers: net.value.dns.servers.map((s) =>
        s.id === id ? { ...s, enabled } : s,
      ),
    },
  });
}

function setDnsTransport(id: string, transport: DnsTransport) {
  persist({
    dns: {
      servers: net.value.dns.servers.map((s) =>
        s.id === id ? { ...s, transport } : s,
      ),
    },
  });
}

function setDnsAddress(id: string, address: string) {
  persist({
    dns: {
      servers: net.value.dns.servers.map((s) =>
        s.id === id ? { ...s, address } : s,
      ),
    },
  });
}

function addDnsServer() {
  persist({
    dns: {
      servers: [...net.value.dns.servers, createDnsServer()],
    },
  });
}

function removeDnsServer(id: string) {
  const next = net.value.dns.servers.filter((s) => s.id !== id);
  if (!next.length) return;
  persist({ dns: { servers: next } });
}

function toggleRuleEnabled(id: string, enabled: boolean) {
  replaceRules(
    net.value.routing.rules.map((r) => (r.id === id ? { ...r, enabled } : r)),
  );
}

function moveRule(id: string, dir: -1 | 1) {
  const idx = net.value.routing.rules.findIndex((r) => r.id === id);
  if (idx < 0) return;
  replaceRules(reorderRoutingRules(net.value.routing.rules, idx, idx + dir));
}

function startNewRule() {
  const rule = createRoutingRule({ name: "", action: "proxy" });
  editingRuleId.value = rule.id;
  draftRule.value = rule;
}

function startEditRule(rule: RoutingRule) {
  editingRuleId.value = rule.id;
  draftRule.value = {
    ...rule,
    geosite: rule.geosite ? [...rule.geosite] : undefined,
    geoip: rule.geoip ? [...rule.geoip] : undefined,
    domains: rule.domains ? [...rule.domains] : undefined,
    ips: rule.ips ? [...rule.ips] : undefined,
  };
}

function cancelRuleEdit() {
  editingRuleId.value = null;
  draftRule.value = null;
}

function splitCsv(raw: string): string[] | undefined {
  const parts = raw
    .split(",")
    .map((s) => s.trim())
    .filter(Boolean);
  return parts.length ? parts : undefined;
}

function joinCsv(list?: string[]): string {
  return list?.join(", ") ?? "";
}

function saveRuleEdit() {
  if (!draftRule.value) return;
  const draft = {
    ...draftRule.value,
    name: draftRule.value.name.trim() || "New rule",
  };
  const exists = net.value.routing.rules.some((r) => r.id === draft.id);
  replaceRules(
    exists
      ? net.value.routing.rules.map((r) => (r.id === draft.id ? draft : r))
      : [...net.value.routing.rules, draft],
  );
  cancelRuleEdit();
}

function removeRule(id: string) {
  replaceRules(net.value.routing.rules.filter((r) => r.id !== id));
  if (editingRuleId.value === id) cancelRuleEdit();
}

function queueGeoImport(kind: "file" | "url" | "download") {
  const detail =
    kind === "url" ? geoUrlDraft.value.trim() || undefined : undefined;
  net.value = saveNetworkSettings(
    noteGeoAssetImport(net.value, kind, detail),
  );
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
</script>

<template>
  <section ref="scroller" class="view settings-view" data-testid="settings-view">
    <header v-if="page === 'hub'" class="settings-hub-head" data-tauri-drag-region>
      <h2 class="section-title" data-tauri-drag-region>{{ t("settings.title") }}</h2>
      <p class="settings-hub-copy" data-tauri-drag-region>{{ t("settings.hubHint") }}</p>
    </header>

    <header v-else class="settings-sub-head" data-tauri-drag-region>
      <button
        type="button"
        class="settings-back"
        data-testid="settings-back"
        @click="goHub"
      >
        <span aria-hidden="true">←</span>
        {{ t("settings.back") }}
      </button>
      <h2 class="section-title" data-tauri-drag-region>{{ pageTitle }}</h2>
      <p class="settings-hub-copy" data-tauri-drag-region>{{ pageHint }}</p>
    </header>

    <template v-if="page === 'hub'">
      <div class="settings-group" data-testid="settings-hub-network">
        <h3 class="settings-group__label">{{ t("settings.groupNetwork") }}</h3>
        <nav class="settings-nav" :aria-label="t('settings.groupNetwork')">
          <button
            v-for="link in networkLinks"
            :key="link.id"
            type="button"
            class="settings-nav__row"
            :data-testid="link.testId"
            @click="openPage(link.id)"
          >
            <span class="settings-nav__text">
              <strong>{{ t(link.titleKey) }}</strong>
              <small>{{ t(link.hintKey) }}</small>
            </span>
            <span class="settings-nav__chevron" aria-hidden="true">›</span>
          </button>
        </nav>
      </div>

      <div class="settings-group" data-testid="settings-hub-app">
        <h3 class="settings-group__label">{{ t("settings.groupApp") }}</h3>
        <nav class="settings-nav" :aria-label="t('settings.groupApp')">
          <button
            v-for="link in appLinks"
            :key="link.id"
            type="button"
            class="settings-nav__row"
            :data-testid="link.testId"
            @click="openPage(link.id)"
          >
            <span class="settings-nav__text">
              <strong>{{ t(link.titleKey) }}</strong>
              <small>{{ t(link.hintKey) }}</small>
            </span>
            <span class="settings-nav__chevron" aria-hidden="true">›</span>
          </button>
        </nav>
      </div>
    </template>

    <div
      v-else-if="page === 'tunnel'"
      class="settings-block"
      data-testid="settings-tunnel"
    >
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
          data-testid="settings-enforce-routes"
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
          data-testid="settings-include-all"
          @change="persist({ tunnel: { includeAllNetworks: ($event.target as HTMLInputElement).checked } })"
        />
      </label>
      <label class="settings-toggle">
        <span>
          <strong>{{ t("settings.includeLocalNetworks") }}</strong>
          <small>{{ t("settings.includeLocalNetworksHint") }}</small>
        </span>
        <input
          type="checkbox"
          :checked="net.tunnel.includeLocalNetworks"
          data-testid="settings-include-local"
          @change="persist({ tunnel: { includeLocalNetworks: ($event.target as HTMLInputElement).checked } })"
        />
      </label>
      <p class="settings-note">{{ t("settings.reconnectNote") }}</p>
    </div>

    <div
      v-else-if="page === 'dns'"
      class="settings-block"
      data-testid="settings-dns"
    >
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
          data-testid="settings-query-strategy"
          @change="persist({ dns: { queryStrategy: ($event.target as HTMLSelectElement).value as DnsQueryStrategy } })"
        >
          <option value="UseIP">UseIP</option>
          <option value="UseIPv4">UseIPv4</option>
          <option value="UseIPv6">UseIPv6</option>
        </select>
      </label>
      <label class="settings-field">
        <span>{{ t("settings.remoteDns") }}</span>
        <input
          type="text"
          :value="net.dns.remoteDns"
          data-testid="settings-remote-dns"
          @change="persist({ dns: { remoteDns: ($event.target as HTMLInputElement).value } })"
        />
      </label>
      <label class="settings-field">
        <span>{{ t("settings.domesticDns") }}</span>
        <input
          type="text"
          :value="net.dns.domesticDns"
          data-testid="settings-domestic-dns"
          @change="persist({ dns: { domesticDns: ($event.target as HTMLInputElement).value } })"
        />
      </label>

      <div class="settings-sub" data-testid="settings-dns-options">
        <h4>{{ t("settings.dnsOptions") }}</h4>
        <label class="settings-toggle">
          <span>
            <strong>{{ t("settings.dnsLog") }}</strong>
            <small>{{ t("settings.dnsLogHint") }}</small>
          </span>
          <input
            type="checkbox"
            :checked="net.dns.options.log"
            @change="persist({ dns: { options: { log: ($event.target as HTMLInputElement).checked } } })"
          />
        </label>
        <label class="settings-toggle">
          <span>
            <strong>{{ t("settings.dnsDisableCache") }}</strong>
            <small>{{ t("settings.dnsDisableCacheHint") }}</small>
          </span>
          <input
            type="checkbox"
            :checked="net.dns.options.disableCache"
            @change="persist({ dns: { options: { disableCache: ($event.target as HTMLInputElement).checked } } })"
          />
        </label>
        <label class="settings-toggle">
          <span>
            <strong>{{ t("settings.dnsDisableFallback") }}</strong>
            <small>{{ t("settings.dnsDisableFallbackHint") }}</small>
          </span>
          <input
            type="checkbox"
            :checked="net.dns.options.disableFallback"
            @change="persist({ dns: { options: { disableFallback: ($event.target as HTMLInputElement).checked } } })"
          />
        </label>
        <label class="settings-toggle">
          <span>
            <strong>{{ t("settings.dnsDisableFallbackIfMatch") }}</strong>
            <small>{{ t("settings.dnsDisableFallbackIfMatchHint") }}</small>
          </span>
          <input
            type="checkbox"
            :checked="net.dns.options.disableFallbackIfMatch"
            @change="persist({ dns: { options: { disableFallbackIfMatch: ($event.target as HTMLInputElement).checked } } })"
          />
        </label>
      </div>

      <div class="settings-sub" data-testid="settings-dns-servers">
        <div class="settings-sub__head">
          <h4>{{ t("settings.dnsServers") }}</h4>
          <button type="button" class="lang-btn" data-testid="settings-dns-add" @click="addDnsServer">
            {{ t("settings.addDnsServer") }}
          </button>
        </div>
        <ul class="settings-list">
          <li v-for="s in net.dns.servers" :key="s.id" class="settings-list__row">
            <label class="settings-list__check">
              <input
                type="checkbox"
                :checked="s.enabled"
                :data-testid="`settings-dns-enable-${s.id}`"
                @change="toggleDnsEnabled(s.id, ($event.target as HTMLInputElement).checked)"
              />
            </label>
            <div class="settings-list__body">
              <input
                type="text"
                class="settings-inline-input"
                :value="s.address"
                :aria-label="t('settings.dnsServers')"
                @change="setDnsAddress(s.id, ($event.target as HTMLInputElement).value)"
              />
              <select
                class="settings-inline-select"
                :value="s.transport"
                @change="setDnsTransport(s.id, ($event.target as HTMLSelectElement).value as DnsTransport)"
              >
                <option value="udp">DoU</option>
                <option value="tcp">TCP</option>
                <option value="doh">DoH</option>
                <option value="dot">DoT</option>
              </select>
            </div>
            <button
              type="button"
              class="settings-list__action"
              :disabled="net.dns.servers.length <= 1"
              @click="removeDnsServer(s.id)"
            >
              {{ t("settings.remove") }}
            </button>
          </li>
        </ul>
      </div>
      <p class="settings-note">{{ t("settings.reconnectNote") }}</p>
    </div>

    <template v-else-if="page === 'routing'">
      <div class="settings-block" data-testid="settings-routing">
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

        <div class="settings-sub" data-testid="settings-routing-rules">
          <div class="settings-sub__head">
            <h4>{{ t("settings.routingRules") }}</h4>
            <button type="button" class="lang-btn" data-testid="settings-rule-add" @click="startNewRule">
              {{ t("settings.addRule") }}
            </button>
          </div>
          <ul class="settings-list">
            <li v-for="(rule, idx) in net.routing.rules" :key="rule.id" class="settings-list__row settings-list__row--stack">
              <div class="settings-list__top">
                <label class="settings-list__check">
                  <input
                    type="checkbox"
                    :checked="rule.enabled"
                    @change="toggleRuleEnabled(rule.id, ($event.target as HTMLInputElement).checked)"
                  />
                </label>
                <div class="settings-list__body">
                  <strong>{{ rule.name }}</strong>
                  <small>{{ routingRuleCriteria(rule) }} · {{ rule.action }}</small>
                </div>
                <div class="settings-list__actions">
                  <button type="button" class="settings-list__action" :disabled="idx === 0" @click="moveRule(rule.id, -1)">↑</button>
                  <button
                    type="button"
                    class="settings-list__action"
                    :disabled="idx === net.routing.rules.length - 1"
                    @click="moveRule(rule.id, 1)"
                  >
                    ↓
                  </button>
                  <button type="button" class="settings-list__action" @click="startEditRule(rule)">{{ t("settings.edit") }}</button>
                  <button type="button" class="settings-list__action" @click="removeRule(rule.id)">{{ t("settings.remove") }}</button>
                </div>
              </div>
            </li>
          </ul>

          <div v-if="draftRule" class="settings-editor" data-testid="settings-rule-editor">
            <h4>{{ t("settings.ruleEditor") }}</h4>
            <label class="settings-field">
              <span>{{ t("settings.ruleName") }}</span>
              <input v-model="draftRule.name" type="text" />
            </label>
            <label class="settings-field">
              <span>{{ t("settings.ruleAction") }}</span>
              <select v-model="draftRule.action">
                <option value="proxy">proxy</option>
                <option value="direct">direct</option>
                <option value="block">block</option>
              </select>
            </label>
            <label class="settings-field">
              <span>{{ t("settings.ruleDomains") }}</span>
              <input
                type="text"
                :value="joinCsv(draftRule.domains)"
                @change="draftRule.domains = splitCsv(($event.target as HTMLInputElement).value)"
              />
            </label>
            <label class="settings-field">
              <span>{{ t("settings.ruleIps") }}</span>
              <input
                type="text"
                :value="joinCsv(draftRule.ips)"
                @change="draftRule.ips = splitCsv(($event.target as HTMLInputElement).value)"
              />
            </label>
            <label class="settings-field">
              <span>{{ t("settings.ruleGeosite") }}</span>
              <input
                type="text"
                :value="joinCsv(draftRule.geosite)"
                @change="draftRule.geosite = splitCsv(($event.target as HTMLInputElement).value)"
              />
            </label>
            <label class="settings-field">
              <span>{{ t("settings.ruleGeoip") }}</span>
              <input
                type="text"
                :value="joinCsv(draftRule.geoip)"
                @change="draftRule.geoip = splitCsv(($event.target as HTMLInputElement).value)"
              />
            </label>
            <label class="settings-field">
              <span>{{ t("settings.rulePort") }}</span>
              <input v-model="draftRule.port" type="text" placeholder="443" />
            </label>
            <label class="settings-field">
              <span>{{ t("settings.ruleProtocol") }}</span>
              <input v-model="draftRule.protocol" type="text" placeholder="http, tls" />
            </label>
            <label class="settings-field">
              <span>{{ t("settings.ruleNetwork") }}</span>
              <input v-model="draftRule.network" type="text" placeholder="tcp, udp" />
            </label>
            <div class="update-row">
              <button type="button" class="primary-btn primary-btn--inline" data-testid="settings-rule-save" @click="saveRuleEdit">
                {{ t("settings.saveRule") }}
              </button>
              <button type="button" class="lang-btn" @click="cancelRuleEdit">{{ t("settings.cancel") }}</button>
            </div>
          </div>
        </div>
      </div>

      <div class="settings-block" data-testid="settings-geo-assets">
        <h3>{{ t("settings.geoAssets") }}</h3>
        <p>{{ t("settings.geoAssetsHint") }}</p>
        <label class="settings-field">
          <span>{{ t("settings.geoSource") }}</span>
          <input
            type="text"
            :value="net.geoAssets.source"
            data-testid="settings-geo-source"
            @change="persist({ geoAssets: { source: ($event.target as HTMLInputElement).value } })"
          />
        </label>
        <label class="settings-field">
          <span>{{ t("settings.geoImportUrl") }}</span>
          <input v-model="geoUrlDraft" type="text" placeholder="https://…" data-testid="settings-geo-url" />
        </label>
        <div class="update-row">
          <button type="button" class="lang-btn" data-testid="settings-geo-file" @click="queueGeoImport('file')">
            {{ t("settings.geoImportFile") }}
          </button>
          <button type="button" class="lang-btn" data-testid="settings-geo-url-btn" @click="queueGeoImport('url')">
            {{ t("settings.geoImportUrlBtn") }}
          </button>
          <button type="button" class="lang-btn" data-testid="settings-geo-download" @click="queueGeoImport('download')">
            {{ t("settings.geoDownload") }}
          </button>
        </div>
        <p v-if="net.geoAssets.statusNote" class="settings-note" data-testid="settings-geo-status">
          {{ net.geoAssets.statusNote }}
        </p>
      </div>
      <p class="settings-note">{{ t("settings.reconnectNote") }}</p>
    </template>

    <div
      v-else-if="page === 'subscription'"
      class="settings-block"
      data-testid="settings-subscription-opts"
    >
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
          data-testid="settings-user-agent"
          @change="persist({ subscription: { userAgent: ($event.target as HTMLSelectElement).value as SubUserAgent } })"
        >
          <option value="andvpn">AndVPN</option>
          <option value="default">{{ t("common.useDefault") }}</option>
          <option value="custom">{{ t("common.custom") }}</option>
          <option value="chrome">Chrome</option>
          <option value="safari">Safari</option>
        </select>
      </label>
      <label v-if="net.subscription.userAgent === 'custom'" class="settings-field">
        <span>{{ t("settings.customUserAgent") }}</span>
        <input
          type="text"
          :value="net.subscription.customUserAgent"
          data-testid="settings-custom-ua"
          @change="persist({ subscription: { customUserAgent: ($event.target as HTMLInputElement).value } })"
        />
      </label>
    </div>

    <div
      v-else-if="page === 'speedTest'"
      class="settings-block"
      data-testid="settings-speed-test"
    >
      <label class="settings-field">
        <span>{{ t("settings.speedMethod") }}</span>
        <select
          :value="net.speedTest.method"
          data-testid="settings-speed-method"
          @change="persist({ speedTest: { method: ($event.target as HTMLSelectElement).value as SpeedTestMethod } })"
        >
          <option value="connection">{{ t("common.connectionMethod") }}</option>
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
        <select
          :value="net.speedTest.endpointKey"
          data-testid="settings-speed-endpoint"
          @change="persist({ speedTest: { endpointKey: ($event.target as HTMLSelectElement).value } })"
        >
          <option v-for="ep in SPEED_TEST_ENDPOINTS" :key="ep.key" :value="ep.key">
            {{ ep.label }}
          </option>
        </select>
      </label>
    </div>

    <div
      v-else-if="page === 'advanced'"
      class="settings-block"
      data-testid="settings-advanced"
    >
      <label class="settings-toggle">
        <span>
          <strong>{{ t("settings.proxyShare") }}</strong>
          <small>{{ t("settings.proxyShareHint") }}</small>
        </span>
        <input
          type="checkbox"
          :checked="net.advanced.proxyShareEnabled"
          data-testid="settings-proxy-share"
          @change="persist({ advanced: { proxyShareEnabled: ($event.target as HTMLInputElement).checked } })"
        />
      </label>
      <label class="settings-field">
        <span>{{ t("settings.proxySharePort") }}</span>
        <input
          type="number"
          min="1024"
          max="65535"
          :value="net.advanced.proxySharePort"
          @change="persist({ advanced: { proxySharePort: Number(($event.target as HTMLInputElement).value) } })"
        />
      </label>
      <label class="settings-toggle">
        <span>
          <strong>{{ t("settings.onDemand") }}</strong>
          <small>{{ t("settings.onDemandHint") }}</small>
        </span>
        <input
          type="checkbox"
          :checked="net.advanced.onDemandEnabled"
          data-testid="settings-on-demand"
          @change="persist({ advanced: { onDemandEnabled: ($event.target as HTMLInputElement).checked } })"
        />
      </label>
    </div>

    <div
      v-else-if="page === 'language'"
      class="settings-block"
      data-testid="settings-language"
    >
      <h3>{{ t("settings.language") }}</h3>
      <p class="settings-hub-copy">{{ t("settings.languageHint") }}</p>
      <div class="lang-row">
        <button
          v-for="language in LANGUAGES"
          :key="language.code"
          type="button"
          class="lang-btn"
          :class="{ active: locale === language.code }"
          :data-testid="`settings-lang-${language.code}`"
          @click="choose(language.code)"
        >
          {{ language.name }}
        </button>
      </div>
    </div>

    <div
      v-else-if="page === 'appearance'"
      class="settings-block"
      data-testid="settings-appearance"
    >
      <h3>{{ t("settings.theme") }}</h3>
      <p class="settings-hub-copy">{{ t("settings.appearanceHint") }}</p>
      <div class="lang-row">
        <button
          type="button"
          class="lang-btn"
          :class="{ active: themeMode === 'system' }"
          data-testid="settings-theme-system"
          @click="chooseTheme('system')"
        >
          {{ t("settings.themeSystem") }}
        </button>
        <button
          type="button"
          class="lang-btn"
          :class="{ active: themeMode === 'dark' }"
          data-testid="settings-theme-dark"
          @click="chooseTheme('dark')"
        >
          {{ t("settings.themeDark") }}
        </button>
        <button
          type="button"
          class="lang-btn"
          :class="{ active: themeMode === 'light' }"
          data-testid="settings-theme-light"
          @click="chooseTheme('light')"
        >
          {{ t("settings.themeLight") }}
        </button>
      </div>
    </div>

    <template v-else-if="page === 'about'">
      <div class="settings-block" data-testid="settings-about">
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

      <div class="settings-block">
        <h3>{{ t("settings.protocols") }}</h3>
        <p>{{ t("settings.protocolsHint") }}</p>
        <ul class="cap-list">
          <li v-for="cap in listedCapabilities" :key="cap.id">
            <strong>{{ cap.displayName }}</strong>
            <span v-if="cap.readiness !== 'untested'" class="cap-ready">{{
              t(`protocol.${cap.readiness}`)
            }}</span>
          </li>
        </ul>
      </div>

      <!-- The helper exists only on Windows. -->
      <div
        v-if="helperStatus.status !== 'unavailable'"
        class="settings-block"
        data-testid="settings-helper"
      >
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
        <p>{{ privilegesCopy }}</p>
      </div>

      <div v-if="!IS_STORE" class="settings-block">
        <label class="settings-toggle">
          <span>
            <strong>{{ t("update.automatic") }}</strong>
            <small>{{ t("update.automaticHint") }}</small>
          </span>
          <input
            type="checkbox"
            :checked="automaticUpdates"
            data-testid="settings-auto-update"
            @change="changeAutomatic(($event.target as HTMLInputElement).checked)"
          />
        </label>
      </div>

      <div class="settings-block" data-testid="settings-updates">
        <h3>{{ t("settings.version") }}</h3>
        <p data-testid="settings-version">AndVPN Desktop v{{ appVersion }}</p>
        <template v-if="!IS_STORE">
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
        </template>
      </div>

      <ReleaseList v-if="!IS_STORE" :installed="appVersion" />
    </template>
  </section>
</template>
