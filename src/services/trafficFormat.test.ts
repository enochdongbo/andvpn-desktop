import { describe, expect, it } from "vitest";
import { formatDataBytes, formatPacketCount, formatRate } from "./trafficFormat";

describe("trafficFormat", () => {
  it("formats byte totals", () => {
    expect(formatDataBytes(0)).toBe("0 B");
    expect(formatDataBytes(512)).toBe("512 B");
    expect(formatDataBytes(2048)).toBe("2.0 KB");
    expect(formatDataBytes(2.5 * 1024 * 1024)).toBe("2.5 MB");
  });

  it("formats rates", () => {
    expect(formatRate(0)).toBe("0 B/s");
    expect(formatRate(800)).toBe("800 B/s");
    expect(formatRate(12_800)).toBe("12.5 KB/s");
    expect(formatRate(2.5 * 1024 * 1024)).toBe("2.50 MB/s");
  });

  it("formats compact packet counts", () => {
    expect(formatPacketCount(24)).toBe("24");
    expect(formatPacketCount(12_500)).toBe("12.5k");
    expect(formatPacketCount(1_200_000)).toBe("1.2M");
    expect(formatPacketCount(Number.NaN)).toBe("—");
  });
});
