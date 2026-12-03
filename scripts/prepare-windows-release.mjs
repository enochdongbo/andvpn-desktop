/**
 * Rename the Windows NSIS artifact, copy its minisign `.sig`, and write
 * `latest.json` (Tauri updater manifest), checksums and release notes.
 * Usage: node scripts/prepare-windows-release.mjs <artifact-root> <output-root>
 */
import { createHash } from "node:crypto";
import { createReadStream } from "node:fs";
import { access, copyFile, mkdir, readdir, readFile, writeFile } from "node:fs/promises";
import path from "node:path";

const [artifactRoot, outputRoot] = process.argv.slice(2);
if (!artifactRoot || !outputRoot) {
  throw new Error(
    "Usage: node scripts/prepare-windows-release.mjs <artifact-root> <output-root>",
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

async function sha256(filePath) {
  const hash = createHash("sha256");
  for await (const chunk of createReadStream(filePath)) {
    hash.update(chunk);
  }
  return hash.digest("hex");
}

await mkdir(outputRoot, { recursive: true });

const files = await listFiles(path.join(artifactRoot, "andvpn-windows-x64"));
const exes = files.filter((p) => path.basename(p).toLowerCase().endsWith(".exe"));
if (exes.length !== 1) {
  throw new Error(`Expected exactly one Windows .exe, found ${exes.length}.`);
}

const installerName = `AndVPN_${version}_x64-setup.exe`;
const dest = path.join(outputRoot, installerName);
await copyFile(exes[0], dest);

// Updater signature (minisign) produced by `tauri build` / `tauri signer sign`.
const sigSource = `${exes[0]}.sig`;
await access(sigSource).catch(() => {
  throw new Error(
    `Missing updater signature ${path.basename(sigSource)} — is TAURI_SIGNING_PRIVATE_KEY set?`,
  );
});
const signature = (await readFile(sigSource, "utf8")).trim();
if (!signature) {
  throw new Error("The updater signature file is empty.");
}
const sigName = `${installerName}.sig`;
await writeFile(path.join(outputRoot, sigName), `${signature}\n`);

/** Plain-language notes for this version from CHANGELOG.md (empty if missing). */
async function changelogNotes() {
  try {
    const changelog = await readFile("CHANGELOG.md", "utf8");
    const heading = new RegExp(`^## ${version.replaceAll(".", "\\.")}\\s*$`, "m").exec(
      changelog,
    );
    if (!heading) return "";
    const rest = changelog.slice(heading.index + heading[0].length);
    const next = rest.search(/^## /m);
    return (next === -1 ? rest : rest.slice(0, next)).trim();
  } catch {
    return "";
  }
}

const repository = process.env.GITHUB_REPOSITORY || "enochdongbo/andvpn-desktop";
const manifest = {
  version,
  notes:
    (await changelogNotes()) ||
    `AndVPN Desktop ${version} is available. See the release page for details.`,
  pub_date: new Date().toISOString(),
  platforms: {
    "windows-x86_64": {
      signature,
      url: `https://github.com/${repository}/releases/download/${encodeURIComponent(tag)}/${encodeURIComponent(installerName)}`,
    },
  },
};
await writeFile(
  path.join(outputRoot, "latest.json"),
  `${JSON.stringify(manifest, null, 2)}\n`,
);

const checksums = [];
for (const name of [installerName, sigName, "latest.json"].sort()) {
  checksums.push(`${await sha256(path.join(outputRoot, name))}  ${name}`);
}
await writeFile(path.join(outputRoot, "SHA256SUMS.txt"), `${checksums.join("\n")}\n`);
const digest = await sha256(dest);

const notes = `# AndVPN Desktop ${tag}

Windows-first slim client (orchestrator only). **VPN engines are not bundled** — install the system/optional binary for each protocol you use.

## Install

1. Download **\`${installerName}\`** from this release. (Already installed? AndVPN updates itself: Settings → **Check for updates**, or accept the in-app prompt.)
2. Run the installer (Windows x64). WebView2 Runtime is required (usually already present on Windows 10/11).
3. Install engines as needed (honest error if missing):
   - [WireGuard for Windows](https://www.wireguard.com/install/)
   - **[OpenVPN Community](https://openvpn.net/community-downloads/)** (not OpenVPN Connect) → \`openvpn.exe\`
   - [Xray-core](https://github.com/XTLS/Xray-core/releases) → \`xray.exe\` on PATH / Program Files\\\\Xray
   - SoftEther VPN Client → \`vpncmd.exe\`
   - OpenConnect CLI → \`openconnect.exe\`
   - IKEv2 uses built-in Windows RAS (no extra install)
4. Open the AndVPN dashboard, download your multi-protocol **\`.andvpn\`** config, and import it in **Profiles** (file, paste, QR scan, or QR image).
5. Pick a protocol → Connect → approve UAC when prompted.

## Protocol matrix (Windows)

| Protocol | Backend | Engine |
|---|---|---|
| WireGuard | Ready | \`wireguard.exe\` (system) |
| OpenVPN | Ready | OpenVPN Community \`openvpn.exe\` |
| V2Ray/Xray | Ready | optional \`xray.exe\` / \`v2ray.exe\` (JSON or \`vmess://\`) |
| IKEv2/IPSec | Ready | Windows RAS (\`Add-VpnConnection\` + \`rasdial\`) |
| SoftEther | Ready | SoftEther Client \`vpncmd.exe\` |
| OpenConnect | Ready | optional \`openconnect.exe\` + non-interactive password |

## Notes

- Locations come from your imported \`.andvpn\` (same as Windows/Android). Without import: live \`/api/client/servers\` if public, else a primary-host placeholder.
- Session start/heartbeat/end talk to \`https://vpn.andgroupco.com\`.
- macOS/Linux helpers exist but NE / privilege paths are not full ship claims yet.
- Authenticode: ${process.env.INSTALLER_SIGNED === "true" ? "**signed** (publisher identity from Azure Trusted Signing or org PFX)." : "**unsigned** this build — SmartScreen may show Publisher: Unknown until `docs/CODE_SIGNING.md` secrets are set and the release is rebuilt."}
- Multiple profiles: every import is saved; switch or remove them in **Profiles**. Subscription expiry / days remaining sit at the bottom of Connect.
- Single instance: launching AndVPN again focuses the running window (double-clicking a \`.andvpn\` file imports it there).
- Protocol switcher: Connect → Protocol chip (chevron) → choose WireGuard / OpenVPN / V2Ray / IKEv2 / SoftEther / OpenConnect.

## Verify

\`\`\`
Get-FileHash .\\${installerName} -Algorithm SHA256
\`\`\`

Compare with \`SHA256SUMS.txt\`. \`${sigName}\` and \`latest.json\` are used by the in-app updater (minisign signature) — you do not need to download them manually.
`;

await writeFile(
  path.join(path.dirname(path.resolve(outputRoot)), "RELEASE_NOTES.md"),
  notes,
);

console.log(`Prepared ${installerName} (${digest.slice(0, 12)}…)`);
