import { api, asFailure, on } from './api';
import { errorText } from './text';
import type { AppInfo, Insets, Release, Section, Settings, ShieldStatus } from './types';
import builtIn from '../../../data/sites.json';

export type View = 'home' | 'browser' | 'player' | 'subs' | 'settings';

class AppState {
  view = $state<View>('home');
  info = $state<AppInfo>({ version: '', platform: '', offline: false, defaultModel: '', insets: null });
  settings = $state<Settings>(null!);
  shield = $state<ShieldStatus>({ enabled: true, blocked: 0, rulesReady: false, updated: null });
  offline = $state({ available: false, installed: false });
  /** The home screen's sites, edited on the admin page. This copy is for a first start without internet. */
  sections = $state.raw<Section[]>(builtIn.sections);
  ready = $state(false);
  toast = $state<{ text: string; bad: boolean } | null>(null);
  update = $state<{ release: Release | null; phase: 'hidden' | 'ready' | 'loading' | 'installing'; progress: number }>({ release: null, phase: 'hidden', progress: 0 });
  /** Address the browser view should open next. */
  goto = $state('');

  #toastTimer = 0;
  #saveTimer = 0;
  #sitesAt = 0;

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
    if (saved) this.sections = saved.sections;
    if (this.info.insets) this.#insets(this.info.insets);
    [this.shield, this.offline] = await Promise.all([api.shieldStatus(), api.offlineStatus()]);
    this.ready = true;
    const look = () => this.checkUpdate().catch(() => {});
    look();
    setInterval(look, 6 * 3600_000);
    this.refreshSites();
    window.addEventListener('focus', () => this.refreshSites());
  }

  /** GitHub itself passes on changes about every five minutes. */
  async refreshSites() {
    if (Date.now() - this.#sitesAt < 3 * 60_000) return;
    this.#sitesAt = Date.now();
    const list = await api.sites(true).catch(() => null);
    if (list) this.sections = list.sections;
    else this.#sitesAt = 0;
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

  open(url: string) {
    this.goto = url;
    this.view = 'browser';
  }

  /** Leaving the browser view also closes the page. */
  home() {
    this.goto = '';
    this.view = 'home';
    this.refreshSites();
  }

  get canTranslate() {
    const s = this.settings;
    if (this.offline.installed && (s.engine === 'offline' || s.offlineBackup)) return true;
    return (s.engine === 'gemini' && !!s.geminiKey.trim()) || (s.engine === 'compatible' && !!s.baseUrl.trim());
  }
}

export const app = new AppState();
