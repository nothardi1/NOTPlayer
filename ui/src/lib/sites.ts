import type { Site } from './types';

export type Lead = Site & { about: string; parts: Site[] };

/**
 * Films, series and shows on the home screen, all from services that own or
 * license what they stream. Anything else is one address away: the search
 * field opens it, and "add site" keeps it on the home screen.
 */
export const kurdish: { leads: Lead[]; more: Site[] } = {
  leads: [
    {
      title: 'کوردماکس',
      url: 'https://www.kurdmax.tv/ku/series',
      about: 'زنجیرەی دۆبلاژکراو بە کوردی.',
      parts: [
        { title: 'هەموو زنجیرەکان', url: 'https://www.kurdmax.tv/ku/series' },
        { title: 'بەرنامەکان', url: 'https://www.kurdmax.tv/ku/programs' },
      ],
    },
    {
      title: 'کوردبین',
      url: 'https://kurdbin.kurdsat.tv/',
      about: 'فیلم، دراما و بەرنامەی کوردی، بەخۆڕایی.',
      parts: [
        { title: 'دراما', url: 'https://kurdbin.kurdsat.tv/2' },
        { title: 'فیلمی کوردی', url: 'https://kurdbin.kurdsat.tv/5' },
        { title: 'فیلمی بیانی', url: 'https://kurdbin.kurdsat.tv/9' },
        { title: 'دۆکیومێنتاری', url: 'https://kurdbin.kurdsat.tv/6' },
        { title: 'زنجیرەی مناڵان', url: 'https://kurdbin.kurdsat.tv/3' },
      ],
    },
  ],
  more: [
    { title: 'وار', url: 'https://www.waarmedia.com/' },
    { title: 'کوردسات', url: 'https://www.kurdsat.tv/ckb' },
  ],
};

export const world: Site[] = [
  { title: 'Plex', url: 'https://watch.plex.tv/' },
  { title: 'Rakuten Viki', url: 'https://www.viki.com/' },
  { title: 'Filmzie', url: 'https://filmzie.com/' },
  { title: 'MBC Shahid', url: 'https://shahid.mbc.net/en' },
  { title: '1001', url: 'https://1001.tv' },
  { title: 'YouTube', url: 'https://www.youtube.com' },
  { title: 'Internet Archive', url: 'https://archive.org/details/feature_films' },
];

const SEARCH = { google: 'https://www.google.com/search?q=', duckduckgo: 'https://duckduckgo.com/?q=' };

/** Turns what was typed into an address: a site if it looks like one, else a search. */
export function toUrl(input: string, engine: keyof typeof SEARCH): string {
  const text = input.trim();
  if (/^https?:\/\/\S+$/i.test(text)) return text;
  if (/^[^\s/?#]+\.[a-z\u00a1-\uffff]{2,}(:\d+)?([/?#]\S*)?$/i.test(text)) return 'https://' + text;
  return SEARCH[engine] + encodeURIComponent(text);
}

export function hostOf(url: string): string {
  try { return new URL(url).hostname.replace(/^www\./, ''); } catch { return ''; }
}
