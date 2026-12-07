import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { checkVersion, synchronizeFromCargo, synchronizeVersion } from "./set-version.mjs";

const roots = [];

function createFixture() {
  const root = mkdtempSync(join(tmpdir(), "andvpn-version-"));
  roots.push(root);

  const files = {
    "package.json": JSON.stringify({ name: "andvpn-desktop", version: "0.1.12" }),
    "package-lock.json": JSON.stringify({
      name: "andvpn-desktop",
      version: "0.1.12",
      packages: {
        "": { name: "andvpn-desktop", version: "0.1.12" },
        "node_modules/example": { version: "9.9.9" },
      },
    }),
    "src-tauri/Cargo.toml": '[package]\nname = "andvpn-desktop"\nversion = "0.1.12"\n',
    "src-tauri/Cargo.lock": '[[package]]\nname = "andvpn-desktop"\nversion = "0.1.12"\n',
    "src-tauri/tauri.conf.json": '{\n  "version": "0.1.12",\n  "targets": ["nsis"]\n}\n',
    "src/version.ts": 'export const APP_VERSION = "0.1.12";\n',
    "CHANGELOG.md": "# Changelog\n\n## 0.1.12\n\n- Current release.\n\n## 0.1.11\n\n- Older release.\n",
    "RELEASE_NOTES.md": "## AndVPN Desktop 0.1.12\n\n- Previous release.\n",
  };

  for (const [file, contents] of Object.entries(files)) {
    const path = join(root, file);
    mkdirSync(join(path, ".."), { recursive: true });
    writeFileSync(path, contents);
  }

  return root;
}

afterEach(() => {
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

describe("version synchronization", () => {
  it("updates app metadata and release headings from the Cargo version", () => {
    const root = createFixture();

    const cargoPath = join(root, "src-tauri/Cargo.toml");
    writeFileSync(cargoPath, readFileSync(cargoPath, "utf8").replace("0.1.12", "0.1.13"));
    synchronizeFromCargo(root);

    expect(readFileSync(join(root, "src-tauri/Cargo.toml"), "utf8")).toContain(
      'version = "0.1.13"',
    );
    expect(JSON.parse(readFileSync(join(root, "src-tauri/tauri.conf.json"), "utf8")).version).toBe(
      "0.1.13",
    );
    expect(JSON.parse(readFileSync(join(root, "package.json"), "utf8")).version).toBe("0.1.13");
    const lock = JSON.parse(readFileSync(join(root, "package-lock.json"), "utf8"));
    expect(lock.version).toBe("0.1.13");
    expect(lock.packages[""].version).toBe("0.1.13");
    expect(lock.packages["node_modules/example"].version).toBe("9.9.9");
    expect(readFileSync(join(root, "src-tauri/tauri.conf.json"), "utf8")).toContain(
      '"targets": ["nsis"]',
    );
    expect(readFileSync(join(root, "src/version.ts"), "utf8")).toContain('"0.1.13"');
    expect(readFileSync(join(root, "CHANGELOG.md"), "utf8")).toContain("## 0.1.13");
    expect(readFileSync(join(root, "RELEASE_NOTES.md"), "utf8")).toContain(
      "## AndVPN Desktop 0.1.13",
    );
    expect(readFileSync(join(root, "CHANGELOG.md"), "utf8")).toContain("## 0.1.11");
    expect(checkVersion(root)).toBe("0.1.13");
  });

  it("reports drift instead of letting a mismatched app version pass", () => {
    const root = createFixture();
    synchronizeVersion(root, "0.1.13");

    const configPath = join(root, "src-tauri/tauri.conf.json");
    const config = JSON.parse(readFileSync(configPath, "utf8"));
    config.version = "0.1.12";
    writeFileSync(configPath, JSON.stringify(config, null, 2));

    expect(() => checkVersion(root)).toThrow(
      /Cargo\.toml version 0\.1\.13.*tauri\.conf\.json version 0\.1\.12/,
    );
  });
});
