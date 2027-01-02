import { IS_STORE } from "./edition";

/**
 * Types Automatic does not try for an AndVPN profile: they carry no traffic
 * from the Mac App Store build yet (tested 2 January 2027), and some still say
 * "Connected". All of them stay in the list to be chosen by hand. Take one out
 * once it has really carried traffic.
 */
const NOT_FOR_AUTOMATIC = ["WIREGUARD", "AMNEZIAWG", "OPENCONNECT"];

/** What Automatic may try, by where the profile was fetched from. */
export function automaticChoices(
  configured: string[],
  fetchUrl: string | null | undefined,
  store: boolean = IS_STORE,
): string[] {
  const fromAndVpn = Boolean(fetchUrl?.includes("andgroupco.com"));
  if (!store || !fromAndVpn) return configured;
  return configured.filter((id) => !NOT_FOR_AUTOMATIC.includes(id.toUpperCase()));
}
