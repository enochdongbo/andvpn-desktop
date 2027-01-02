import { describe, expect, it } from "vitest";
import { automaticChoices } from "./offered";

describe("what Automatic tries", () => {
  const ours = "https://vpn.andgroupco.com/api/vpn/config";
  const all = ["V2RAY", "OPENCONNECT", "SOFTETHER"];

  it("skips a type that carries nothing on an AndVPN profile", () => {
    expect(automaticChoices(all, ours, true)).toEqual(["V2RAY", "SOFTETHER"]);
  });

  it("leaves imported files and other builds alone", () => {
    expect(automaticChoices(all, null, true)).toEqual(all);
    expect(automaticChoices(all, ours, false)).toEqual(all);
  });
});
