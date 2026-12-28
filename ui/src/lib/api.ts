import { invoke, isTauri } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { AppInfo, Bounds, BrowserEvent, Cue, Failure, Found, Library, ListName, PageStatus, Release, SearchAnswer, Section, Settings, ShieldStatus, ShowOptions, Title, TranslateEvent } from './types';
import type { DayLog } from './days';
import { demo } from './demo';

/** In an ordinary browser (`npm run dev`) the interface runs on sample answers. */
const call = <T>(cmd: string, args?: Record<string, unknown>): Promise<T> =>
  isTauri() ? invoke<T>(cmd, args) : (demo(cmd, args ?? {}) as Promise<T>);

export const api = {
  info: () => call<AppInfo>('app_info'),
  getSettings: () => call<Settings>('settings_get'),
  setSettings: (settings: Settings) => call<void>('settings_set', { settings }),

  shieldStatus: () => call<ShieldStatus>('shield_status'),
  shieldUpdate: () => call<ShieldStatus>('shield_update'),
  siteIcon: (url: string) => call<string | null>('site_icon', { url }),
  sites: (fresh: boolean) => call<{ sections: Section[]; translator?: string } | null>('sites_list', { fresh }),
  updateCheck: () => call<Release | null>('update_check'),
  updateInstall: () => call<void>('update_install'),

  open: (url: string, bounds: Bounds) => call<void>('browser_open', { url, bounds }),
  bounds: (bounds: Bounds) => call<void>('browser_bounds', { bounds }),
  nav: (action: 'back' | 'forward' | 'reload' | 'stop' | 'leave') => call<void>('browser_nav', { action }),
  close: () => call<void>('browser_close'),
  status: () => call<PageStatus | null>('browser_status'),
  track: (id: string) => call<Cue[]>('browser_track', { id }),
  show: (cues: Cue[] | null, opts: ShowOptions | null, font?: string) => call<void>('browser_show', { cues, opts, font }),

  patch: (lines: [number, string][]) => call<void>('browser_patch', { lines }),

  about: () => call<Title | null>('browser_about'),
  resume: (position: number, duration: number) => call<void>('browser_resume', { position, duration }),

  library: () => call<Library>('library_get'),
  play: (title: Title | null, position: number, duration: number, added: number, date: string) => call<Library>('library_play', { title, position, duration, added, date }),
  days: () => call<DayLog>('library_days'),
  mark: (title: Title, list: ListName, on: boolean) => call<Library>('library_mark', { title, list, on }),
  link: (url: string) => call<Title | null>('library_link', { url }),
  keep: () => call<void>('library_save'),
  picture: (url: string, page: string) => call<string | null>('picture', { url, page }),
  searchSite: (url: string, hint: string, words: string, turn: number) => call<SearchAnswer>('search_site', { url, hint, words, turn }),
  signIn: (name: string, password: string) => call<Library>('account_in', { name, password }),
  signOut: () => call<Library>('account_out'),
  /** The phone's own picker. Returns the photo as a small square JPEG in base64. */
  photo: () => call<string | null>('account_photo'),
  setPicture: (data: string | null) => call<Library>('account_picture', { data }),
  sync: () => call<Library>('account_sync'),

  parse: (bytes: Uint8Array): Promise<Cue[]> => (isTauri() ? invoke('subs_parse', bytes) : (demo('subs_parse', { bytes }) as Promise<Cue[]>)),
  save: (cues: Cue[], name: string) => call<string>('subs_save', { cues, name }),
  search: (query: string) => call<Found[]>('subs_search', { query }),
  download: (fileId: number) => call<Cue[]>('subs_download', { fileId }),

  translate: (job: number, cues: Cue[], from: number) => call<void>('translate_start', { job, cues, from }),
  focus: (job: number, at: number) => call<void>('translate_focus', { job, at }),
  cancel: () => call<void>('translate_cancel'),
  keyPage: () => call<void>('key_page'),

  offlineStatus: () => call<{ available: boolean; installed: boolean }>('offline_status'),
  offlineDownload: () => call<void>('offline_download'),
  offlineRemove: () => call<void>('offline_remove'),
};

interface Events {
  browser: BrowserEvent;
  translate: TranslateEvent;
  shield: ShieldStatus;
  offline: { done: number; total: number };
  update: { done: number; total: number };
}

export function on<K extends keyof Events>(name: K, fn: (e: Events[K]) => void): Promise<() => void> {
  if (!isTauri()) {
    const h = (e: Event) => fn((e as CustomEvent<Events[K]>).detail);
    window.addEventListener('demo:' + name, h);
    return Promise.resolve(() => window.removeEventListener('demo:' + name, h));
  }
  return listen<Events[K]>(name, (e) => fn(e.payload));
}

export const asFailure = (e: unknown): Failure =>
  e && typeof e === 'object' && 'code' in e ? (e as Failure) : { code: 'internal', detail: String(e) };
