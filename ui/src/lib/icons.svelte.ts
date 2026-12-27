import { api } from './api';
import { hostOf } from './sites';

export interface Look { src: string; tint: string }

const looks = $state<Record<string, Look>>({});
const asked = new Set<string>();

/** A site's own icon and its main color. Until it arrives, and for sites without one, a color made from the name. */
export function lookOf(url: string): Look {
  const host = hostOf(url);
  if (!asked.has(host)) {
    asked.add(host);
    api.siteIcon(url).then(async (src) => {
      if (src) looks[host] = { src, tint: (await mainColor(src).catch(() => null)) ?? fallback(host) };
    }).catch(() => asked.delete(host));
  }
  return looks[host] ?? { src: '', tint: fallback(host) };
}

function fallback(host: string): string {
  let h = 0;
  for (const c of host) h = (h * 31 + c.codePointAt(0)!) >>> 0;
  return `hsl(${h % 360} 62% 52%)`;
}

/** The most common strong color in the icon. Greys, white and black are passed over. */
async function mainColor(src: string): Promise<string | null> {
  const img = new Image();
  img.src = src;
  await img.decode();
  const n = 24;
  const canvas = document.createElement('canvas');
  canvas.width = canvas.height = n;
  const g = canvas.getContext('2d', { willReadFrequently: true })!;
  g.drawImage(img, 0, 0, n, n);
  const px = g.getImageData(0, 0, n, n).data;
  const bins = new Map<number, [number, number, number, number]>();
  for (let i = 0; i < px.length; i += 4) {
    const [r, gr, b, a] = [px[i]!, px[i + 1]!, px[i + 2]!, px[i + 3]!];
    const max = Math.max(r, gr, b), min = Math.min(r, gr, b);
    if (a < 128 || max < 50 || (max - min) / max < 0.25) continue;
    const key = ((r >> 5) << 6) | ((gr >> 5) << 3) | (b >> 5);
    const bin = bins.get(key) ?? [0, 0, 0, 0];
    const weight = (max - min) / 255;
    bins.set(key, [bin[0] + r * weight, bin[1] + gr * weight, bin[2] + b * weight, bin[3] + weight]);
  }
  const best = [...bins.values()].sort((a, b) => b[3] - a[3])[0];
  return best ? `rgb(${best.slice(0, 3).map((v) => Math.round(v / best[3])).join(' ')})` : null;
}
