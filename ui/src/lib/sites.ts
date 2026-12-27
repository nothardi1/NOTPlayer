import type { Site } from './types';

/**
 * Sites on the home screen: channels' own live pages and services run by a
 * known broadcaster or licence holder. Anything else is one address away in
 * the search field, and the star keeps it on the home screen.
 */
export const live: Site[] = [
  { title: 'ڕووداو', url: 'https://www.rudaw.net/sorani/live-tv' },
  { title: 'کوردستان ٢٤', url: 'https://www.kurdistan24.net/ckb/live' },
  { title: 'کوردسات', url: 'https://www.kurdsat.tv/ckb/watch-live' },
  { title: 'کەناڵ ٨', url: 'https://www.channel8.com/kurdish/live' },
  { title: 'ئاڤا', url: 'https://ava.news/livewatch' },
  { title: 'کوردستان تیڤی', url: 'https://www.kurdistantv.net/ku/live' },
  { title: 'وار', url: 'https://www.waarmedia.com/live-streaming' },
];

export const sport: Site[] = [
  { title: 'عێراقیە وەرزش', url: 'https://imn.iq/ku/channels/iraqi-sports' },
  { title: 'ئەلڕابیعە', url: 'https://alrabiaa.tv/live' },
  { title: 'TOD (beIN)', url: 'https://www.tod.tv' },
];

export const kurdbin = {
  title: 'کوردبین',
  url: 'https://kurdbin.kurdsat.tv/',
  about: 'فیلم، دراما و بەرنامەی کوردی لە کوردساتەوە، بەخۆڕایی.',
  parts: [
    { title: 'دراما', url: 'https://kurdbin.kurdsat.tv/2' },
    { title: 'فیلمی کوردی', url: 'https://kurdbin.kurdsat.tv/5' },
    { title: 'فیلمی بیانی', url: 'https://kurdbin.kurdsat.tv/9' },
    { title: 'دۆکیومێنتاری', url: 'https://kurdbin.kurdsat.tv/6' },
    { title: 'زنجیرەی مناڵان', url: 'https://kurdbin.kurdsat.tv/3' },
    { title: 'کۆنسێرت', url: 'https://kurdbin.kurdsat.tv/7' },
  ] satisfies Site[],
};

export const films: Site[] = [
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
