import { api, asFailure, on } from './api';
import { errorText } from './text';
import type { AppInfo, Insets, Settings, ShieldStatus } from './types';

export type View = 'home' | 'browser' | 'player' | 'subs' | 'settings';

class AppState {
  view = $state<View>('home');
  info = $state<AppInfo>({ version: '', platform: '', offline: false, defaultModel: '', insets: null });
  settings = $state<Settings>(null!);
  shield = $state<ShieldStatus>({ enabled: true, blocked: 0, rulesReady: false, updated: null });
  ready = $state(false);
  toast = $state<{ text: string; bad: boolean } | null>(null);
  /** Address the browser view should open next. */
  goto = $state('');

  #toastTimer = 0;
  #saveTimer = 0;

  async start() {
    on('shield', (s) => (this.shield = s));
    on('browser', (e) => e.type === 'insets' && this.#insets(e));
    [this.settings, this.info] = await Promise.all([api.getSettings(), api.info()]);
    if (this.info.insets) this.#insets(this.info.insets);
    this.shield = await api.shieldStatus();
    this.ready = true;
  }

  #insets(i: Insets) {
    for (const side of ['top', 'bottom', 'left', 'right'] as const) {
      document.documentElement.style.setProperty(`--safe-${side}`, `${i[side]}px`);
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

  get canTranslate() {
    const s = this.settings;
    return (s.engine === 'gemini' && !!s.geminiKey.trim()) || (s.engine === 'compatible' && !!s.baseUrl.trim()) || s.engine === 'offline';
  }
}

export const app = new AppState();
