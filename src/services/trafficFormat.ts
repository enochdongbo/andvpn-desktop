/** Compact byte / rate labels for the Connect traffic strip. */

export function formatDataBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes < 0) return "0 B";
  if (bytes < 1024) return `${Math.round(bytes)} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(bytes < 10 * 1024 ? 1 : 0)} KB`;
  if (bytes < 1024 * 1024 * 1024) {
    return `${(bytes / (1024 * 1024)).toFixed(bytes < 10 * 1024 * 1024 ? 1 : 0)} MB`;
  }
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}

/** Bytes/sec → human rate (KB/s, MB/s). */
export function formatRate(bps: number): string {
  if (!Number.isFinite(bps) || bps < 0) return "0 B/s";
  if (bps < 1024) return `${Math.round(bps)} B/s`;
  if (bps < 1024 * 1024) return `${(bps / 1024).toFixed(1)} KB/s`;
  return `${(bps / (1024 * 1024)).toFixed(2)} MB/s`;
}

export function formatPacketCount(packets: number): string {
  if (!Number.isFinite(packets) || packets < 0) return "—";
  if (packets < 1000) return String(Math.round(packets));
  if (packets < 1_000_000) return `${(packets / 1000).toFixed(1)}k`;
  return `${(packets / 1_000_000).toFixed(1)}M`;
}
