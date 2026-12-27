import { api, asFailure, on } from './api';
import { app } from './state.svelte';
import { errorText } from './text';
import type { Cue, Track } from './types';

export interface Target {
  /** Where the video is now, in milliseconds. */
  time(): Promise<number> | number;
  show(cues: Cue[] | null, shift: number): void;
}

const keyOf = (c: Cue) => c.start + '|' + c.text;

/** Subtitles for one video: where they came from, their translation, and what is on screen. */
export class SubSession {
  tracks = $state<Track[]>([]);
  trackId = $state('');
  name = $state('');
  source = $state.raw<Cue[]>([]);
  done = $state.raw<ReadonlyMap<string, string>>(new Map());
  working = $state(false);
  error = $state('');
  visible = $state(true);
  shift = $state(0);

  /** Letters in the file are already Kurdish or Arabic, so there is nothing to translate. */
  isKurdish = $derived.by(() => {
    const text = this.source.slice(0, 80).map((c) => c.text).join('');
    const letters = text.match(/\p{L}/gu)?.length ?? 0;
    return letters > 0 && (text.match(/[\u0600-\u06ff]/g)?.length ?? 0) / letters > 0.5;
  });
  translated = $derived(this.source.reduce((n, c) => n + (this.done.has(keyOf(c)) ? 1 : 0), 0));
  /** What the viewer sees: Kurdish where ready, the original line until then. */
  output = $derived(this.source.map((c) => ({ ...c, text: this.done.get(keyOf(c)) ?? c.text })));

  #target: Target;
  #job = 0;
  #batch: Cue[] = [];
  #off: Promise<() => void>;

  constructor(target: Target) {
    this.#target = target;
    this.#off = on('translate', (e) => {
      if (e.job !== this.#job) return;
      if (e.type === 'lines') {
        const next = new Map(this.done);
        for (const [i, text] of e.lines) {
          const c = this.#batch[i];
          if (c) next.set(keyOf(c), text);
        }
        this.done = next;
        this.refresh();
      } else {
        this.working = false;
        if (e.type === 'error') {
          console.error(e.error.code, e.error.detail);
          this.error = errorText(e.error.code);
        }
      }
    });
  }

  destroy() {
    this.stop();
    this.#off.then((off) => off());
  }

  reset() {
    this.stop();
    this.tracks = [];
    this.trackId = this.name = this.error = '';
    this.source = [];
    this.done = new Map();
    this.shift = 0;
  }

  load(cues: Cue[], name: string, trackId = '') {
    this.stop();
    this.source = cues;
    this.done = new Map();
    this.name = name;
    this.trackId = trackId;
    this.error = '';
    this.shift = 0;
    this.refresh();
  }

  async openFile(file: File) {
    try {
      const cues = await api.parse(new Uint8Array(await file.arrayBuffer()));
      this.load(cues, file.name.replace(/\.(srt|vtt|ass|ssa|zip)$/i, ''));
      return true;
    } catch (e) {
      app.fail(e);
      return false;
    }
  }

  async useTrack(t: Track) {
    try {
      this.load(await api.track(t.id), t.label || 'NOTPlayer', t.id);
    } catch (e) {
      app.fail(e);
    }
  }

  /** Called every few seconds with what the page has loaded so far. */
  async found(tracks: Track[]) {
    this.tracks = tracks;
    if (!this.source.length && !this.trackId) {
      const english = tracks.filter((t) => t.lang === 'en' || /english|\ben\b/i.test(t.label));
      const best = (english.length ? english : tracks.filter((t) => !t.lang)).toSorted((a, b) => b.count - a.count)[0];
      if (best && app.settings.autoTranslate && app.canTranslate) {
        await this.useTrack(best);
        if (!this.isKurdish) this.translate();
      }
      return;
    }
    // Live and adaptive players hand out subtitles in pieces.
    const current = tracks.find((t) => t.id === this.trackId);
    if (current && current.count > this.source.length && !this.working) {
      const more = await api.track(current.id).catch(() => null);
      if (more && more.length > this.source.length) {
        this.source = more;
        this.refresh();
        if (this.done.size && !this.error) this.translate();
      }
    }
  }

  async translate() {
    const missing = this.source.filter((c) => !this.done.has(keyOf(c)));
    if (!missing.length) return;
    this.error = '';
    this.working = true;
    const now = (await this.#target.time()) - this.shift;
    const at = missing.findIndex((c) => c.end >= now);
    this.#batch = missing;
    try {
      this.#job = await api.translate(missing, Math.max(0, at));
    } catch (e) {
      this.working = false;
      this.error = errorText(asFailure(e).code);
    }
  }

  stop() {
    if (this.working) api.cancel();
    this.#job = 0;
    this.working = false;
  }

  edit(cue: Cue, text: string) {
    this.done = new Map(this.done).set(keyOf(cue), text);
    this.refresh();
  }

  move(ms: number) {
    this.shift += ms;
    this.refresh();
  }

  toggle() {
    this.visible = !this.visible;
    this.refresh();
  }

  refresh() {
    this.#target.show(this.visible && this.source.length ? this.output : null, this.shift);
  }

  async save() {
    const cues = this.output.map((c) => ({ ...c, start: Math.max(0, c.start + this.shift), end: Math.max(0, c.end + this.shift) }));
    try {
      app.say('پاشەکەوت کرا: ' + (await api.save(cues, this.name || 'NOTPlayer')));
    } catch (e) {
      app.fail(e);
    }
  }
}
