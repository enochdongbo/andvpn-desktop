## AndVPN Desktop 0.1.12

- Replaces raw API response noise with clean connected status messaging.
- Shows compact received/sent totals for the current connection and local day, live rates, and packet totals where supported.
- Hides unsupported packet counts instead of displaying dashes, removes the public OS-tunnel banner, and spaces the Connect control more clearly from the protocol selectors.
- Orders the protocol picker as V2Ray, OpenVPN, then WireGuard.
- Aligns subscription status and profile name on one row, with expiry/lifetime details centered underneath.
- Aligns the profile switcher with the three header actions and clarifies that removing a profile only removes it from this device.
- Adds a pin toggle to keep the desktop window above other windows.
- Adds app-wide Tailwind CSS/PostCSS configuration and shared theme tokens.
- Defaults to V2Ray for new profiles and fixes traffic totals when Xray omits values for unused outbounds.
- Adds French alongside English and Chinese, and updates About to describe EKD Digital with a link to ekddigital.com.
