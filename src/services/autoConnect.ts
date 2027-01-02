/**
 * Automatic: when a protocol gets no answer, try the next one in the profile.
 * Mirrors `lib/services/vpn_fallback.dart` in the phone app.
 */
const AUTO_KEY = "andvpn.autoProtocol";

/** The types most likely to pass a restricted network come first. */
const AUTO_ORDER = [
  "V2RAY",
  "AMNEZIAWG",
  "OPENVPN",
  "OPENCONNECT",
  "SOFTETHER",
  "WIREGUARD",
  "IPSEC",
];

/** Failures the person has to act on: another protocol would not help. */
const NEEDS_THE_PERSON = [
  "one-time permission",
  "your permission",
  "cancelled",
  "auth_failed",
  "authentication failed",
  "placeholder certificates",
  "import a ",
  "permission denied",
  "entitlement",
];

export function loadAutomatic(): boolean {
  return localStorage.getItem(AUTO_KEY) !== "0";
}

export function saveAutomatic(on: boolean): void {
  localStorage.setItem(AUTO_KEY, on ? "1" : "0");
}

export function isBlockedFailure(message: string): boolean {
  const lower = message.toLowerCase();
  return !NEEDS_THE_PERSON.some((part) => lower.includes(part));
}

/** The next type in this profile to try, or null when all have had a turn. */
export function nextAutoProtocol(
  configured: string[],
  tried: Set<string>,
): string | null {
  const offered = new Set(configured.map((id) => id.toUpperCase()));
  return AUTO_ORDER.find((id) => offered.has(id) && !tried.has(id)) ?? null;
}

export interface Attempt {
  ok: boolean;
  message: string;
}

/**
 * Connects with `first`, then with the others while the failure looks like a
 * blocked network. `stopped` is true once the person has pressed Disconnect.
 */
export async function connectWithFallback<T extends Attempt>(options: {
  first: string;
  others: string[];
  automatic: boolean;
  stopped: () => boolean;
  connect: (protocol: string) => Promise<T>;
}): Promise<{ protocol: string; result: T }> {
  const tried = new Set<string>();
  let protocol = options.first.toUpperCase();
  for (;;) {
    tried.add(protocol);
    const result = await options.connect(protocol);
    const next = nextAutoProtocol(options.others, tried);
    if (
      result.ok ||
      !options.automatic ||
      !next ||
      options.stopped() ||
      !isBlockedFailure(result.message)
    ) {
      return { protocol, result };
    }
    protocol = next;
  }
}
