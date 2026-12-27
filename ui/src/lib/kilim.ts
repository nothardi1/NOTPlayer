/**
 * Draws a small woven kilim from a name. The same name always gives the same
 * pattern, so every channel gets a face of its own without using its logo.
 */
const DYES = [
  ['#8f2437', '#e9b44c', '#ead9c3', '#1f3a5f'],
  ['#1f3a5f', '#ead9c3', '#c2384b', '#e9b44c'],
  ['#2f5d50', '#ead9c3', '#e9b44c', '#7c1f30'],
  ['#4a2230', '#d98c3f', '#ead9c3', '#3d7d74'],
  ['#c2703a', '#2a1a22', '#ead9c3', '#1f3a5f'],
  ['#e0c9a6', '#8f2437', '#2f5d50', '#1f3a5f'],
] as const;

function hash(s: string): number {
  let h = 2166136261;
  for (const c of s) h = Math.imul(h ^ c.codePointAt(0)!, 16777619);
  return h >>> 0;
}

export interface Kilim { width: number; height: number; ground: string; paths: { fill: string; d: string }[] }

export function kilim(name: string, width = 48, height = 20): Kilim {
  const h = hash(name);
  const dyes = DYES[h % DYES.length]!;
  const kind = (h >> 4) % 4;
  const period = 10 + ((h >> 8) % 3) * 2;
  const half = period / 2;
  const cy = (height - 1) / 2;
  const cells: string[] = ['', '', '', ''];
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const dx = Math.abs((x % period) + 0.5 - half);
      const dy = Math.abs(y - cy);
      const border = y < 2 || y >= height - 2;
      let c: number;
      if (border) c = (x + (y < 2 ? y : height - 1 - y)) % 4 < 2 ? 1 : 3;
      else if (kind === 0) c = [2, 1, 0, 3, 0][Math.min(4, Math.floor((dx + dy) / 2))]!; // diamonds
      else if (kind === 1) c = [0, 1, 0, 2][Math.floor(((y + Math.abs((x % period) - half)) % 8) / 2)]!; // zigzag
      else if (kind === 2) c = dx + dy < 2.5 ? 1 : dx + dy < 5 ? 3 : (dx + dy) % 6 < 1.5 ? 2 : 0; // eyes
      else { const s = y % 6; c = dx < half - s * (half / 6) ? (Math.floor(y / 6) % 2 ? 1 : 2) : s < 1 ? 3 : 0; } // stepped hills
      if (c) cells[c] += `M${x} ${y}h1v1h-1z`;
    }
  }
  return { width, height, ground: dyes[0], paths: cells.map((d, i) => ({ fill: dyes[i]!, d })).filter((p) => p.d) };
}
