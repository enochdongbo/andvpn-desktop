import { describe, expect, it } from "vitest";
import { formatDataBytes, formatRate } from "./trafficFormat";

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
});
