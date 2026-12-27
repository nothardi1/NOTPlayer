const BARE = /^[^\s/?#]+\.[a-z\u00a1-\uffff]{2,}(:\d+)?([/?#]\S*)?$/i;
const SEARCH = { google: 'https://www.google.com/search?q=', duckduckgo: 'https://duckduckgo.com/?q=' };

/** An address, and not words to search for. */
export const isAddress = (text: string) => /^https?:\/\/\S+$/i.test(text.trim()) || BARE.test(text.trim());

/** Turns what was typed into an address: a site if it looks like one, else a search. */
export function toUrl(input: string, engine: keyof typeof SEARCH): string {
  const text = input.trim();
  if (/^https?:\/\/\S+$/i.test(text)) return text;
  if (BARE.test(text)) return 'https://' + text;
  return SEARCH[engine] + encodeURIComponent(text);
}

export function hostOf(url: string): string {
  try { return new URL(url).hostname.replace(/^www\./, ''); } catch { return ''; }
}
