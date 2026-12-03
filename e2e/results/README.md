# E2E results (local verification of v0.1.8)

Recorded against installed `D:\Apps\AndVPN` (ProductVersion 0.1.8) and Vite preview.

## Playwright (Connect UI)
- `npm run test:e2e` — **2 passed** (brand/Connect/protocol/server chips; Settings nav)

## Desktop smoke
- `npm run test:desktop-smoke` — **passed**
  - helper `--andvpn-helper` / `andvpn-helper.exe`: no window (unelevated exits 1)
  - single-instance: second GUI exits; one `AndVPN` window
  - no AndVPN OpenVPN orphans; Desktop\AndVPN strip intact

CI: https://github.com/enochdongbo/andvpn-desktop/actions/runs/47182351133 (success)
Release: https://github.com/enochdongbo/andvpn-desktop/releases/tag/v0.1.8
