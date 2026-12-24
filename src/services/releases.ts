/** The published desktop versions, newest first. */
import { compareVersions, normalizeVersion, summarizeNotes } from "./updateState";

export const RELEASES_URL =
  "https://api.github.com/repos/enochdongbo/andvpn-desktop/releases?per_page=30";
export const RELEASES_PAGE = "https://github.com/enochdongbo/andvpn-desktop/releases";

export interface Release {
  version: string;
  date: string;
  notes: string;
}

interface Raw {
  tag_name?: string;
  draft?: boolean;
  prerelease?: boolean;
  published_at?: string;
  body?: string;
  assets?: { name?: string }[];
}

/**
 * Keeps what a customer can install: published, not a test build, and carrying
 * the signed update feed the app installs from.
 */
export function parseReleases(json: unknown): Release[] {
  return (Array.isArray(json) ? (json as Raw[]) : [])
    .filter(
      (r) =>
        !r.draft &&
        !r.prerelease &&
        /^v?\d+\.\d+\.\d+$/.test(r.tag_name ?? "") &&
        (r.assets ?? []).some((a) => a.name === "latest.json"),
    )
    .map((r) => ({
      version: normalizeVersion(r.tag_name ?? ""),
      date: (r.published_at ?? "").slice(0, 10),
      notes: summarizeNotes(r.body),
    }))
    .sort((a, b) => compareVersions(b.version, a.version));
}

export async function loadReleases(): Promise<Release[]> {
  const response = await fetch(RELEASES_URL, {
    headers: { Accept: "application/vnd.github+json" },
  });
  if (!response.ok) throw new Error(`Release list HTTP ${response.status}`);
  return parseReleases(await response.json());
}
