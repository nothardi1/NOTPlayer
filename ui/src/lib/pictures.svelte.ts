import { api } from './api';

export interface Picture { src: string; wide: boolean }

const ready = $state<Record<string, Picture | null>>({});
const asked = new Set<string>();
const waiting: (() => Promise<void>)[] = [];
let busy = 0;

/** A film's picture, made small enough to show many. `undefined` until it is known, `null` if there is none. */
export function pictureOf(url: string, page: string): Picture | null | undefined {
  if (!url) return null;
  if (!asked.has(url)) {
    asked.add(url);
    waiting.push(async () => {
      const small = await api.picture(url, page).then((data) => (data ? shrink(data) : null)).catch(() => null);
      ready[url] = small;
    });
    next();
  }
  return ready[url];
}

function next() {
  while (busy < 6 && waiting.length) {
    busy++;
    waiting.shift()!().finally(() => { busy--; next(); });
  }
}

async function shrink(data: string): Promise<Picture> {
  const img = new Image();
  img.src = data;
  await img.decode();
  const [w, h] = [img.naturalWidth || 400, img.naturalHeight || 600];
  const scale = Math.min(1, 640 / Math.max(w, h));
  const canvas = document.createElement('canvas');
  [canvas.width, canvas.height] = [Math.round(w * scale), Math.round(h * scale)];
  canvas.getContext('2d')!.drawImage(img, 0, 0, canvas.width, canvas.height);
  const blob = await new Promise<Blob | null>((done) => canvas.toBlob(done, 'image/webp', 0.86));
  return { src: blob ? URL.createObjectURL(blob) : data, wide: w > h };
}
