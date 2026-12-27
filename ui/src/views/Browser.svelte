<script lang="ts">
  import { onMount, tick, untrack } from 'svelte';
  import Icon from '../parts/Icon.svelte';
  import SubPanel from '../parts/SubPanel.svelte';
  import { api, on } from '../lib/api';
  import { subtitleFont } from '../lib/font';
  import { library } from '../lib/library.svelte';
  import { hostOf, toUrl } from '../lib/sites';
  import { app } from '../lib/state.svelte';
  import { SubSession } from '../lib/subs.svelte';
  import { num } from '../lib/text';
  import type { PageStatus, Title } from '../lib/types';

  let area: HTMLDivElement;
  let field = $state<HTMLInputElement>();
  let url = $state(app.goto);
  let title = $state('');
  let loading = $state(true);
  let typed = $state('');
  let editing = $state(false);
  let popup = $state('');
  let crashed = $state(false);
  let panel = $state(false);
  let started = false;
  let blockedBefore = app.shield.blocked;

  const host = $derived(hostOf(url));
  const fullHost = $derived.by(() => { try { return new URL(url).hostname; } catch { return ''; } });
  const paused = $derived(app.settings.pausedHosts.includes(fullHost));
  const starred = $derived(app.settings.bookmarks.some((b) => b.url === url));
  const blocked = $derived(Math.max(0, app.shield.blocked - blockedBefore));

  /** The film or episode this page is about, as far as the page says. */
  let film = $state.raw<Title | null>(null);
  const mine = $derived(library.of(film?.key));
  let looks = 0;
  let about = '';
  async function look(st: PageStatus) {
    // Again when the page changes, and a few times while it is still filling in.
    const now = st.page + st.url + st.title;
    if (now !== about) { if (!about.startsWith(st.page) || !about.includes(st.url)) film = null; about = now; looks = 0; }
    if (![0, 2, 6, 14].includes(looks++)) return;
    const found = await api.about().catch(() => null);
    if (about === now && found) film = found;
  }

  /** Watching time not handed in yet, and up to where this page's own count is known. */
  let owed = 0;
  let counted = { page: '', ms: 0 };
  let video: PageStatus['video'] = null;
  function watch(st: PageStatus) {
    if (st.page !== counted.page) { hand(); counted = { page: st.page, ms: 0 }; }
    owed += Math.max(0, st.played - counted.ms);
    counted.ms = st.played;
    video = st.video;
    if (owed >= 5000 || (owed > 0 && st.video?.paused)) hand();
  }
  function hand() {
    if (owed <= 0) return;
    const ms = owed;
    owed = 0;
    library.play(film, video?.time ?? 0, video?.duration ?? 0, ms).catch(() => {});
  }

  let position = 0;
  let shownAt = 0;
  /** One after the other: a changed line must not get to the page before the subtitles it belongs to. */
  let queue: Promise<unknown> = Promise.resolve();
  const subs = new SubSession({
    time: () => position,
    show: (cues, shift) => {
      const turn = ++shownAt;
      queue = queue.then(async () => {
        const font = cues ? await subtitleFont() : undefined;
        if (turn !== shownAt) return;
        const { subSize, subPosition } = app.settings;
        await api.show(cues ?? [], { size: subSize, position: subPosition, shift }, font);
      }).catch(() => {});
    },
    patch: (lines) => { queue = queue.then(() => api.patch(lines)).catch(() => {}); },
  });

  const rect = () => {
    const r = area.getBoundingClientRect();
    return { x: r.x, y: r.y, width: r.width, height: r.height };
  };
  function visit(to: string) {
    url = to;
    loading = true;
    popup = '';
    crashed = false;
    started = true;
    api.open(to, rect()).catch((e) => app.fail(e));
  }
  function submit(e: SubmitEvent) {
    e.preventDefault();
    if (!typed.trim()) return;
    field?.blur();
    visit(toUrl(typed, app.settings.search));
  }
  function edit() {
    typed = url;
    editing = true;
    tick().then(() => field?.select());
  }
  function star() {
    const s = app.settings;
    if (starred) s.bookmarks = s.bookmarks.filter((b) => b.url !== url);
    else s.bookmarks = [...s.bookmarks, { title: title || host, url }];
    app.save();
  }
  async function toggleShield() {
    const s = app.settings;
    s.pausedHosts = paused ? s.pausedHosts.filter((h) => h !== fullHost) : [...s.pausedHosts, fullHost];
    await app.save(true);
    api.nav('reload').catch(() => {});
  }
  function remember() {
    const s = app.settings;
    if (!title || !/^https?:/.test(url) || /(google|duckduckgo)\./.test(host)) return;
    s.recent = [{ title, url }, ...s.recent.filter((r) => r.url !== url)].slice(0, 10);
    app.save();
  }

  onMount(() => {
    visit(app.goto);
    const resize = new ResizeObserver(() => started && api.bounds(rect()).catch(() => {}));
    resize.observe(area);
    const off = on('browser', (e) => {
      if (e.type === 'page') {
        if (e.loading && e.url !== url) {
          blockedBefore = app.shield.blocked;
          title = '';
        }
        if (e.loading) { subs.reset(); popup = ''; }
        url = e.url;
        loading = e.loading;
        if (!e.loading) {
          remember();
          // Kept until the video is there, because some pages load twice.
          if (app.resume) api.resume(app.resume.position, app.resume.duration).catch(() => {});
        }
      } else if (e.type === 'title') { title = e.title; remember(); }
      else if (e.type === 'popup') popup = e.url;
      else if (e.type === 'crashed') { crashed = true; loading = false; }
    });
    // Often enough to follow a jump and to pick up subtitles of live video at once.
    let asking = false;
    const timer = setInterval(async () => {
      if (asking) return;
      asking = true;
      const [shield, st] = await Promise.all([api.shieldStatus().catch(() => app.shield), api.status().catch(() => null)]);
      asking = false;
      app.shield = shield;
      if (!st) return;
      watch(st);
      look(st);
      if (app.resume && st.video && Math.abs(st.video.duration - app.resume.duration) < 4000 && st.video.time > app.resume.position - 10_000) app.resume = null;
      if (st.video) { position = st.video.time; subs.follow(position); }
      if (st.tracks.length) subs.found(st.tracks);
    }, 1000);
    return () => {
      clearInterval(timer);
      resize.disconnect();
      off.then((f) => f());
      subs.destroy();
      hand();
      app.resume = null;
      api.close().catch(() => {});
      api.keep().then(() => library.sync(true)).catch(() => {});
    };
  });

  // A page chosen elsewhere while this view is open.
  $effect(() => {
    const to = app.goto;
    untrack(() => { if (started && to && to !== url) visit(to); });
  });
</script>

{#snippet marks()}
  {#if film}
    <button class={['btn mark', { on: mine?.watched }]} aria-pressed={!!mine?.watched} onclick={() => library.toggle(film!, 'watched')}><Icon name="watched" size={20} /><span>سەیرکراو</span></button>
    <button class={['btn mark', { on: mine?.later }]} aria-pressed={!!mine?.later} onclick={() => library.toggle(film!, 'later')}><Icon name="later" size={20} fill={!!mine?.later} /><span>دواتر</span></button>
  {/if}
{/snippet}

<div class={['browser', { panel }]}>
  <header>
    <button class="icon-btn" onclick={() => app.home()} aria-label={app.back === 'home' ? 'گەڕانەوە بۆ سەرەکی' : 'گەڕانەوە'}><Icon name={app.back === 'home' ? 'home' : 'close'} /></button>
    <span class="arrows">
      <button class="icon-btn" onclick={() => api.nav('back')} aria-label="پەڕەی پێشوو"><Icon name="right" /></button>
      <button class="icon-btn" onclick={() => api.nav('forward')} aria-label="پەڕەی دواتر"><Icon name="left" /></button>
    </span>
    <form onsubmit={submit}>
      <button type="button" class="icon-btn" onclick={() => api.nav(loading ? 'stop' : 'reload')} aria-label={loading ? 'وەستاندن' : 'بارکردنەوە'}><Icon name={loading ? 'close' : 'reload'} size={18} /></button>
      {#if editing}
        <input bind:this={field} bind:value={typed} onblur={() => (editing = false)} dir="ltr" aria-label="گەڕان یان ناونیشان" autocomplete="off" autocapitalize="none" spellcheck="false" enterkeyhint="go" />
      {:else}
        <button type="button" class="address" onclick={edit} aria-label="گۆڕینی ناونیشان: {host}"><bdi>{host}</bdi></button>
      {/if}
      <button type="button" class={['icon-btn', { on: starred }]} aria-pressed={starred} onclick={star} aria-label="هێشتنەوە لە ماڵپەڕەکانم"><Icon name="star" size={19} fill={starred} /></button>
    </form>
    <div class="marks top">{@render marks()}</div>
    <button class={['shield', { off: paused || !app.settings.shield }]} aria-pressed={!paused} onclick={toggleShield} disabled={!app.settings.shield} aria-label="ڕێگری لە ڕیکلام بۆ {host}">
      <Icon name={paused || !app.settings.shield ? 'shieldOff' : 'shield'} size={20} /><span>{paused || !app.settings.shield ? 'ناچالاک' : num(blocked)}</span>
    </button>
    <button class={['btn cc', { main: panel }]} aria-pressed={panel} onclick={() => (panel = !panel)}>
      <Icon name="subs" size={20} /><span>ژێرنووس</span>
    </button>
    {#if loading}<i class="loading"></i>{/if}
  </header>

  {#if popup}
    <div class="strip" role="status">
      <span>پەنجەرەیەکی نەخوازراو ڕاگیرا: <bdi>{hostOf(popup)}</bdi></span>
      <button class="btn" onclick={() => visit(popup)}>بیکەرەوە</button>
      <button class="icon-btn" onclick={() => (popup = '')} aria-label="لابردن"><Icon name="close" size={18} /></button>
    </div>
  {/if}

  <div class="area" bind:this={area}>
    {#if crashed}
      <div class="crash"><p>ئەم پەڕەیە لە کار کەوت.</p><button class="btn main" onclick={() => visit(url)}>دووبارە بیکەرەوە</button></div>
    {/if}
  </div>
  {#if film}<div class="marks bottom">{@render marks()}</div>{/if}
  {#if panel}<div class="side"><SubPanel {subs} page onclose={() => (panel = false)} /></div>{/if}
</div>

<style>
  .browser { height: 100%; padding-bottom: var(--safe-bottom); display: grid; grid-template: auto auto 1fr auto / minmax(0, 1fr); grid-template-areas: 'head' 'strip' 'area' 'marks'; }
  .browser.panel { grid-template-columns: minmax(0, 1fr) 340px; grid-template-areas: 'head head' 'strip strip' 'area side' 'marks marks'; }
  header { grid-area: head; position: relative; display: flex; align-items: center; gap: 0.35rem; padding: calc(var(--safe-top) + 0.4rem) 0.6rem 0.4rem; background: var(--card); }
  .arrows { display: flex; }
  form { flex: 1; min-width: 0; display: flex; align-items: center; max-width: 720px; margin-inline: auto; background: var(--night); border-radius: 14px; height: 44px; }
  form input { flex: 1; min-width: 0; height: 100%; border: 0; outline: 0; background: none; text-align: left; user-select: text; }
  .address { flex: 1; min-width: 0; height: 100%; text-align: center; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .on { color: var(--sun); }
  .marks { display: flex; gap: 0.4rem; }
  .marks.bottom { display: none; grid-area: marks; padding: 0.4rem 0.6rem; background: var(--card); }
  .mark { padding-inline: 0.85rem; white-space: nowrap; }
  .mark.on, .mark.on:hover:not(:disabled) { background: var(--good); color: #04210f; }
  :global(:root[data-theme='light']) .mark.on { color: #fff; }
  .shield { display: flex; align-items: center; gap: 0.35rem; min-height: 44px; padding: 0 0.7rem; color: var(--good); font-weight: 600; border-radius: 12px; }
  .shield:hover:not(:disabled) { background: color-mix(in srgb, var(--ink) 10%, transparent); }
  .shield.off { color: var(--muted); }
  .loading { position: absolute; inset: auto 0 0 0; height: 2px; background: linear-gradient(90deg, transparent, var(--sun), transparent); background-size: 40% 100%; background-repeat: no-repeat; animation: load 1.1s linear infinite; }
  @keyframes load { from { background-position: -40% 0; } to { background-position: 140% 0; } }
  .strip { grid-area: strip; display: flex; align-items: center; gap: 0.6rem; padding: 0.3rem 1rem; background: var(--night); }
  .strip span { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .area { grid-area: area; background: #000; min-height: 0; }
  .side { grid-area: side; min-height: 0; }
  .crash { height: 100%; display: grid; place-content: center; justify-items: center; gap: 1rem; color: #f4f6fd; }
  @media (max-width: 1000px) { .marks.top span { display: none; } }
  @media (max-width: 760px) {
    .arrows, .marks.top { display: none; }
    .marks.bottom { display: flex; }
    .marks.bottom :global(.mark) { flex: 1; }
    header { gap: 0.1rem; padding-inline: 0.3rem; }
    .shield { padding: 0 0.4rem; }
    .cc { width: 48px; padding: 0; } .cc span { display: none; }
    .browser.panel { grid-template: auto auto minmax(180px, 38%) auto minmax(0, 1fr) / minmax(0, 1fr); grid-template-areas: 'head' 'strip' 'area' 'marks' 'side'; }
    .side { border: 0; }
  }
</style>
