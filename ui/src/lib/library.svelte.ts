import { api, asFailure } from './api';
import { app } from './state.svelte';
import type { Entry, Library, ListName, Title } from './types';

/** Someone's lists. The app itself keeps them; this is what the interface shows. */
class LibraryState {
  entries = $state.raw<Entry[]>([]);
  milliseconds = $state(0);
  account = $state<string | null>(null);
  syncing = $state(false);

  #by = $derived(new Map(this.entries.map((e) => [e.key, e])));
  later = $derived(this.#list('later'));
  watched = $derived(this.#list('watched'));
  history = $derived(this.#list('played'));
  /** The film or episode that was on last. */
  last = $derived(this.history[0]);

  #syncedAt = 0;
  #timer = 0;

  #list(name: ListName) {
    return this.entries.filter((e) => e[name]).toSorted((a, b) => b[name] - a[name]);
  }
  #take(l: Library) {
    [this.entries, this.milliseconds, this.account] = [l.entries, l.milliseconds, l.account];
  }
  of(key: string | undefined) { return key === undefined ? undefined : this.#by.get(key); }

  async load() { this.#take(await api.library()); }

  async mark(t: Title | Entry, list: ListName, on: boolean) {
    const { key, name, url, image, site, series, season = null, episode = null } = t;
    try {
      this.#take(await api.mark({ key, name, url, image, site, series, season, episode }, list, on));
      this.#soon();
    } catch (e) { app.fail(e); }
  }
  toggle(t: Title | Entry, list: ListName) { return this.mark(t, list, !this.of(t.key)?.[list]); }

  async play(t: Title | null, position: number, duration: number, added: number) {
    this.#take(await api.play(t, Math.round(position), Math.round(duration), Math.round(added)));
    if (Date.now() - this.#syncedAt > 3 * 60_000) this.sync(true);
  }

  /** After a change, once no other follows at once. */
  #soon() {
    clearTimeout(this.#timer);
    this.#timer = window.setTimeout(() => this.sync(true), 2500);
  }

  async sync(now = false) {
    if (!this.account || this.syncing || (!now && Date.now() - this.#syncedAt < 60_000)) return;
    this.syncing = true;
    this.#syncedAt = Date.now();
    try { this.#take(await api.sync()); }
    catch (e) {
      // Without a connection it simply happens later.
      if (asFailure(e).code === 'signedOut') { this.account = null; app.fail(e); }
    }
    this.syncing = false;
  }

  async signIn(name: string, password: string) {
    this.#take(await api.signIn(name, password));
    this.#syncedAt = Date.now();
  }
  async signOut() { this.#take(await api.signOut()); }
}

export const library = new LibraryState();
