import { afterEach, describe, expect, it, vi } from "vitest";

let feed: unknown = null;
vi.mock("@tauri-apps/plugin-updater", () => ({ check: async () => feed }));
vi.mock("@tauri-apps/plugin-process", () => ({ relaunch: async () => {} }));

const release = (download: () => Promise<void>) => ({
  version: "9.0.0",
  currentVersion: "0.1.40",
  download,
  install: vi.fn(async () => {}),
  close: async () => {},
});

async function updater() {
  const { useUpdater } = await import("./updater");
  return useUpdater({ isTunnelActive: () => true, disconnectTunnel: async () => {} });
}

const store = new Map<string, string>();
const settle = () => new Promise((done) => setTimeout(done, 20));

describe("automatic updates", () => {
  afterEach(() => {
    store.clear();
    vi.unstubAllGlobals();
  });

  function desktop() {
    vi.stubGlobal("window", { __TAURI_INTERNALS__: {} });
    vi.stubGlobal("localStorage", {
      getItem: (k: string) => store.get(k) ?? null,
      setItem: (k: string, v: string) => void store.set(k, v),
    });
  }

  it("downloads by itself and waits for Restart", async () => {
    desktop();
    const update = release(async () => {});
    feed = update;
    const up = await updater();
    await up.checkNow(false);
    await settle();
    expect(up.phase.value).toBe("ready");
    expect(update.install).not.toHaveBeenCalled();
  });

  it("only offers it when switched off", async () => {
    desktop();
    store.set("andvpn.autoUpdate", "off");
    const download = vi.fn(async () => {});
    feed = release(download);
    const up = await updater();
    await up.checkNow(false);
    await settle();
    expect(up.phase.value).toBe("available");
    expect(download).not.toHaveBeenCalled();
  });

  it("stays quiet when its own download fails", async () => {
    desktop();
    feed = release(async () => {
      throw new Error("offline");
    });
    const up = await updater();
    await up.checkNow(false);
    await settle();
    expect(up.phase.value).toBe("available");
    expect(up.errorDetail.value).toBe("");
  });
});
