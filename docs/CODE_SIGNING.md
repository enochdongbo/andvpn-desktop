# Code signing (AndVPN Desktop)

## Interim path (current default)

Paid **Apple Developer ID + notarization** and **Azure Trusted Signing** are
**optional** for publishing. When those secrets are missing, CI still builds and
publishes installers.

Users never open Terminal. Install permission stays inside the normal branded flow:

1. **Windows NSIS** — post-install hook unblocks installed binaries (MOTW).
2. **macOS unsigned DMG** — primary action is **Install AndVPN** (shell-wrapped
   `.app` in the DMG). It copies `AndVPN.app` to `/Applications`, clears
   quarantine on that writable install (`xattr` cannot clear attributes on a
   read-only DMG volume), then launches AndVPN. Do **not** open `AndVPN.app`
   directly from the disk image until notarization is live.
3. **App first launch** — background clear of quarantine / Zone.Identifier /
   `+exec`, plus AndVPN **Continue anyway** (optional Open system settings).

Flip `INTERIM_UNSIGNED_INSTALL` in `src-tauri/src/install_allow.rs` to `false`
once Apple + Azure signing are always present in release CI — the sheet,
background clears, and DMG Install AndVPN embedding become unnecessary.

Honest limits without paid signing:

- **macOS:** Without Developer ID + notarization, Gatekeeper can still show
  “damaged” / Move to Trash if the user opens `AndVPN.app` from the DMG before
  quarantine is cleared. **Install AndVPN** is the supported path (1–2 clicks).
  If Install AndVPN itself is blocked once, use **Privacy & Security → Open
  Anyway** for *Install AndVPN*, then continue — it clears AndVPN for later
  launches. This does **not** fully silence Gatekeeper.
- **Windows:** SmartScreen may require **More info → Run anyway** on the
  unsigned installer once. Publisher stays **Unknown** until Azure/PFX signing.
- This does **not** permanently bypass Apple notarization or Authenticode.

---

## Windows Authenticode (optional / paid later)

SmartScreen “**Publisher: Unknown**” / “isn’t commonly downloaded” means the
NSIS `*-setup.exe` was **not Authenticode-signed** with a trusted identity.

AskOrAct Desktop / Bible Stage only ship **Tauri updater** minisign keys
(`TAURI_SIGNING_PRIVATE_KEY`) — that does **not** set the Windows publisher.
The C# `andvpn-windows` app signs MSIX/APPX with a local PFX via
`scripts/Sign-Package.ps1`; the only checked-in cert is a **dev** PFX and must
not be used for public GitHub Releases.

### Preferred: Azure Trusted Signing (Artifact Signing)

CI (`.github/workflows/desktop-release.yml`) signs the NSIS installer **when**
these repository secrets exist (otherwise soft-skips and publishes unsigned):

| Secret | Purpose |
|---|---|
| `AZURE_CLIENT_ID` | App registration client id (OIDC or secret auth) |
| `AZURE_TENANT_ID` | Azure AD tenant id |
| `AZURE_SUBSCRIPTION_ID` | Subscription that hosts Artifact Signing |
| `AZURE_CLIENT_SECRET` | Optional if using client-secret auth instead of OIDC federated credential |
| `AZURE_TRUSTED_SIGNING_ENDPOINT` | Region endpoint, e.g. `https://eus.codesigning.azure.net/` |
| `AZURE_TRUSTED_SIGNING_ACCOUNT` | Signing account name |
| `AZURE_TRUSTED_SIGNING_CERTIFICATE_PROFILE` | Certificate profile name |

Also grant the app the **Artifact Signing Certificate Profile Signer** role.

`gsu` Azure tokens are for Azure DevOps Git remotes — they are **not** Artifact
Signing credentials.

### One-time setup for Enoch (Windows)

```powershell
gsu enochdongbo
# After creating the Azure Artifact Signing account + app registration:

gh auth login   # as enochdongbo (fine-grained: Actions secrets: write)

gh secret set AZURE_CLIENT_ID -R enochdongbo/andvpn-desktop
gh secret set AZURE_TENANT_ID -R enochdongbo/andvpn-desktop
gh secret set AZURE_SUBSCRIPTION_ID -R enochdongbo/andvpn-desktop
# Prefer OIDC federated credential; only if needed:
gh secret set AZURE_CLIENT_SECRET -R enochdongbo/andvpn-desktop

gh secret set AZURE_TRUSTED_SIGNING_ENDPOINT -R enochdongbo/andvpn-desktop
gh secret set AZURE_TRUSTED_SIGNING_ACCOUNT -R enochdongbo/andvpn-desktop
gh secret set AZURE_TRUSTED_SIGNING_CERTIFICATE_PROFILE -R enochdongbo/andvpn-desktop
```

Then re-run the `Desktop release` workflow (or push a new `v*` tag).

### Fallback: organization PFX (OV/EV)

| Secret | Purpose |
|---|---|
| `WINDOWS_CERTIFICATE_BASE64` | Base64 of the `.pfx` (never commit the file) |
| `WINDOWS_CERTIFICATE_PASSWORD` | PFX password |

Local helper (matches C# packaging):

```powershell
.\scripts\Sign-WindowsInstaller.ps1 `
  -Path .\AndVPN_0.1.4_x64-setup.exe `
  -CertificatePath $env:ANDVPN_PFX `
  -CertificatePassword $env:ANDVPN_PFX_PASSWORD
```

### Reputation note

Even after a valid signature, SmartScreen may still warn until the binary builds
reputation. Signing changes **Publisher: Unknown** → your org name; the
“not commonly downloaded” banner fades with download volume / SmartScreen
submission.

---

## macOS Developer ID + notarization (optional / paid later)

Chrome (and Safari) quarantine downloaded DMGs. Without **Developer ID
Application** signing **and** Apple notarization (stapled ticket), macOS may show:

> **“AndVPN.app is damaged and can’t be opened. You should move it to the Trash.”**

**Production goal:** every Mac release is signed, notarized, and stapled so
users only double-click AndVPN. Until the paid Apple membership is renewed, CI
**soft-skips** notarization, publishes unsigned DMGs that embed **Install
AndVPN**, and keeps the in-app Continue anyway sheet.

Tauri signs the `.app` with hardened runtime + entitlements, notarizes via
`notarytool`, staples the ticket, then builds the `.dmg` from the already-signed
app and notarizes/staples the DMG — packaging does not strip signatures.

### Required GitHub Actions secrets (when enabling)

Add these on `enochdongbo/andvpn-desktop` → Settings → Secrets and variables → Actions
(or via `gh secret set` after `gsu enochdongbo`).

#### 1. Signing certificate

| Secret | Value |
|---|---|
| `APPLE_CERTIFICATE` | Base64 of the **Developer ID Application** `.p12` export (`openssl base64 -A -in cert.p12 -out cert.b64`) |
| `APPLE_CERTIFICATE_PASSWORD` | Password used when exporting the `.p12` |
| `APPLE_SIGNING_IDENTITY` | Optional. Full identity string, e.g. `Developer ID Application: EKD Digital (TEAMID)`. If omitted, Tauri infers it from the certificate. |
| `APPLE_TEAM_ID` | 10-character Team ID from [developer.apple.com/account](https://developer.apple.com/account) membership |

Create the cert as **Developer ID Application** (Account Holder only) — not Apple Development / Distribution.

#### 2. Notarization auth — pick **one** of these two options

**Option A — Apple ID + app-specific password (simplest)**

| Secret | Value |
|---|---|
| `APPLE_ID` | Apple ID email that owns the Developer team |
| `APPLE_PASSWORD` **or** `APPLE_APP_SPECIFIC_PASSWORD` | App-specific password from [appleid.apple.com](https://appleid.apple.com) → Sign-In and Security → App-Specific Passwords (CI maps either name to Tauri’s `APPLE_PASSWORD`) |

**Option B — App Store Connect API key (recommended for CI longevity)**

| Secret | Value |
|---|---|
| `APPLE_API_KEY` | Key ID (e.g. `AB12CD34EF`) from App Store Connect → Users and Access → Integrations → Team Keys |
| `APPLE_API_ISSUER` | Issuer UUID shown above the keys table |
| `APPLE_API_KEY_P8` | Full contents of the downloaded `.p8` (PEM), **or** base64 of that file |

Also keep `APPLE_TEAM_ID` set with Option B.

### One-time setup commands (Enoch)

```powershell
gsu enochdongbo
gh auth login   # as enochdongbo with Actions secrets: write

# From a Mac that has the Developer ID cert in Keychain:
#   Export .p12 → then:
#   openssl base64 -A -in DeveloperID.p12 -out DeveloperID.b64

gh secret set APPLE_CERTIFICATE -R enochdongbo/andvpn-desktop < DeveloperID.b64
gh secret set APPLE_CERTIFICATE_PASSWORD -R enochdongbo/andvpn-desktop
gh secret set APPLE_TEAM_ID -R enochdongbo/andvpn-desktop

# Option A:
gh secret set APPLE_ID -R enochdongbo/andvpn-desktop
gh secret set APPLE_APP_SPECIFIC_PASSWORD -R enochdongbo/andvpn-desktop

# Option B (alternative to A):
# gh secret set APPLE_API_KEY -R enochdongbo/andvpn-desktop
# gh secret set APPLE_API_ISSUER -R enochdongbo/andvpn-desktop
# gh secret set APPLE_API_KEY_P8 -R enochdongbo/andvpn-desktop < AuthKey_XXXXX.p8
```

After secrets are set, push / re-tag / `workflow_dispatch` the Desktop release workflow.
Set `INTERIM_UNSIGNED_INSTALL = false` in `install_allow.rs` on the next release so
the Continue anyway sheet is removed.

### CI verification (when Apple secrets are present)

For each Mac arch the job:

1. Builds with `APPLE_*` env so Tauri codesigns (Developer ID) + notarizes + staples
2. `codesign --verify --deep --strict` on the `.app`
3. Confirms `Authority=Developer ID Application` (rejects ad-hoc)
4. `xcrun stapler validate` on `.app` and `.dmg`
5. `spctl --assess` on app + DMG
6. Re-checks codesign inside the updater `.app.tar.gz`

When secrets are **missing**, those Gatekeeper checks are skipped and unsigned
DMGs still publish. CI then runs `scripts/macos/pack-dmg-with-installer.sh` so
both arm64 and x64 DMGs contain **Install AndVPN.app** next to AndVPN.

### Always required (separate from Apple/Azure)

| Secret | Purpose |
|---|---|
| `TAURI_SIGNING_PRIVATE_KEY` | Minisign private key for in-app updater artifacts (`.sig` / `latest.json`) |

Empty Azure/Apple secrets must not block a release; missing updater key still fails validate.
