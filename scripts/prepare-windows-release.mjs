/**
 * Rename Windows NSIS artifact to AskOrAct-style name and write checksums + notes.
 * Usage: node scripts/prepare-windows-release.mjs <artifact-root> <output-root>
 */
import { createHash } from "node:crypto";
import { createReadStream } from "node:fs";
import { copyFile, mkdir, readdir, readFile, writeFile } from "node:fs/promises";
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

const digest = await sha256(dest);
await writeFile(
  path.join(outputRoot, "SHA256SUMS.txt"),
  `${digest}  ${installerName}\n`,
);

const notes = `# AndVPN Desktop ${tag}

Windows-first slim client (orchestrator only). **VPN engines are not bundled.**

## Install

1. Download **\`${installerName}\`** from this release.
2. Run the installer (Windows x64). WebView2 Runtime is required (usually already present on Windows 10/11).
3. Install at least one system engine:
   - [WireGuard for Windows](https://www.wireguard.com/install/)
   - and/or **[OpenVPN Community](https://openvpn.net/community-downloads/)** (not OpenVPN Connect) so \`C:\\Program Files\\OpenVPN\\bin\\openvpn.exe\` exists
4. Open the AndVPN dashboard, download your multi-protocol **\`.andvpn\`** config, and import it in **Settings**.
5. Pick **WireGuard** or **OpenVPN** → Connect → approve UAC.

## Notes

- The in-app **Locations** list without an import is a **demo placeholder**. Real endpoints/protocols come from your imported \`.andvpn\` / live API hydrate.
- **Ready now (Windows):** WireGuard + OpenVPN Community backends.
- **Not ready / do not claim:** macOS installer, IKEv2/IPSec, V2Ray/Xray, SoftEther, OpenConnect live tunnels.
- Session start/heartbeat/end talk to \`https://vpn.andgroupco.com\`.

## Verify

\`\`\`
Get-FileHash .\\${installerName} -Algorithm SHA256
\`\`\`

Compare with \`SHA256SUMS.txt\`.
`;

await writeFile(
  path.join(path.dirname(path.resolve(outputRoot)), "RELEASE_NOTES.md"),
  notes,
);

console.log(`Prepared ${installerName} (${digest.slice(0, 12)}…)`);
