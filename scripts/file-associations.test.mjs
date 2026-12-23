// AndVPN may own .andvpn only. Claiming .txt, .json, .conf or .ovpn put our icon
// on other apps' files and made them open here.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

const read = (file) => readFile(new URL(`../src-tauri/${file}`, import.meta.url), "utf8");
const strings = (xml) => [...xml.matchAll(/<string>([^<]*)<\/string>/g)].map((m) => m[1]);
const list = (xml, key) => strings(xml.match(new RegExp(`<key>${key}</key>\\s*<array>([\\s\\S]*?)</array>`))[1]);

test("the installer registers .andvpn only", async () => {
  const { fileAssociations } = JSON.parse(await read("tauri.conf.json")).bundle;
  assert.deepEqual(fileAssociations.flatMap((a) => a.ext), ["andvpn"]);
});

test("macOS: .andvpn is ours, .ovpn and .conf are only offered", async () => {
  const plist = await read("Info.plist");
  const [types, exported] = plist.split("<key>UTExportedTypeDeclarations</key>");
  const [ours, offered] = types.split("<!-- Other apps' formats");
  assert.deepEqual(list(ours, "CFBundleTypeExtensions"), ["andvpn"]);
  assert.deepEqual(list(exported, "public.filename-extension"), ["andvpn"]);
  assert.deepEqual(list(offered, "CFBundleTypeExtensions"), ["ovpn", "conf"]);
  assert.match(offered, /<string>Alternate<\/string>/);
  assert.doesNotMatch(offered, /<string>Owner<\/string>|IconFile/);
});

test("Windows gives back every type older versions took", async () => {
  const hooks = await read("windows/hooks.nsh");
  for (const ext of ["conf", "ovpn", "json", "txt"]) {
    assert.ok(hooks.includes(`!insertmacro ANDVPN_GIVE_BACK "${ext}"`), ext);
  }
});
