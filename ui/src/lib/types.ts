export interface Cue { start: number; end: number; text: string }
export interface Site { title: string; url: string }
/** With a description or shortcuts, a site gets a wide card on the home screen. */
export interface ListedSite extends Site { about?: string; parts?: Site[] }
export interface Section { title: string; sites: ListedSite[] }
export interface Track { id: string; label: string; lang: string; count: number }
export interface PageStatus { video: { time: number; duration: number; paused: boolean } | null; tracks: Track[] }
export interface ShieldStatus { enabled: boolean; blocked: number; rulesReady: boolean; updated: number | null }
export interface Found { fileId: number; title: string; release: string; language: string; downloads: number }
export interface Bounds { x: number; y: number; width: number; height: number }
export interface Failure { code: string; detail: string }
export interface Insets { top: number; bottom: number; left: number; right: number }
export interface Release { version: string; notes: string; size: number }
export interface AppInfo { version: string; platform: string; offline: boolean; defaultModel: string; insets: Insets | null }
export interface ShowOptions { size: number; shift: number; position: number }

export interface Settings {
  theme: 'dark' | 'light';
  search: 'google' | 'duckduckgo';
  shield: boolean;
  pausedHosts: string[];
  engine: 'gemini' | 'compatible' | 'offline';
  geminiKey: string;
  geminiModel: string;
  baseUrl: string;
  apiKey: string;
  model: string;
  offlineBackup: boolean;
  autoTranslate: boolean;
  openSubsKey: string;
  subSize: number;
  subPosition: number;
  bookmarks: Site[];
  recent: Site[];
}

export type BrowserEvent =
  | { type: 'page'; url: string; loading: boolean }
  | { type: 'title'; title: string }
  | { type: 'popup'; url: string }
  | { type: 'crashed'; url: string }
  | { type: 'fullscreen'; on: boolean }
  | { type: 'back' }
  | { type: 'install'; result: 'cancelled' | 'conflict' | 'failed' }
  | ({ type: 'insets' } & Insets);

export type TranslateEvent =
  | { job: number; type: 'lines'; lines: [number, string][] }
  | { job: number; type: 'waiting'; code: string; seconds: number }
  | { job: number; type: 'done' }
  | { job: number; type: 'error'; error: Failure };
