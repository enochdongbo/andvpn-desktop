# Code signing (AndVPN Desktop)

## Windows Authenticode

SmartScreen “**Publisher: Unknown**” / “isn’t commonly downloaded” means the
NSIS `*-setup.exe` was **not Authenticode-signed** with a trusted identity.

AskOrAct Desktop / Bible Stage only ship **Tauri updater** minisign keys
(`TAURI_SIGNING_PRIVATE_KEY`) — that does **not** set the Windows publisher.
The C# `andvpn-windows` app signs MSIX/APPX with a local PFX via
`scripts/Sign-Package.ps1`; the only checked-in cert is a **dev** PFX and must
not be used for public GitHub Releases.

### Preferred: Azure Trusted Signing (Artifact Signing)

CI (`.github/workflows/desktop-release.yml`) signs the NSIS installer when these
repository secrets exist:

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
Signing credentials. As of this release, `gsu` profiles (`enochdongbo`,
`ekddigital`, `hetawk`) have **no** Azure tokens stored.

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

## macOS Developer ID + notarization (required for production)

Chrome (and Safari) quarantine downloaded DMGs. Without **Developer ID
Application** signing **and** Apple notarization (stapled ticket), macOS shows:

> **“AndVPN.app is damaged and can’t be opened. You should move it to the Trash.”**

That is unacceptable for non-technical users. Production Mac releases **must**
be signed, notarized, and stapled. CI **fails the release** (does not publish
Latest) if these secrets are missing or notarization / `spctl` checks fail.

Tauri signs the `.app` with hardened runtime + entitlements, notarizes via
`notarytool`, staples the ticket, then builds the `.dmg` from the already-signed
app and notarizes/staples the DMG — packaging does not strip signatures.

### Required GitHub Actions secrets (checklist)

Add these on `enochdongbo/andvpn-desktop` → Settings → Secrets and variables → Actions
(or via `gh secret set` after `gsu enochdongbo`).

#### 1. Signing certificate (always required)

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
| `APPLE_API_KEY` | Key ID (e.f. `AB12CD34EF`) from App Store Connect → Users and Access → Integrations → Team Keys |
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
The next successful run publishes notarized `AndVPN_<version>_arm64.dmg` and
`AndVPN_<version>_x64.dmg` that open with **double-click only** after a Chrome download.

### CI verification (what “green” means)

For each Mac arch the job:

1. Builds with `APPLE_*` env so Tauri codesigns (Developer ID) + notarizes + staples
2. `codesign --verify --deep --strict` on the `.app`
3. Confirms `Authority=Developer ID Application` (rejects ad-hoc)
4. `xcrun stapler validate` on `.app` and `.dmg`
5. `spctl --assess` on app + DMG
6. Re-checks codesign inside the updater `.app.tar.gz` so packaging did not strip signatures

Any failure aborts publish — unsigned Mac builds never become Latest.

### Advanced troubleshooting (support only — not the primary install path)

If a user somehow has a quarantined unsigned build from an old release:

```bash
xattr -cr /Applications/AndVPN.app
```

Or right-click the app → **Open**. Do **not** disable Gatekeeper globally.
Production path for users is a notarized DMG from the latest GitHub Release —
no Terminal required.
