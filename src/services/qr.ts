/**
 * QR decoding (camera frames or uploaded image files).
 * `jsqr` is loaded lazily so it stays out of the initial bundle.
 */

/** Largest side we feed to the decoder; bigger images are downscaled. */
const MAX_SIDE = 1600;

export async function decodeImageData(data: ImageData): Promise<string | null> {
  const { default: jsQR } = await import("jsqr");
  const hit = jsQR(data.data, data.width, data.height, {
    inversionAttempts: "attemptBoth",
  });
  return hit?.data ?? null;
}

/** Decode a QR code from an image file (PNG / JPG / WebP / …). */
export async function decodeQrFromFile(file: File): Promise<string> {
  let bitmap: ImageBitmap;
  try {
    bitmap = await createImageBitmap(file);
  } catch {
    throw new Error("qr.badImage");
  }
  try {
    const scale = Math.min(1, MAX_SIDE / Math.max(bitmap.width, bitmap.height));
    const w = Math.max(1, Math.round(bitmap.width * scale));
    const h = Math.max(1, Math.round(bitmap.height * scale));
    const canvas = document.createElement("canvas");
    canvas.width = w;
    canvas.height = h;
    const ctx = canvas.getContext("2d", { willReadFrequently: true });
    if (!ctx) throw new Error("qr.badImage");
    // White backdrop so transparent PNG QR codes stay decodable.
    ctx.fillStyle = "#fff";
    ctx.fillRect(0, 0, w, h);
    ctx.drawImage(bitmap, 0, 0, w, h);
    const text = await decodeImageData(ctx.getImageData(0, 0, w, h));
    if (!text) throw new Error("qr.notFound");
    return text;
  } finally {
    bitmap.close();
  }
}
