import { createSSRApp } from "vue";
import { renderToString } from "vue/server-renderer";
import { describe, expect, it } from "vitest";
import { i18n } from "../i18n";
import type { VpnStatusSnapshot } from "../types/andvpn";
import { APP_VERSION } from "../version";
import ConnectView from "./ConnectView.vue";

const connectedStatus: VpnStatusSnapshot = {
  state: "connected",
  protocol: "V2RAY",
  stub: false,
  bytesRx: 1024,
  bytesTx: 2048,
  bytesRxToday: 1024,
  bytesTxToday: 2048,
  packetsRx: null,
  packetsTx: null,
};

async function renderConnectView(status: VpnStatusSnapshot) {
  const app = createSSRApp(ConnectView, {
    status,
    protocol: "V2RAY",
    serverName: "Automatic",
    busy: false,
    duration: "00:01",
    profileName: null,
    expiresAt: null,
    now: 0,
    canConnect: true,
    capability: null,
    configuredProtocolIds: ["V2RAY"],
    appVersion: APP_VERSION,
    windowPinned: false,
    canPinWindow: false,
    windowPinError: null,
  });
  app.use(i18n);
  return renderToString(app);
}

describe("ConnectView traffic details", () => {
  it("omits unsupported packet counts and the public OS-tunnel banner", async () => {
    const html = await renderConnectView(connectedStatus);

    expect(html).not.toContain('class="traffic-packets"');
    expect(html).not.toContain("Live OS tunnel is up.");
  });

  it("shows packet counts when the status provides them, including zero", async () => {
    const html = await renderConnectView({
      ...connectedStatus,
      packetsRx: 12_500,
      packetsTx: 0,
    });

    expect(html.match(/class="traffic-packets"/g)).toHaveLength(2);
    expect(html).toContain("12.5k");
    expect(html).toContain("<strong>0</strong>");
  });
});
