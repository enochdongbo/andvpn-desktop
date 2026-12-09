import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import path from "node:path";
import test from "node:test";

const macosDir = path.resolve(import.meta.dirname);

test("Install AndVPN script clears quarantine after copy and launches Applications copy", async () => {
  const script = await readFile(path.join(macosDir, "install-andvpn.sh"), "utf8");
  assert.match(script, /\/Applications\/\$\{APP_NAME\}/);
  assert.match(script, /ditto/);
  assert.match(script, /xattr -cr/);
  assert.match(script, /open "\$\{DEST\}"/);
  assert.match(script, /Install AndVPN/);
  assert.match(script, /lsregister/);
  assert.match(script, /mdimport/);
  assert.doesNotMatch(script, /xattr -cr "\$\{SOURCE\}"/);
});

test("DMG pack script embeds Install AndVPN.app", async () => {
  const pack = await readFile(path.join(macosDir, "pack-dmg-with-installer.sh"), "utf8");
  assert.match(pack, /build-install-andvpn-app\.sh/);
  assert.match(pack, /Install AndVPN\.app/);
  assert.match(pack, /hdiutil/);
  // CI must not drive Finder against -nobrowse mounts (−1728 / detach 16 on Intel).
  assert.match(pack, /Skipping Finder DMG icon layout under CI/);
  assert.match(pack, /detach_mount/);
  assert.match(pack, /-nobrowse/);
  assert.match(pack, /RW_VOLUME_NAME/);
});
