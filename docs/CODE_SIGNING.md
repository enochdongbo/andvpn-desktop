# Windows code signing (AndVPN Desktop)

SmartScreen “**Publisher: Unknown**” / “isn’t commonly downloaded” means the
NSIS `*-setup.exe` was **not Authenticode-signed** with a trusted identity.

AskOrAct Desktop / Bible Stage only ship **Tauri updater** minisign keys
(`TAURI_SIGNING_PRIVATE_KEY`) — that does **not** set the Windows publisher.
The C# `andvpn-windows` app signs MSIX/APPX with a local PFX via
`scripts/Sign-Package.ps1`; the only checked-in cert is a **dev** PFX and must
not be used for public GitHub Releases.

## Preferred: Azure Trusted Signing (Artifact Signing)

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

### One-time setup for Enoch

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

## Fallback: organization PFX (OV/EV)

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

## Reputation note

Even after a valid signature, SmartScreen may still warn until the binary builds
reputation. Signing changes **Publisher: Unknown** → your org name; the
“not commonly downloaded” banner fades with download volume / SmartScreen
submission.
