import { api } from './api';
import { hostOf, toUrl } from './sites';
import { app } from './state.svelte';
import type { ListedSite, Title } from './types';

export interface Group { site: ListedSite; host: string; busy: boolean; page: string; found: Title[]; /** When its answer came: later ones go below, so that nothing moves away under the finger. */ at: number }

/** Searches every site of the list for the same words. Lives on while a result is open. */
class Finder {
  words = $state('');
  groups = $state<Group[]>([]);
  /** Grows with every search, also after a restart of the interface. */
  #turn = Date.now();

  busy = $derived(this.groups.some((g) => g.busy));
  withResults = $derived(this.groups.filter((g) => g.found.length).toSorted((a, b) => a.at - b.at));
  /** Sites whose answer could not be read, or that found nothing: their own search is one click away. */
  others = $derived(this.groups.filter((g) => !g.busy && !g.found.length));

  async run(words: string) {
    const turn = ++this.#turn;
    this.words = words.trim();
    const sites = new Map<string, ListedSite>();
    for (const s of [...app.settings.bookmarks, ...app.sections.flatMap((s) => s.sites)] as ListedSite[]) {
      const host = hostOf(s.url);
      if (host && !sites.has(host)) sites.set(host, s);
    }
    this.groups = [...sites].map(([host, site]) => ({ site, host, busy: true, page: '', found: [], at: 0 }));
    let answers = 0;
    await Promise.all(this.groups.map(async (g) => {
      const answer = await api.searchSite(g.site.url, g.site.search ?? '', this.words, turn).catch(() => null);
      if (turn !== this.#turn) return;
      g.found = answer?.found ?? [];
      g.page = answer?.page || toUrl(`site:${g.host} ${this.words}`, app.settings.search);
      g.at = ++answers;
      g.busy = false;
    }));
  }
}

export const finder = new Finder();
