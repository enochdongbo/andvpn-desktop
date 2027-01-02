import { describe, expect, it } from "vitest";
import { hiddenProtocols } from "./offered";

describe("types left out of the store build", () => {
  const ours = "https://vpn.andgroupco.com/api/vpn/config";

  it("hides them for an AndVPN profile", () => {
    expect(hiddenProtocols(ours, true)).toContain("SOFTETHER");
    expect(hiddenProtocols(ours, true)).not.toContain("V2RAY");
  });

  it("leaves imported files and other builds alone", () => {
    expect(hiddenProtocols(null, true)).toEqual([]);
    expect(hiddenProtocols(ours, false)).toEqual([]);
  });
});
