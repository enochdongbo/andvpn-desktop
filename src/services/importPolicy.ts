export type ImportFormat = "andvpn" | "wireguard" | "openvpn";

export interface ImportFormatChoice {
  id: ImportFormat;
  label: string;
}

export function nativeAndVpnFile(fileName: string | undefined): boolean {
  return Boolean(fileName && /\.andvpn$/i.test(fileName));
}

export function fallbackImportChoices(fileName: string | undefined): ImportFormatChoice[] {
  if (!fileName) return [];
  const lower = fileName.toLowerCase();

  if (lower.endsWith(".ovpn")) {
    return [
      { id: "openvpn", label: "OpenVPN profile" },
      { id: "andvpn", label: "AndVPN JSON profile" },
    ];
  }

  if (lower.endsWith(".conf") || lower.endsWith(".txt")) {
    return [
      { id: "wireguard", label: "WireGuard configuration" },
      { id: "openvpn", label: "OpenVPN profile" },
      { id: "andvpn", label: "AndVPN JSON profile" },
    ];
  }

  if (lower.endsWith(".json")) {
    return [
      { id: "andvpn", label: "AndVPN JSON profile" },
      { id: "wireguard", label: "WireGuard configuration" },
      { id: "openvpn", label: "OpenVPN profile" },
    ];
  }

  return [];
}
