/** Sample answers for working on the interface without the app around it. */
import type { Cue, Settings } from './types';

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
let opened = 0;

export async function demo(cmd: string, args: Record<string, unknown>): Promise<unknown> {
  await wait(30);
  switch (cmd) {
    case 'app_info': return { version: '0.1.0', platform: 'windows', offline: true, defaultModel: 'gemini-3.8-flash', insets: null };
    case 'settings_get': return structuredClone(settings);
    case 'settings_set': settings = args.settings as Settings; sessionStorage.setItem('demo-settings', JSON.stringify(settings)); return;
    case 'shield_status': case 'shield_update': return { enabled: true, blocked: opened ? 37 : 0, rulesReady: true, updated: Date.now() / 1000 - 3600 };
    case 'browser_open':
      opened = Date.now();
      send('browser', { type: 'page', url: args.url, loading: true });
      wait(400).then(() => { send('browser', { type: 'title', title: 'نموونەی پەڕە' }); send('browser', { type: 'page', url: args.url, loading: false }); });
      return;
    case 'browser_status': return { video: { time: 9000, duration: 720000, paused: false }, tracks: Date.now() - opened > 1500 ? [{ id: 'a', label: 'English', lang: 'en', count: 240 }] : [] };
    case 'browser_track': case 'subs_parse': case 'subs_download': return cues;
    case 'subs_save': return 'Downloads/NOTPlayer/' + args.name + '.ckb.srt';
    case 'subs_search': return [{ fileId: 1, title: '2010 - Sample Film', release: 'Sample.Film.1080p', language: 'en', downloads: 1200 }];
    case 'offline_status': return { available: true, installed: false };
    case 'offline_download': for (let i = 1; i <= 10; i++) { await wait(200); send('offline', { done: i * 91e6, total: 912e6 }); } return;
    case 'translate_cancel': job++; return;
    case 'translate_start': {
      const mine = ++job;
      const list = args.cues as Cue[];
      if (!settings.geminiKey) { wait(50).then(() => send('translate', { job: mine, type: 'error', error: { code: 'missingKey', detail: '' } })); return mine; }
      (async () => {
        for (let i = 0; i < list.length; i += 40) {
          await wait(500);
          if (job !== mine) return;
          send('translate', { job: mine, type: 'lines', lines: list.slice(i, i + 40).map((c, k) => [i + k, kurdish[english.indexOf(c.text)] ?? c.text]) });
        }
        send('translate', { job: mine, type: 'done' });
      })();
      return mine;
    }
    default: return;
  }
}
