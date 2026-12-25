import { describe, expect, it } from "vitest";
import { wrapWireGuardConf } from "./configParse";

const conf = (extra: string) =>
  `[Interface]\nPrivateKey = a\n${extra}\n[Peer]\nPublicKey = b\nEndpoint = 1.2.3.4:51830\n`;

describe("WireGuard Plus .conf import", () => {
  it("is recognised by its disguise values", () => {
    const cfg = wrapWireGuardConf(conf("Jc = 5\nS1 = 20\nH1 = 7"));
    expect(cfg.activeProtocol).toBe("AMNEZIAWG");
    expect(cfg.protocols[0]?.displayName).toBe("WireGuard Plus");
  });

  it("leaves a plain WireGuard file alone", () => {
    expect(wrapWireGuardConf(conf("")).activeProtocol).toBe("WIREGUARD");
  });
});
