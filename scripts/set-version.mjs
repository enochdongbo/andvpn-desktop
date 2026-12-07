import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const root = dirname(dirname(fileURLToPath(import.meta.url)));
const versionPattern = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-[0-9A-Za-z.-]+)?$/;

function assertVersion(version) {
  if (!versionPattern.test(version)) {
    throw new Error(`Invalid app version "${version}". Use MAJOR.MINOR.PATCH with an optional prerelease.`);
  }
}

function readText(projectRoot, relativePath) {
  return readFileSync(join(projectRoot, relativePath), "utf8");
}

function writeText(projectRoot, relativePath, contents) {
  const path = join(projectRoot, relativePath);
  const current = readFileSync(path, "utf8");
  const newline = current.includes("\r\n") ? "\r\n" : "\n";
  writeFileSync(path, contents.replace(/\r?\n/g, newline));
}

function replaceOne(contents, pattern, replacement, relativePath) {
  const matches = [...contents.matchAll(new RegExp(pattern.source, `${pattern.flags.replace("g", "")}g`))];
  if (matches.length !== 1) {
    throw new Error(`Expected one version entry in ${relativePath}, found ${matches.length}.`);
  }
  return contents.replace(pattern, replacement);
}

function captureOne(contents, pattern, relativePath) {
  const matches = [...contents.matchAll(new RegExp(pattern.source, `${pattern.flags.replace("g", "")}g`))];
  if (matches.length !== 1) {
    throw new Error(`Expected one version entry in ${relativePath}, found ${matches.length}.`);
  }
  return matches[0][1];
}

function cargoVersion(projectRoot) {
  return captureOne(
    readText(projectRoot, "src-tauri/Cargo.toml"),
    /^version = "([^"]+)"$/m,
    "src-tauri/Cargo.toml",
  );
}

function expectSameVersion(relativePath, actual, canonical) {
  if (actual !== canonical) {
    throw new Error(
      `Cargo.toml version ${canonical} does not match ${relativePath} version ${actual}.`,
    );
  }
}

function updatedJson(projectRoot, relativePath, update) {
  const contents = readText(projectRoot, relativePath);
  const value = JSON.parse(contents);
  update(value);
  const versionEntries = relativePath === "package-lock.json" ? 2 : 1;
  if (
    relativePath === "package-lock.json" &&
    value.packages[""].version !== value.version
  ) {
    throw new Error("package-lock.json root package version does not match its top-level version.");
  }

  let replaced = 0;
  const updated = contents.replace(/("version"\s*:\s*")[^"]+(")/g, (match, prefix, suffix) => {
    if (replaced >= versionEntries) {
      return match;
    }
    replaced += 1;
    return `${prefix}${value.version}${suffix}`;
  });
  if (replaced !== versionEntries) {
    throw new Error(`Expected ${versionEntries} version entries in ${relativePath}, found ${replaced}.`);
  }
  JSON.parse(updated);
  return updated;
}

function updatedFirstHeading(projectRoot, relativePath, pattern, replacement) {
  const contents = readText(projectRoot, relativePath);
  if (!pattern.test(contents)) {
    throw new Error(`Could not find a version heading in ${relativePath}.`);
  }
  return contents.replace(pattern, replacement);
}

export function synchronizeVersion(projectRoot, version) {
  assertVersion(version);
  const updates = new Map();

  const cargoToml = readText(projectRoot, "src-tauri/Cargo.toml");
  updates.set(
    "src-tauri/Cargo.toml",
    replaceOne(
      cargoToml,
      /^version = "[^"]+"$/m,
      `version = "${version}"`,
      "src-tauri/Cargo.toml",
    ),
  );

  updates.set(
    "package.json",
    updatedJson(projectRoot, "package.json", (packageJson) => {
      packageJson.version = version;
    }),
  );
  updates.set(
    "package-lock.json",
    updatedJson(projectRoot, "package-lock.json", (lock) => {
      lock.version = version;
      if (!lock.packages?.[""]) {
        throw new Error("package-lock.json is missing its root package entry.");
      }
      lock.packages[""].version = version;
    }),
  );
  updates.set(
    "src-tauri/tauri.conf.json",
    updatedJson(projectRoot, "src-tauri/tauri.conf.json", (config) => {
      config.version = version;
    }),
  );

  const cargoLock = readText(projectRoot, "src-tauri/Cargo.lock");
  updates.set(
    "src-tauri/Cargo.lock",
    replaceOne(
      cargoLock,
      /(\[\[package\]\]\r?\nname = "andvpn-desktop"\r?\nversion = ")[^"]+(")/,
      `$1${version}$2`,
      "src-tauri/Cargo.lock",
    ),
  );

  const versionSource = readText(projectRoot, "src/version.ts");
  updates.set(
    "src/version.ts",
    replaceOne(
      versionSource,
      /^export const APP_VERSION = "[^"]+";$/m,
      `export const APP_VERSION = "${version}";`,
      "src/version.ts",
    ),
  );

  updates.set(
    "CHANGELOG.md",
    updatedFirstHeading(
      projectRoot,
      "CHANGELOG.md",
      /^## \d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$/m,
      `## ${version}`,
    ),
  );
  updates.set(
    "RELEASE_NOTES.md",
    updatedFirstHeading(
      projectRoot,
      "RELEASE_NOTES.md",
      /^## AndVPN Desktop \d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$/m,
      `## AndVPN Desktop ${version}`,
    ),
  );

  for (const [relativePath, contents] of updates) {
    writeText(projectRoot, relativePath, contents);
  }

  return version;
}

export function synchronizeFromCargo(projectRoot) {
  const version = cargoVersion(projectRoot);
  synchronizeVersion(projectRoot, version);
  return version;
}

export function checkVersion(projectRoot) {
  const canonical = cargoVersion(projectRoot);
  assertVersion(canonical);

  const packageJson = JSON.parse(readText(projectRoot, "package.json"));
  expectSameVersion("package.json", packageJson.version, canonical);

  const packageLock = JSON.parse(readText(projectRoot, "package-lock.json"));
  expectSameVersion("package-lock.json", packageLock.version, canonical);
  if (!packageLock.packages?.[""]) {
    throw new Error("package-lock.json is missing its root package entry.");
  }
  expectSameVersion("package-lock.json root package", packageLock.packages[""].version, canonical);

  const tauriConfig = JSON.parse(readText(projectRoot, "src-tauri/tauri.conf.json"));
  expectSameVersion("src-tauri/tauri.conf.json", tauriConfig.version, canonical);

  expectSameVersion(
    "src-tauri/Cargo.lock",
    captureOne(
      readText(projectRoot, "src-tauri/Cargo.lock"),
      /\[\[package\]\]\r?\nname = "andvpn-desktop"\r?\nversion = "([^"]+)"/,
      "src-tauri/Cargo.lock",
    ),
    canonical,
  );
  expectSameVersion(
    "src/version.ts",
    captureOne(
      readText(projectRoot, "src/version.ts"),
      /^export const APP_VERSION = "([^"]+)";$/m,
      "src/version.ts",
    ),
    canonical,
  );
  expectSameVersion(
    "CHANGELOG.md",
    readText(projectRoot, "CHANGELOG.md").match(/^## (\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)$/m)?.[1],
    canonical,
  );
  expectSameVersion(
    "RELEASE_NOTES.md",
    readText(projectRoot, "RELEASE_NOTES.md").match(
      /^## AndVPN Desktop (\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)$/m,
    )?.[1],
    canonical,
  );

  return canonical;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const command = process.argv[2];
  if (command === "--check") {
    const version = checkVersion(root);
    console.log(`App version ${version} is synchronized with Cargo.toml.`);
  } else if (command === "--sync") {
    const version = synchronizeFromCargo(root);
    console.log(`Synchronized app metadata from Cargo.toml version ${version}.`);
  } else if (command) {
    synchronizeVersion(root, command);
    console.log(`Updated app version to ${command}; Cargo.toml is the source of truth.`);
  } else {
    throw new Error(
      "Usage: npm run version:set -- <MAJOR.MINOR.PATCH> | npm run version:sync | npm run version:check",
    );
  }
}
