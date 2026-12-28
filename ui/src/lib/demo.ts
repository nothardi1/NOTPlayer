/** Sample answers for working on the interface without the app around it. */
import { dateKey, type DayLog } from './days';
import type { Cue, Entry, Settings, Title } from './types';

let settings: Settings = {
  theme: 'dark', search: 'google', shield: true, pausedHosts: [], engine: 'gemini', geminiKey: '', geminiModel: '',
  baseUrl: '', apiKey: '', model: '', offlineBackup: true, autoTranslate: true, openSubsKey: '', subSize: 1, subPosition: 8,
  bookmarks: [], recent: [],
};
const saved = sessionStorage.getItem('demo-settings');
if (saved) settings = { ...settings, ...JSON.parse(saved) };

const send = (name: string, detail: unknown) => window.dispatchEvent(new CustomEvent('demo:' + name, { detail }));
const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));
const english = ['Where have you been?', 'I was looking for you all night.', '- Did you eat?\n- Not yet.', 'We should leave before it rains.', 'She never told me her name.'];
const kurdish = ['لە کوێ بوویت؟', 'هەموو شەو بەدوای تۆدا دەگەڕام.', '- نانت خوارد؟\n- هێشتا نا.', 'با پێش باران بڕۆین.', 'هەرگیز ناوی خۆی پێ نەوتم.'];
const cues: Cue[] = Array.from({ length: 240 }, (_, i) => ({ start: i * 3000, end: i * 3000 + 2600, text: english[i % 5]! }));
let job = 0;

// Lists: `demo-films` fills them, as after some weeks of use.
const names = ['شەوی درێژ', 'Night Train', 'کۆڵانی ژمارە 7', 'The Last Harvest', 'باران', 'Winter Station', 'ڕێگای دوور', 'Salt and Stone'];
const film = (i: number, site = 'films.example'): Title => ({ key: `${site}|${i}`, name: names[i % 8]!, url: `https://${site}/f/${i}`, image: i % 5 === 4 ? '' : `https://${site}/p/${i}.jpg`, site, series: i % 2 === 1, season: i % 2 ? 2 : null, episode: i % 2 ? i + 3 : null });
let entries = new Map<string, Entry>();
let account: string | null = null;
let total = 0;
if (sessionStorage.getItem('demo-films')) {
  total = 45_300_000;
  for (let i = 0; i < 11; i++) entries.set(film(i).key, { ...film(i), season: film(i).season ?? undefined, episode: film(i).episode ?? undefined, position: 1_900_000 + i * 60_000, duration: 3_100_000, played: i < 6 ? 1000 - i : 0, watched: i > 2 && i < 8 ? 50 + i : 0, later: i >= 7 || i === 1 ? 80 + i : 0 });
}
let picture: string | null = null;
const view = () => ({ entries: [...entries.values()], milliseconds: total, account, picture });
/** Fourteen months of evenings, longer ones before the weekend. */
function days(): DayLog {
  const log: DayLog = {};
  const chance = (n: number) => (Math.sin(n * 12.9898) * 43758.5453 % 1 + 1) % 1;
  const today = new Date();
  for (let i = 0; i < 425; i++) {
    const d = new Date(today.getFullYear(), today.getMonth(), today.getDate() - i);
    if (chance(i) < 0.22) continue;
    const ms = (n: number, most: number) => Math.round(chance(i * 7 + n) * most) * 60_000 + 120_000;
    const late = d.getDay() === 4 || d.getDay() === 5 ? 170 : 75;
    const [a, b] = [film(i % 11), film((i * 3 + 1) % 8)];
    log[dateKey(d)] = { [a.key]: { ms: ms(1, late), name: a.name, series: a.series }, ...(chance(i + 0.5) > 0.5 ? { [b.key]: { ms: ms(2, 50), name: b.name, series: b.series } } : {}), ...(i % 6 === 0 ? { '': { ms: ms(3, 20) } } : {}) };
  }
  return log;
}
const art = (n: number, w = 300, h = 450) => `data:image/svg+xml;base64,${btoa(`<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}" viewBox="0 0 ${w} ${h}"><rect width="100%" height="100%" fill="hsl(${n * 47 % 360} 45% 28%)"/><circle cx="${w * (0.3 + (n % 4) / 8)}" cy="${h * 0.36}" r="${h * 0.17}" fill="hsl(${(n * 47 + 40) % 360} 70% 62%)"/><path d="M0 ${h * 0.7}L${w * 0.4} ${h * 0.5}L${w} ${h * 0.78}V${h}H0z" fill="hsl(${n * 47 % 360} 50% 14%)"/></svg>`)}`;
let opened = 0;
let address = '';

export async function demo(cmd: string, args: Record<string, unknown>): Promise<unknown> {
  await wait(30);
  switch (cmd) {
    case 'app_info': return { version: '0.4.0', platform: 'windows', offline: true, insets: null };
    case 'settings_get': return structuredClone(settings);
    case 'settings_set': settings = args.settings as Settings; sessionStorage.setItem('demo-settings', JSON.stringify(settings)); return;
    case 'shield_status': case 'shield_update': return { enabled: true, blocked: opened ? 37 : 0, rulesReady: true, updated: Date.now() / 1000 - 3600 };
    case 'site_icon': {
      const at = ['kurdmax', 'filmzie', 'kurdsat', 'youtube', 'plex', 'viki', 'archive', 'shahid'].findIndex((n) => String(args.url).includes(n));
      const c = ['#0a6cc4', '#d8232a', '#f07f1c', '#ff0033', '#0d8a4f', '#6b2bd9', '#333', '#12a5b8'][at];
      return c ? `data:image/svg+xml;base64,${btoa(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect width="64" height="64" rx="12" fill="${c}"/><path d="M18 ${20 + at}h28M18 32h20M18 ${44 - at}h12" stroke="#fff" stroke-width="6"/></svg>`)}` : null;
    }
    case 'sites_list': {
      if (sessionStorage.getItem('demo-offline')) { if (args.fresh) throw { code: 'network', detail: '' }; return null; }
      return args.fresh ? JSON.parse(sessionStorage.getItem('demo-sites') ?? '{"sections":[{"title":"فیلم و زنجیرە","sites":[{"title":"Plex","url":"https://plex.example/","about":"فیلم و زنجیرە","parts":[{"title":"فیلم","url":"https://plex.example/m"}]},{"title":"Kurdmax","url":"https://kurdmax.example/"},{"title":"Viki","url":"https://viki.example/"}]}]}') : null;
    }
    case 'update_check': return sessionStorage.getItem('demo-update') ? { version: '0.5.0', notes: 'خێراتر و جوانتر', size: 9e6 } : null;
    case 'update_install': for (let i = 1; i <= 8; i++) { await wait(150); send('update', { done: i, total: 8 }); } return;
    case 'browser_open':
      opened = Date.now();
      address = String(args.url);
      send('browser', { type: 'page', url: args.url, loading: true });
      wait(400).then(() => { send('browser', { type: 'title', title: 'نموونەی پەڕە' }); send('browser', { type: 'page', url: args.url, loading: false }); });
      return;
    case 'browser_about': return new URL(address).pathname.length < 2 ? null : { ...film(1), url: address };
    case 'browser_resume': sessionStorage.setItem('demo-resumed', String(args.position)); return;
    case 'library_get': return view();
    case 'library_days': return sessionStorage.getItem('demo-films') ? days() : {};
    case 'library_save': return;
    case 'library_play': {
      total += args.added as number;
      const t = args.title as Title | null;
      if (t) { const old = entries.get(t.key); entries.set(t.key, { watched: 0, later: 0, ...old, ...t, season: t.season ?? undefined, episode: t.episode ?? undefined, position: args.position as number, duration: args.duration as number, played: Date.now() }); }
      return view();
    }
    case 'library_mark': {
      const t = args.title as Title;
      const e: Entry = entries.get(t.key) ?? { ...t, season: t.season ?? undefined, episode: t.episode ?? undefined, position: 0, duration: 0, played: 0, watched: 0, later: 0 };
      const next = { ...e, [args.list as string]: args.on ? Date.now() : 0 };
      if (args.list === 'watched' && args.on) next.later = 0;
      entries = new Map(entries);
      if (next.played || next.watched || next.later) entries.set(t.key, next); else entries.delete(t.key);
      return view();
    }
    case 'library_link': await wait(300); return String(args.url).includes('/f/') ? { ...film(6, 'other.example'), url: args.url } : null;
    case 'picture': { await wait(60); const n = Number(/(\d+)\.jpg/.exec(String(args.url))?.[1] ?? 0); return n === 3 ? art(n, 640, 360) : art(n); }
    case 'search_site': {
      await wait(200 + Math.random() * 900);
      const site = new URL(String(args.url)).hostname;
      const page = `${args.url}?s=${encodeURIComponent(String(args.words))}`;
      return /plex|viki|filmzie|new\.example/.test(site) ? { page, found: [0, 1, 2, 3, 4, 5, 6].slice(0, 3 + (site.length % 5)).map((i) => ({ ...film(i, site), name: `${args.words} ${i || ''}`.trim() })) } : { page: /youtube/.test(site) ? '' : page, found: [] };
    }
    case 'account_in': await wait(300); if (args.password !== 'secret-1') throw { code: 'badLogin', detail: '' }; account = String(args.name); return view();
    case 'account_picture': await wait(150); picture = args.data ? `data:image/jpeg;base64,${args.data}` : null; return view();
    case 'account_out': account = picture = null; entries = new Map(); total = 0; return view();
    case 'account_sync': return view();
    case 'browser_status': return { played: opened ? Date.now() - opened : 0, page: String(opened), url: address, title: 'نموونەی پەڕە', video: { time: 9000, duration: 720000, paused: false }, tracks: Date.now() - opened > 1500 ? [{ id: 'a', label: 'English', lang: 'en', count: 240 }] : [] };
    case 'browser_track': case 'subs_parse': case 'subs_download': return cues;
    case 'subs_save': return 'Downloads/NOTPlayer/' + args.name + '.ckb.srt';
    case 'subs_search': return [{ fileId: 1, title: '2010 - Sample Film', release: 'Sample.Film.1080p', language: 'en', downloads: 1200 }];
    case 'offline_status': return { available: true, installed: false };
    case 'offline_download': for (let i = 1; i <= 10; i++) { await wait(200); send('offline', { done: i * 91e6, total: 912e6 }); } return;
    case 'translate_cancel': job = 0; return;
    case 'key_page': return;
    case 'translate_start': {
      const mine = (job = args.job as number);
      const list = args.cues as Cue[];
      const fail = (code: string, detail: string) => send('translate', { job: mine, type: 'error', error: { code, detail } });
      // Before the answer to this very call, as happens in the app.
      const shared = sessionStorage.getItem('demo-sites')?.includes('translator');
      if (!settings.geminiKey && !shared) return fail('missingKey', '');
      if (settings.geminiKey === 'wrong') return fail('badKey', 'http status 400: API key not valid. Please pass a valid API key.');
      (async () => {
        await wait(400);
        if (settings.geminiKey === 'busy') { send('translate', { job: mine, type: 'waiting', code: 'rateLimit', seconds: 12 }); await wait(1500); }
        for (let i = 0; i < list.length; i += 8) {
          await wait(90);
          if (job !== mine) return;
          send('translate', { job: mine, type: 'lines', lines: list.slice(i, i + 8).map((c, k) => [i + k, kurdish[english.indexOf(c.text)] ?? c.text]) });
        }
        send('translate', { job: mine, type: 'done' });
      })();
      return;
    }
    default: return;
  }
}
