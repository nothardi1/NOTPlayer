import fallback from '@fontsource-variable/vazirmatn/files/vazirmatn-arabic-wght-normal.woff2?url';

let ready: Promise<string | undefined> | null = null;

/** The Kurdish font as text, so it can be handed to a web page. Loaded once. */
export function subtitleFont(): Promise<string | undefined> {
  ready ??= load('/fonts/Rabar_021.ttf').then((f) => f ?? load(fallback));
  return ready;
}

async function load(url: string): Promise<string | undefined> {
  try {
    const res = await fetch(url);
    const bytes = new Uint8Array(await res.arrayBuffer());
    // A missing file is answered with the app's own page.
    const kind = String.fromCharCode(...bytes.slice(0, 4));
    if (!res.ok || !(kind === 'wOF2' || kind === 'OTTO' || kind === '\0\x01\0\0' || kind === 'true')) return undefined;
    let text = '';
    for (let i = 0; i < bytes.length; i += 0x8000) text += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
    return btoa(text);
  } catch {
    return undefined;
  }
}
