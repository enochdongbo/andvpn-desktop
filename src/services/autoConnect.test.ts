import { describe, expect, it } from "vitest";
import { connectWithFallback, nextAutoProtocol } from "./autoConnect";

const run = (answers: Record<string, string>, automatic = true) => {
  const tried: string[] = [];
  return connectWithFallback({
    first: "openvpn",
    others: ["OPENVPN", "WIREGUARD", "V2RAY"],
    automatic,
    stopped: () => false,
    connect: async (protocol) => {
      tried.push(protocol);
      return { ok: answers[protocol] === "ok", message: answers[protocol] };
    },
  }).then((end) => ({ ...end, tried }));
};

describe("Automatic", () => {
  it("moves on while a protocol gets no answer", async () => {
    const end = await run({ OPENVPN: "Timed out", V2RAY: "Timed out", WIREGUARD: "ok" });
    expect(end.tried).toEqual(["OPENVPN", "V2RAY", "WIREGUARD"]);
    expect(end.protocol).toBe("WIREGUARD");
  });

  it("stops when the person has to act", async () => {
    const end = await run({ OPENVPN: "Authentication failed" });
    expect(end.tried).toEqual(["OPENVPN"]);
  });

  it("tries only the chosen protocol when off", async () => {
    const end = await run({ OPENVPN: "Timed out" }, false);
    expect(end.tried).toEqual(["OPENVPN"]);
  });

  it("has nothing left once all were tried", () => {
    expect(nextAutoProtocol(["V2RAY"], new Set(["V2RAY"]))).toBeNull();
  });
});
