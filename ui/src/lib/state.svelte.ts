import { api, asFailure, on } from './api';
import { errorText } from './text';
import type { AppInfo, Insets, Release, Section, Settings, ShieldStatus } from './types';
import { library } from './library.svelte';

export type View = 'home' | 'list' | 'search' | 'browser' | 'player' | 'subs' | 'settings' | 'stats';

class AppState {
  view = $state<View>('home');
  info = $state<AppInfo>({ version: '', platform: '', offline: false, insets: null });
  settings = $state<Settings>(null!);
  shield = $state<ShieldStatus>({ enabled: true, blocked: 0, rulesReady: false, updated: null });
  offline = $state({ available: false, installed: false });
  /** The home screen's sites: only those from the admin page. */
  sections = $state.raw<Section[]>([]);
  /** The list has not been loaded on this device yet, and could not be just now. */
  noList = $state(false);
  /** The owner has set up a server that translates for everyone, so nobody needs a key. */
  shared = $state(false);
  ready = $state(false);
  toast = $state<{ text: string; bad: boolean } | null>(null);
  update = $state<{ release: Release | null; phase: 'hidden' | 'ready' | 'loading' | 'installing'; progress: number }>({ release: null, phase: 'hidden', progress: 0 });
  /** Address the browser view should open next. */
  goto = $state('');
  /** Where the viewer stopped last time in the page that opens next. */
  resume: { position: number; duration: number } | null = null;
  /** The view to return to from a page. */
  back = $state<View>('home');

  #toastTimer = 0;
  #saveTimer = 0;
  #sitesAt = 0;
  #sitesTimer = 0;

  async start() {
    on('shield', (s) => (this.shield = s));
    on('update', (p) => (this.update.progress = p.done / p.total));
    on('browser', (e) => {
      if (e.type === 'insets') this.#insets(e);
      if (e.type === 'back') this.#back();
      if (e.type === 'install') {
        this.update.phase = 'ready';
        if (e.result === 'conflict') this.say('ئەم وەشانە بە کلیلێکی تر واژۆ کراوە. ئەپە کۆنەکە بسڕەوە و نوێیەکە لە GitHub دابگرە.', true);
        if (e.result === 'failed') this.say('ئەندرۆید نەیتوانی دایبمەزرێنێت. دووبارە هەوڵ بدەوە.', true);
      }
    });
    const [settings, info, saved] = await Promise.all([api.getSettings(), api.info(), api.sites(false).catch(() => null)]);
    [this.settings, this.info] = [settings, info];
    if (saved) { this.sections = saved.sections; this.shared = !!saved.translator; }
    if (this.info.insets) this.#insets(this.info.insets);
    [this.shield, this.offline] = await Promise.all([api.shieldStatus(), api.offlineStatus()]);
    await library.load().catch(() => {});
    this.ready = true;
    library.sync();
    // A phone keeps the app for days without starting it again, so coming back counts too.
    let looked = 0;
    const look = () => {
      if (Date.now() - looked < 3600_000) return;
      looked = Date.now();
      this.checkUpdate().catch(() => (looked = 0));
    };
    look();
    setInterval(look, 3 * 3600_000);
    this.refreshSites();
    for (const when of ['focus', 'online']) window.addEventListener(when, () => { this.refreshSites(); library.sync(); look(); });
  }

  /** GitHub itself passes on changes about every five minutes. */
  async refreshSites() {
    if (Date.now() - this.#sitesAt < 3 * 60_000) return;
    this.#sitesAt = Date.now();
    const list = await api.sites(true).catch(() => null);
    if (list) { this.sections = list.sections; this.shared = !!list.translator; }
    else {
      // As when a phone has just been switched on.
      this.#sitesAt = 0;
      clearTimeout(this.#sitesTimer);
      this.#sitesTimer = window.setTimeout(() => this.refreshSites(), 10_000);
    }
    this.noList = !list && !this.sections.length;
  }

  /** The phone's back button, when the open page has nothing to go back to. */
  #back() {
    const dialog = document.querySelector<HTMLDialogElement>('dialog[open]');
    if (dialog) dialog.close();
    else if (this.view !== 'home') this.home();
    else api.nav('leave').catch(() => {});
  }

  #insets(i: Insets) {
    for (const side of ['top', 'bottom', 'left', 'right'] as const) {
      document.documentElement.style.setProperty(`--safe-${side}`, `${i[side]}px`);
    }
  }

  /** Returns whether there is a newer version. */
  async checkUpdate() {
    if (this.update.phase === 'loading' || this.update.phase === 'installing') return true;
    const release = await api.updateCheck();
    this.update = { release, phase: release ? 'ready' : 'hidden', progress: 0 };
    return !!release;
  }

  async installUpdate() {
    this.update.phase = 'loading';
    this.update.progress = 0;
    try {
      await api.updateInstall();
      this.update.phase = 'installing';
    } catch (e) {
      this.update.phase = 'ready';
      this.fail(e);
    }
  }

  say(text: string, bad = false) {
    this.toast = { text, bad };
    clearTimeout(this.#toastTimer);
    this.#toastTimer = window.setTimeout(() => (this.toast = null), bad ? 7000 : 4000);
  }

  fail(e: unknown) {
    const f = asFailure(e);
    console.error(f.code, f.detail);
    this.say(errorText(f.code), true);
  }

  /** Changes apply at once and are written shortly after. */
  save(now = false) {
    clearTimeout(this.#saveTimer);
    const write = () => api.setSettings($state.snapshot(this.settings)).catch((e) => this.fail(e));
    if (now) return write();
    this.#saveTimer = window.setTimeout(write, 400);
  }

  open(url: string, resume: { position: number; duration: number } | null = null) {
    this.goto = url;
    this.resume = resume;
    if (this.view !== 'browser') this.back = this.view;
    this.view = 'browser';
  }

  /** Leaving the browser view also closes the page. */
  home() {
    this.goto = '';
    this.view = this.view === 'browser' ? this.back : 'home';
    this.refreshSites();
  }

  get canTranslate() {
    const s = this.settings;
    if (this.offline.installed && (s.engine === 'offline' || s.offlineBackup)) return true;
    return (s.engine === 'gemini' && (this.shared || !!s.geminiKey.trim())) || (s.engine === 'compatible' && !!s.baseUrl.trim());
  }
}

export const app = new AppState();
