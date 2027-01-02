import { IS_STORE } from "./edition";

/**
 * Types that did not connect to AndVPN's servers from the Mac App Store build
 * (tested 2 January 2027). Take one out once it has really connected. A profile
 * from elsewhere, such as an imported WireGuard file, is not affected.
 */
const NOT_WORKING = [
  "WIREGUARD",
  "AMNEZIAWG",
  "IPSEC",
  "OPENCONNECT",
  "SOFTETHER",
];

/** The types to leave out for a profile, by where it was fetched from. */
export function hiddenProtocols(
  fetchUrl: string | null | undefined,
  store: boolean = IS_STORE,
): string[] {
  const fromAndVpn = Boolean(fetchUrl?.includes("andgroupco.com"));
  return store && fromAndVpn ? NOT_WORKING : [];
}
