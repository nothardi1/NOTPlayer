/**
 * Numbers use 0-9, kept left to right. Many Kurdish fonts, Rabar_021 included,
 * draw the zero of ٠١٢ as a small dot that is hard to read in times and counts.
 */
// Engines before Chromium 80 turn the second number of a line around in the newer marks.
const MARKS = document.documentElement.classList.contains('old') ? '\u202a\u202c' : '\u2066\u2069';
export const num = (n: number | string) => MARKS.charAt(0) + n + MARKS.charAt(1);

export function clock(ms: number): string {
  const s = Math.max(0, Math.floor(ms / 1000));
  const p = (n: number) => String(n).padStart(2, '0');
  const h = Math.floor(s / 3600);
  return num((h ? h + ':' : '') + p(Math.floor(s / 60) % 60) + ':' + p(s % 60));
}

/** Watching time in words, such as "12 hours and 5 minutes". */
export function span(ms: number): string {
  const minutes = Math.floor(ms / 60_000);
  const [h, m] = [Math.floor(minutes / 60), minutes % 60];
  if (!minutes) return 'کەمتر لە خولەکێک';
  return [h && `${num(h)} کاتژمێر`, m && `${num(m)} خولەک`].filter(Boolean).join(' و ');
}

export function episodeText(t: { season?: number | null; episode?: number | null }): string {
  return [t.season && `وەرزی ${num(t.season)}`, t.episode && `ئەڵقەی ${num(t.episode)}`].filter(Boolean).join('، ');
}

const ERRORS: Record<string, string> = {
  network: 'پەیوەندی ئینتەرنێت نییە، یان سێرڤەرەکە وەڵام ناداتەوە. هێڵەکەت بپشکنە و دووبارە هەوڵ بدەوە.',
  badKey: 'کلیلەکە قبوڵ نەکرا. کلیلێکی دروست دابنێ.',
  missingKey: 'بۆ وەرگێڕانی ئۆنلاین کلیلێک پێویستە. لە ڕێکخستنەکان زیادی بکە.',
  rateLimit: 'خزمەتگوزارییەکە ئێستا قەرەباڵغە. دوای خولەکێک دووبارە هەوڵ بدەوە.',
  dailyLimit: 'بەشی وەرگێڕانی ئەمڕۆ تەواو بوو. سبەی بەردەوام بە، یان کلیلێکی خۆت دابنێ. ئەوەی وەرگێڕدراوە پاشەکەوت کراوە.',
  region: 'ئەم خزمەتگوزارییە لە شوێنی ئێستای هێڵەکەت کار ناکات. ئەگەر VPN بەکار دەهێنیت، بیکوژێنەوە یان وڵاتەکەی بگۆڕە.',
  notFound: 'مۆدێلەکە نەدۆزرایەوە. ناوەکەی لە ڕێکخستنەکان بپشکنە.',
  server: 'خزمەتگوزارییەکە کێشەی هەیە. دوای کەمێک دووبارە هەوڵ بدەوە.',
  file: 'ناتوانرێت لەسەر ئەم ئامێرە بنووسرێت. شوێنی بەتاڵ بپشکنە.',
  badSubtitle: 'ئەم فایلە ژێرنووسی تێدا نییە. فایلی SRT، VTT، ASS یان ZIP هەڵبژێرە.',
  translate: 'وەڵامی مۆدێلەکە بەکار نەهات. دووبارە هەوڵ بدەوە، یان مۆدێلێکی تر هەڵبژێرە.',
  list: 'لیستی ماڵپەڕەکان نەخوێندرایەوە.',
  damaged: 'فایلی نوێکردنەوەکە بە تەواوی دانەبەزی. دووبارە هەوڵ بدەوە.',
  badPicture: 'ئەم وێنەیە بەکار نایەت. وێنەیەکی تر هەڵبژێرە.',
  badLogin: 'ناو یان وشەی نهێنی هەڵەیە.',
  tooMany: 'زۆر جار هەوڵ درا. 15 خولەک چاوەڕێ بکە و دووبارە هەوڵ بدەوە.',
  signedOut: 'لە هەژمارەکەت دەرچوویت. دووبارە بچۆ ژوورەوە. لیستەکەت لەسەر ئەم ئامێرە ماوە.',
  noAccounts: 'هێشتا هەژمار لەم ئەپەدا ئامادە نییە. دواتر هەوڵ بدەوە.',
  offline: 'مۆدێلی ئۆفلاین کار ناکات. لە ڕێکخستنەکان دایبگرە.',
};
export const waitText = (code: string, seconds: number) =>
  `${code === 'rateLimit' ? 'خزمەتگوزارییەکە قەرەباڵغە' : 'وەڵامێکی تەواو نەهات'}، دوای ${num(seconds)} چرکە خۆی بەردەوام دەبێت.`;
export const errorText = (code: string) => ERRORS[code] ?? 'کێشەیەک ڕوویدا. دووبارە هەوڵ بدەوە.';
