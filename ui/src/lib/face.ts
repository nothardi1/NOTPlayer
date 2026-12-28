/** Makes a small square JPEG of a picture someone picked. */
const SIDE = 288;
const MOST = 40_000;

/** Phones sometimes need a moment until a picture from their gallery can be read. */
async function bytesOf(file: File): Promise<ArrayBuffer> {
  for (let n = 0; ; n++) {
    try { return await new Response(file).arrayBuffer(); }
    catch (e) { if (n === 3) throw e; }
    await new Promise((r) => setTimeout(r, 500));
  }
}

/** Browsers before Chromium 81 do not turn photos the way the phone was held. */
function turned(bytes: ArrayBuffer): number {
  if (CSS.supports('image-orientation', 'from-image')) return 1;
  const v = new DataView(bytes);
  try {
    if (v.getUint16(0) !== 0xffd8) return 1;
    for (let at = 2; at < v.byteLength; at += 2 + v.getUint16(at + 2)) {
      if (v.getUint16(at) !== 0xffe1 || v.getUint32(at + 4) !== 0x45786966) continue;
      const tiff = at + 10;
      const little = v.getUint16(tiff) === 0x4949;
      const list = tiff + v.getUint32(tiff + 4, little);
      for (let i = 0; i < v.getUint16(list, little); i++) {
        if (v.getUint16(list + 2 + i * 12, little) === 0x112) return v.getUint16(list + 10 + i * 12, little);
      }
    }
  } catch { /* cut short or without one */ }
  return 1;
}

/** Returns base64, or null if the file is no picture this device can read. */
export async function squareOf(file: File): Promise<string | null> {
  let url = '';
  try {
    const bytes = await bytesOf(file);
    url = URL.createObjectURL(new Blob([bytes], { type: file.type }));
    const img = new Image();
    img.src = url;
    await img.decode();
    const side = Math.min(img.naturalWidth, img.naturalHeight);
    if (!side) return null;
    const canvas = document.createElement('canvas');
    canvas.width = canvas.height = SIDE;
    const g = canvas.getContext('2d')!;
    g.fillStyle = '#fff';
    g.fillRect(0, 0, SIDE, SIDE);
    g.imageSmoothingQuality = 'high';
    g.translate(SIDE / 2, SIDE / 2);
    g.rotate(({ 3: 2, 6: 1, 8: 3 }[turned(bytes)] ?? 0) * (Math.PI / 2));
    g.drawImage(img, (img.naturalWidth - side) / 2, (img.naturalHeight - side) / 2, side, side, -SIDE / 2, -SIDE / 2, SIDE, SIDE);
    for (const quality of [0.86, 0.72, 0.55, 0.35]) {
      const data = canvas.toDataURL('image/jpeg', quality).split(',')[1] ?? '';
      if (data.length <= MOST) return data;
    }
    return null;
  } catch { return null; }
  finally { URL.revokeObjectURL(url); }
}
