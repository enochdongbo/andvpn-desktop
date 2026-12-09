/**
 * Collect signed Tauri updater bundles and public installers for all desktop
 * targets, then write the updater manifest, checksums, and release notes.
 * Usage: node scripts/prepare-desktop-release.mjs <artifact-root> <output-root>
 */
import { createHash } from "node:crypto";
import { createReadStream } from "node:fs";
import { access, copyFile, mkdir, readdir, readFile, writeFile } from "node:fs/promises";
import path from "node:path";

const [artifactRoot, outputRoot] = process.argv.slice(2);
if (!artifactRoot || !outputRoot) {
  throw new Error(
    "Usage: node scripts/prepare-desktop-release.mjs <artifact-root> <output-root>",
  );
}

const tag = process.env.GITHUB_REF_NAME;
const version = tag?.match(/^v(\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)$/)?.[1];
if (!version) {
  throw new Error(
    "Release tags must use vMAJOR.MINOR.PATCH (optionally with a prerelease suffix).",
  );
}

const config = JSON.parse(await readFile("src-tauri/tauri.conf.json", "utf8"));
if (config.version !== version) {
  throw new Error(
    `Release tag v${version} does not match app version ${config.version}.`,
  );
}

async function listFiles(directory) {
  const entries = await readdir(directory, { withFileTypes: true });
  const nested = await Promise.all(
    entries.map(async (entry) => {
      const filePath = path.join(directory, entry.name);
      return entry.isDirectory() ? listFiles(filePath) : [filePath];
    }),
  );
  return nested.flat();
}

function exactlyOne(files, predicate, description) {
  const matches = files.filter((file) => predicate(path.basename(file)));
  if (matches.length !== 1) {
    throw new Error(`Expected exactly one ${description}, found ${matches.length}.`);
  }
  return matches[0];
}

async function readSignature(filePath) {
  try {
    await access(filePath);
  } catch (error) {
    if (error?.code === "ENOENT") {
      throw new Error(`Missing updater signature ${path.basename(filePath)}.`);
    }
    throw error;
  }
  const signature = (await readFile(filePath, "utf8")).trim();
  if (!signature) throw new Error(`Updater signature ${path.basename(filePath)} is empty.`);
  return signature;
}

async function sha256(filePath) {
  const hash = createHash("sha256");
  for await (const chunk of createReadStream(filePath)) {
    hash.update(chunk);
  }
  return hash.digest("hex");
}

async function copyInstaller(files, predicate, description, name) {
  const source = exactlyOne(files, predicate, description);
  const destination = path.join(outputRoot, name);
  await copyFile(source, destination);
  return { source, destination, name };
}

async function copyUpdaterBundle(files, predicate, description, name) {
  const source = exactlyOne(files, predicate, description);
  const signature = await readSignature(`${source}.sig`);
  const destination = path.join(outputRoot, name);
  const signatureName = `${name}.sig`;
  await copyFile(source, destination);
  await writeFile(path.join(outputRoot, signatureName), `${signature}\n`);
  return { signature, source, destination, name, signatureName };
}

async function changelogNotes() {
  try {
    const changelog = await readFile("CHANGELOG.md", "utf8");
    const heading = new RegExp(
      `^## ${version.replaceAll(".", "\\.")}\\s*$`,
      "m",
    ).exec(changelog);
    if (!heading) return "";
    const rest = changelog.slice(heading.index + heading[0].length);
    const next = rest.search(/^## /m);
    return (next === -1 ? rest : rest.slice(0, next)).trim();
  } catch (error) {
    if (error?.code === "ENOENT") return "";
    throw error;
  }
}

await mkdir(outputRoot, { recursive: true });

const windowsFiles = await listFiles(path.join(artifactRoot, "andvpn-windows-x64"));
const macosX64Files = await listFiles(path.join(artifactRoot, "andvpn-macos-x64"));
const macosArm64Files = await listFiles(path.join(artifactRoot, "andvpn-macos-arm64"));
const linuxFiles = await listFiles(path.join(artifactRoot, "andvpn-linux-x64"));

const releaseAssets = [];
const updaterPlatforms = {};

const windowsInstallerName = `AndVPN_${version}_x64-setup.exe`;
const windowsUpdater = await copyUpdaterBundle(
  windowsFiles,
  (name) => name.toLowerCase().endsWith(".exe"),
  "Windows NSIS updater bundle",
  windowsInstallerName,
);
updaterPlatforms["windows-x86_64"] = {
  signature: windowsUpdater.signature,
  url: windowsInstallerName,
};
releaseAssets.push(windowsInstallerName, windowsUpdater.signatureName);

for (const [architecture, files] of [
  ["x64", macosX64Files],
  ["arm64", macosArm64Files],
]) {
  const installerName = `AndVPN_${version}_${architecture}.dmg`;
  await copyInstaller(
    files,
    (name) => name.toLowerCase().endsWith(".dmg"),
    `macOS ${architecture} disk image`,
    installerName,
  );
  const updaterName = `AndVPN_${version}_${architecture}.app.tar.gz`;
  const updater = await copyUpdaterBundle(
    files,
    (name) => name.toLowerCase().endsWith(".app.tar.gz"),
    `macOS ${architecture} updater bundle`,
    updaterName,
  );
  updaterPlatforms[`darwin-${architecture === "x64" ? "x86_64" : "aarch64"}`] = {
    signature: updater.signature,
    url: updaterName,
  };
  releaseAssets.push(installerName, updaterName, updater.signatureName);
}

const linuxAppImageName = `AndVPN_${version}_x64.AppImage`;
const linuxAppImage = await copyUpdaterBundle(
  linuxFiles,
  (name) => name.toLowerCase().endsWith(".appimage"),
  "Linux x64 AppImage updater bundle",
  linuxAppImageName,
);
updaterPlatforms["linux-x86_64"] = {
  signature: linuxAppImage.signature,
  url: linuxAppImageName,
};
releaseAssets.push(linuxAppImageName, linuxAppImage.signatureName);

const linuxDebName = `AndVPN_${version}_x64.deb`;
await copyInstaller(
  linuxFiles,
  (name) => name.toLowerCase().endsWith(".deb"),
  "Linux x64 Debian package",
  linuxDebName,
);
releaseAssets.push(linuxDebName);

// Optional engine sidecars (first-connect download fallback; DMG/NSIS already embed engines).
async function copyEngineSidecars(files, label) {
  for (const file of files) {
    const name = path.basename(file);
    if (!/^engine-(openvpn|xray)-.+\.tar\.gz$/i.test(name)) continue;
    const destination = path.join(outputRoot, name);
    await copyFile(file, destination);
    releaseAssets.push(name);
    console.log(`Included ${label} sidecar ${name}`);
  }
}
await copyEngineSidecars(macosArm64Files, "macOS arm64");
await copyEngineSidecars(macosX64Files, "macOS x64");
await copyEngineSidecars(linuxFiles, "Linux x64");

const notes =
  (await changelogNotes()) ||
  `AndVPN Desktop ${version} is available. See the release page for details.`;
const repository = process.env.GITHUB_REPOSITORY || "enochdongbo/andvpn-desktop";
const releaseUrl = (name) =>
  `https://github.com/${repository}/releases/download/${encodeURIComponent(tag)}/${encodeURIComponent(name)}`;
const manifest = {
  version,
  notes,
  pub_date: new Date().toISOString(),
  platforms: Object.fromEntries(
    Object.entries(updaterPlatforms).map(([platform, artifact]) => [
      platform,
      {
        signature: artifact.signature,
        url: releaseUrl(artifact.url),
      },
    ]),
  ),
};
await writeFile(
  path.join(outputRoot, "latest.json"),
  `${JSON.stringify(manifest, null, 2)}\n`,
);
releaseAssets.push("latest.json");

const checksums = [];
for (const name of [...new Set(releaseAssets)].sort()) {
  checksums.push(`${await sha256(path.join(outputRoot, name))}  ${name}`);
}
await writeFile(path.join(outputRoot, "SHA256SUMS.txt"), `${checksums.join("\n")}\n`);

const windowsDigest = await sha256(windowsUpdater.destination);
const releaseNotes = `# AndVPN Desktop ${tag}

## Production — Windows / macOS / Linux

This release ships production installers for all three desktop platforms.

## Downloads

- **Windows x64** — NSIS installer: \`${windowsInstallerName}\`
- **macOS Intel and Apple Silicon** — DMGs: \`AndVPN_${version}_x64.dmg\`, \`AndVPN_${version}_arm64.dmg\`
- **Linux x64** — AppImage and Debian package: \`${linuxAppImageName}\`, \`${linuxDebName}\`

## Install

### Windows
1. Download **\`${windowsInstallerName}\`**. Already installed? AndVPN updates itself from Settings → **Check for updates**.
2. Run the installer. If SmartScreen appears: **More info → Run anyway**. AndVPN clears download marks in the background and shows **Continue anyway** on first open.
3. Import a multi-protocol **\`.andvpn\`** in **Profiles**, pick a protocol → Connect → approve AndVPN Helper UAC once.

### macOS
${
  process.env.MACOS_NOTARIZED === "true"
    ? `1. Download the DMG for your CPU (\`arm64\` Apple Silicon or \`x64\` Intel).
2. Open the DMG → drag **AndVPN** to **Applications** → open AndVPN.
3. Import your \`.andvpn\` → **Connect** (defaults to **V2Ray** when available — no Homebrew required).`
    : `1. Download the DMG for your CPU (\`arm64\` Apple Silicon or \`x64\` Intel).
2. Open the DMG → double-click **Install AndVPN** (do not open AndVPN.app from the disk image first).
3. Install AndVPN copies the app to Applications, clears download quarantine on that install, and launches AndVPN. Tap **Continue anyway** if shown.
4. If Install AndVPN is blocked once: **Privacy & Security → Open Anyway**, then run Install AndVPN again. Import your \`.andvpn\` → **Connect** (defaults to **V2Ray** when available — no Homebrew required).`
}

### Linux
1. **Ubuntu / Debian:** download \`${linuxDebName}\` → open / double-click to install.
2. **Other distros:** download \`${linuxAppImageName}\` and open it (AndVPN marks +exec on first launch when needed).
3. Import your \`.andvpn\` → **Connect** (defaults to **V2Ray**). Other protocols may prompt via **pkexec** once.

## Protocol status

| Protocol | Windows | macOS | Linux |
|---|---|---|---|
| WireGuard | Ready | Ready (wg-quick + admin) | Ready (wg-quick + pkexec) |
| OpenVPN | Ready (bundled) | Ready (bundled + admin once) | Ready (bundled + pkexec) |
| V2Ray / Xray | Ready (bundled Xray) | Ready (bundled Xray) | Ready (bundled Xray) |
| OpenConnect | Ready | Ready (admin) | Ready (pkexec) |
| IKEv2 / SoftEther | Ready | Planned | Planned |

## Residual OS limits

- **No separate OpenVPN/Xray install** — engines ship inside the app (and as optional \`engine-*.tar.gz\` sidecars). Prefer **V2Ray** when the profile includes it.
- WireGuard / OpenVPN / OpenConnect on macOS/Linux need a **one-time admin** approval (or root/pkexec); **V2Ray** does not.
- IKEv2 and SoftEther remain Windows-ready; macOS/Linux slots are planned.
- V2Ray sets a best-effort system HTTP proxy; some desktop environments may need manual proxy settings.

## Verify

\`\`\`powershell
Get-FileHash .\\${windowsInstallerName} -Algorithm SHA256
\`\`\`

Compare with \`SHA256SUMS.txt\`. \`.sig\` files and \`latest.json\` are used by the in-app updater.

Windows Authenticode: ${
  process.env.INSTALLER_SIGNED === "true"
    ? "**signed** (publisher identity from Azure Trusted Signing or organization PFX)."
    : "**unsigned interim** — SmartScreen More info → Run anyway; AndVPN UI offers **Continue anyway** and clears MOTW in the background. Azure Trusted Signing later (see docs/CODE_SIGNING.md)."
}

macOS Gatekeeper: ${
  process.env.MACOS_NOTARIZED === "true"
    ? "**Developer ID signed + notarized + stapled** — Chrome download → Open DMG → Applications → launch."
    : "**unsigned interim** — open **Install AndVPN** from the DMG (clears quarantine before launch); AndVPN may still show **Continue anyway**. Opening AndVPN.app directly from the DMG can show “damaged”. Paid Apple notarization later (see docs/CODE_SIGNING.md)."
}
`;
await writeFile(
  path.join(path.dirname(path.resolve(outputRoot)), "RELEASE_NOTES.md"),
  releaseNotes,
);

console.log(`Prepared ${releaseAssets.length} release assets; Windows installer SHA-256 ${windowsDigest}.`);
