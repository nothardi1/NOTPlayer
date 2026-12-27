/**
 * Numbers use 0-9, kept left to right. Many Kurdish fonts, Rabar_021 included,
 * draw the zero of ٠١٢ as a small dot that is hard to read in times and counts.
 */
export const num = (n: number | string) => '\u2066' + n + '\u2069';

export function clock(ms: number): string {
  const s = Math.max(0, Math.floor(ms / 1000));
  const p = (n: number) => String(n).padStart(2, '0');
  const h = Math.floor(s / 3600);
  return num((h ? h + ':' : '') + p(Math.floor(s / 60) % 60) + ':' + p(s % 60));
}

const ERRORS: Record<string, string> = {
  network: 'پەیوەندی ئینتەرنێت نییە، یان سێرڤەرەکە وەڵام ناداتەوە. هێڵەکەت بپشکنە و دووبارە هەوڵ بدەوە.',
  badKey: 'کلیلەکە قبوڵ نەکرا. لە ڕێکخستنەکان کلیلێکی دروست دابنێ.',
  missingKey: 'بۆ وەرگێڕانی ئۆنلاین کلیلێک پێویستە. لە ڕێکخستنەکان زیادی بکە.',
  rateLimit: 'سنووری بەکارهێنانی کلیلەکەت تەواو بووە. کەمێک چاوەڕێ بکە، یان مۆدێلێکی تر هەڵبژێرە.',
  notFound: 'مۆدێلەکە نەدۆزرایەوە. ناوەکەی لە ڕێکخستنەکان بپشکنە.',
  server: 'خزمەتگوزارییەکە کێشەی هەیە. دوای کەمێک دووبارە هەوڵ بدەوە.',
  file: 'ناتوانرێت لەسەر ئەم ئامێرە بنووسرێت. شوێنی بەتاڵ بپشکنە.',
  badSubtitle: 'ئەم فایلە ژێرنووسی تێدا نییە. فایلی SRT، VTT، ASS یان ZIP هەڵبژێرە.',
  translate: 'وەڵامی مۆدێلەکە بەکار نەهات. دووبارە هەوڵ بدەوە، یان مۆدێلێکی تر هەڵبژێرە.',
  damaged: 'فایلی نوێکردنەوەکە بە تەواوی دانەبەزی. دووبارە هەوڵ بدەوە.',
  offline: 'مۆدێلی ئۆفلاین کار ناکات. لە ڕێکخستنەکان دایبگرە.',
};
export const errorText = (code: string) => ERRORS[code] ?? 'کێشەیەک ڕوویدا. دووبارە هەوڵ بدەوە.';
