import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { mkdtemp, mkdir, readFile, readdir, rm, writeFile } from "node:fs/promises";
import os from "node:os";
import path from "node:path";
import { promisify } from "node:util";
import test from "node:test";

const execFileAsync = promisify(execFile);
const repositoryRoot = path.resolve(import.meta.dirname, "..");
const scriptPath = path.join(repositoryRoot, "scripts", "prepare-desktop-release.mjs");
const appVersion = JSON.parse(
  await readFile(path.join(repositoryRoot, "src-tauri", "tauri.conf.json"), "utf8"),
).version;
const versionPattern = appVersion.replaceAll(".", "\\.");

async function createReleaseFixture() {
  const root = await mkdtemp(path.join(os.tmpdir(), "andvpn-release-test-"));
  const artifactRoot = path.join(root, "artifacts");
  const outputRoot = path.join(root, "release-assets");
  const artifacts = {
    "andvpn-windows-x64": ["AndVPN-setup.exe", "AndVPN-setup.exe.sig"],
    "andvpn-macos-x64": [
      "AndVPN.dmg",
      "AndVPN.app.tar.gz",
      "AndVPN.app.tar.gz.sig",
    ],
    "andvpn-macos-arm64": [
      "AndVPN.dmg",
      "AndVPN.app.tar.gz",
      "AndVPN.app.tar.gz.sig",
    ],
    "andvpn-linux-x64": [
      "AndVPN.AppImage",
      "AndVPN.AppImage.sig",
      "AndVPN.deb",
    ],
  };

  for (const [directory, files] of Object.entries(artifacts)) {
    const targetDirectory = path.join(artifactRoot, directory);
    await mkdir(targetDirectory, { recursive: true });
    for (const file of files) {
      await writeFile(
        path.join(targetDirectory, file),
        file.endsWith(".sig") ? `signature-${directory}` : `fixture-${file}`,
      );
    }
  }

  return {
    root,
    artifactRoot,
    outputRoot,
    async run(extraEnv = {}) {
      return execFileAsync(process.execPath, [scriptPath, artifactRoot, outputRoot], {
        cwd: repositoryRoot,
        env: {
          ...process.env,
          GITHUB_REF_NAME: `v${appVersion}`,
          GITHUB_REPOSITORY: "enochdongbo/andvpn-desktop",
          INSTALLER_SIGNED: "false",
          MACOS_NOTARIZED: "true",
          ...extraEnv,
        },
      });
    },
  };
}

test("prepares installers and updater manifest entries for every desktop target", async (t) => {
  const fixture = await createReleaseFixture();
  t.after(() => rm(fixture.root, { recursive: true, force: true }));

  await fixture.run();

  const manifest = JSON.parse(
    await readFile(path.join(fixture.outputRoot, "latest.json"), "utf8"),
  );
  assert.deepEqual(Object.keys(manifest.platforms).sort(), [
    "darwin-aarch64",
    "darwin-x86_64",
    "linux-x86_64",
    "windows-x86_64",
  ]);
  assert.match(
    manifest.platforms["darwin-aarch64"].url,
    new RegExp(`AndVPN_${versionPattern}_arm64\\.app\\.tar\\.gz$`),
  );
  assert.match(
    manifest.platforms["linux-x86_64"].url,
    new RegExp(`AndVPN_${versionPattern}_x64\\.AppImage$`),
  );
  assert.match(manifest.platforms["windows-x86_64"].signature, /signature-andvpn-windows-x64/);

  const assets = await readdir(fixture.outputRoot);
  assert.ok(assets.includes(`AndVPN_${appVersion}_x64.dmg`));
  assert.ok(assets.includes(`AndVPN_${appVersion}_arm64.dmg`));
  assert.ok(assets.includes(`AndVPN_${appVersion}_x64.deb`));
  assert.ok(assets.includes(`AndVPN_${appVersion}_x64.AppImage`));
  assert.ok(assets.includes("SHA256SUMS.txt"));
  const releaseNotes = await readFile(path.join(fixture.root, "RELEASE_NOTES.md"), "utf8");
  assert.match(releaseNotes, /Production — Windows \/ macOS \/ Linux/);
  assert.match(releaseNotes, /Developer ID signed \+ notarized \+ stapled/i);
  assert.match(releaseNotes, /Ubuntu \/ Debian/i);
  assert.doesNotMatch(releaseNotes, /preview DMGs/i);
  assert.doesNotMatch(releaseNotes, /Linux builds are previews/);
  assert.doesNotMatch(releaseNotes, /hostingervps|auto-starts SSH/i);
  assert.doesNotMatch(releaseNotes, /xattr -cr/);
  assert.doesNotMatch(releaseNotes, /Allow-AndVPN-Install/);
});

test("unsigned interim release notes point at Install AndVPN", async (t) => {
  const fixture = await createReleaseFixture();
  t.after(() => rm(fixture.root, { recursive: true, force: true }));

  await fixture.run({ MACOS_NOTARIZED: "false", INSTALLER_SIGNED: "false" });
  const releaseNotes = await readFile(path.join(fixture.root, "RELEASE_NOTES.md"), "utf8");
  assert.match(releaseNotes, /Install AndVPN/i);
  assert.match(releaseNotes, /Continue anyway/i);
  assert.match(releaseNotes, /unsigned interim/i);
  assert.doesNotMatch(releaseNotes, /Allow-AndVPN-Install/);
  assert.doesNotMatch(releaseNotes, /xattr -cr/);
});

test("fails when a required updater signature is absent", async (t) => {
  const fixture = await createReleaseFixture();
  t.after(() => rm(fixture.root, { recursive: true, force: true }));
  await rm(path.join(fixture.artifactRoot, "andvpn-linux-x64", "AndVPN.AppImage.sig"));

  await assert.rejects(fixture.run(), /Missing updater signature AndVPN\.AppImage\.sig/);
});
