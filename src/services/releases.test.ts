import { describe, expect, it } from "vitest";
import { parseReleases } from "./releases";

const release = (tag: string, extra: object = {}) => ({
  tag_name: tag,
  published_at: "2026-12-16T15:58:40Z",
  body: "# Title\n\n- **New** thing",
  assets: [{ name: "latest.json" }],
  ...extra,
});

describe("release list", () => {
  it("keeps only what a customer can install, newest first", () => {
    const list = parseReleases([
      release("v0.1.9"),
      release("v0.1.40"),
      release("v0.1.41", { draft: true }),
      release("v0.1.42", { prerelease: true }),
      release("v0.1.43-test.1"),
      release("v0.1.38", { assets: [] }),
    ]);
    expect(list.map((r) => r.version)).toEqual(["0.1.40", "0.1.9"]);
    expect(list[0].date).toBe("2026-12-16");
    expect(list[0].notes).toContain("New thing");
  });

  it("is empty for anything that is not a list", () => {
    expect(parseReleases({ message: "rate limit" })).toEqual([]);
  });
});
