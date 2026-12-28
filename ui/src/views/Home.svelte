<script lang="ts">
  import AddSite from '../parts/AddSite.svelte';
  import Icon from '../parts/Icon.svelte';
  import Film from '../parts/Film.svelte';
  import Last from '../parts/Last.svelte';
  import SiteIcon from '../parts/SiteIcon.svelte';
  import Tile from '../parts/Tile.svelte';
  import Update from '../parts/Update.svelte';
  import { lookOf } from '../lib/icons.svelte';
  import { finder } from '../lib/finder.svelte';
  import { library } from '../lib/library.svelte';
  import { hostOf, isAddress, toUrl } from '../lib/sites';
  import { app } from '../lib/state.svelte';
  import { span } from '../lib/text';

  let query = $state('');
  let adder: ReturnType<typeof AddSite>;
  const s = $derived(app.settings);
  const open = (url: string) => app.open(url);

  // The 21 rays of the sun on the Kurdish flag.
  const rays = Array.from({ length: 21 }, (_, i) => {
    const at = (r: number, d: number) => { const a = ((i + d) / 21) * 2 * Math.PI - Math.PI / 2; return `${(r * Math.cos(a)).toFixed(1)} ${(r * Math.sin(a)).toFixed(1)}`; };
    return `M${at(70, -0.49)}L${at(100, 0)}L${at(70, 0.49)}Z`;
  }).join('');

  function go(e: SubmitEvent) {
    e.preventDefault();
    if (isAddress(query)) open(toUrl(query, s.search));
    else if (query.trim()) { finder.run(query); app.view = 'search'; }
  }
  function remove(url: string) {
    s.bookmarks = s.bookmarks.filter((b) => b.url !== url);
    app.save();
  }
</script>

<div class="home scroll">
  <header class={{ watched: library.last }}>
    <svg viewBox="-100 -100 200 200" aria-hidden="true"><path d={rays} /><circle r="66" /></svg>
    <div class="ask">
    <h1>ئەمشەو چی ببینین؟</h1>
    <form onsubmit={go} role="search">
      <Icon name="search" />
      <input bind:value={query} placeholder="ناوی فیلم، زنجیرە یان ماڵپەڕ" aria-label="ناوی فیلم، زنجیرە یان ناونیشانی ماڵپەڕ" autocomplete="off" autocapitalize="none" spellcheck="false" enterkeyhint="go" dir="auto" />
      <button class="btn main" disabled={!query.trim()}>{isAddress(query) ? 'بکەرەوە' : 'بگەڕێ'}</button>
    </form>
    {#if library.milliseconds >= 60_000}<p class="total"><Icon name="clock" size={18} /> <bdi dir="rtl">کۆی کاتی سەیرکردنت:</bdi> <b>{span(library.milliseconds)}</b></p>{/if}
    </div>
    {#if library.last}<Last film={library.last} />{/if}
  </header>

  <Update />

  {#if library.later.length}
    <section>
      <div class="head"><h2>دواتر سەیری دەکەم</h2><button class="btn" onclick={() => (app.view = 'list')}>هەمووی</button></div>
      <div class="films">{#each library.later.slice(0, 14) as f (f.key)}<Film film={f} />{/each}</div>
    </section>
  {/if}

  <section>
    <h2>ماڵپەڕەکانم</h2>
    <div class="tiles">
      {#each s.bookmarks as b (b.url)}<Tile site={b} onopen={open} onremove={() => remove(b.url)} />{/each}
      <button class={['add', { first: !s.bookmarks.length }]} onclick={() => adder.open()}>
        <Icon name="plus" size={28} /><span>زیادکردنی ماڵپەڕ</span>
        {#if !s.bookmarks.length}<small>ماڵپەڕێک کە حەزت لێیەتی لێرە دایبنێ.</small>{/if}
      </button>
    </div>
  </section>

  {#if app.noList}
    <section class="offline">
      <p>لیستی ماڵپەڕەکان دانەبەزی. هێڵی ئینتەرنێتەکەت بپشکنە.</p>
      <button class="btn" onclick={() => app.refreshSites()}><Icon name="reload" size={18} /> دووبارە هەوڵ بدەوە</button>
    </section>
  {/if}

  {#each app.sections as section, n (n + section.title)}
    <section>
      <h2>{section.title}</h2>
      <div class="tiles">
        {#each section.sites as k, i (i + k.url)}
          {#if k.about || k.parts?.length}
            <article style:--tint={lookOf(k.url).tint}>
              <button class="lead" onclick={() => open(k.url)}>
                <SiteIcon url={k.url} name={k.title} size={64} />
                <span><b dir="auto">{k.title}</b>{#if k.about}<small dir="auto">{k.about}</small>{/if}</span>
              </button>
              {#if k.parts?.length}<div class="parts">{#each k.parts as p, n (n)}<button onclick={() => open(p.url)}>{p.title}</button>{/each}</div>{/if}
            </article>
          {:else}<Tile site={k} onopen={open} />{/if}
        {/each}
      </div>
    </section>
  {/each}

  {#if s.recent.length}
    <section>
      <div class="head"><h2>دوایین پەڕەکان</h2><button class="btn" onclick={() => { s.recent = []; app.save(); }}><Icon name="trash" size={18} /> سڕینەوە</button></div>
      <ul>
        {#each s.recent as r (r.url)}
          <li><button onclick={() => open(r.url)}><SiteIcon url={r.url} name={r.title} size={44} /><span><b dir="auto">{r.title}</b><small dir="ltr">{hostOf(r.url)}</small></span></button></li>
        {/each}
      </ul>
    </section>
  {/if}
</div>
<AddSite bind:this={adder} />

<style>
  .home { height: 100%; padding: calc(var(--safe-top) + 1.25rem) clamp(1rem, 2.4vw, 2rem) 2.5rem; display: flex; flex-direction: column; gap: 2rem; }
  .home > :global(*) { flex: none; }
  header { position: relative; overflow: hidden; padding: clamp(1.6rem, 4vw, 3rem) clamp(1.2rem, 4vw, 3rem); border-radius: 28px; background: linear-gradient(75deg, var(--hero-a), var(--hero-b) 62%); }
  header svg { position: absolute; left: -7rem; bottom: -13rem; width: 30rem; fill: var(--sun); }
  header.watched { display: grid; grid-template-columns: minmax(0, 1.25fr) minmax(0, 1fr); align-items: center; gap: clamp(1rem, 3vw, 2.5rem); padding-block: clamp(1.4rem, 2.6vw, 2rem); }
  /* It rises behind the poster, whose left edge is at the padding. */
  header.watched svg { --r: 170px; width: calc(var(--r) * 2); left: calc(clamp(1.2rem, 4vw, 3rem) - var(--r)); bottom: auto; top: calc(50% - var(--r)); }
  .ask { position: relative; min-width: 0; }
  header h1 { font-size: clamp(1.7rem, 3.6vw, 2.7rem); margin-bottom: 1.2rem; }
  .total { display: flex; align-items: center; flex-wrap: wrap; gap: 0.4rem; margin-top: 0.9rem; }
  .total b { font-weight: 700; }
  .films { display: grid; grid-auto-flow: column; grid-auto-columns: 158px; gap: 1rem; overflow-x: auto; margin-inline: -4px; padding: 4px; scrollbar-width: thin; scrollbar-color: var(--line) transparent; }
  form { position: relative; display: flex; align-items: center; gap: 0.75rem; width: min(640px, 100%); min-height: 60px; padding: 0.45rem; padding-inline-start: 1.1rem; background: var(--veil); border-radius: 18px; color: var(--muted); }
  form:focus-within { box-shadow: 0 0 0 3px var(--sun); }
  form input { flex: 1; min-width: 0; height: 48px; border: 0; outline: 0; background: none; color: var(--ink); font-size: 1.08rem; text-align: right; user-select: text; }
  form input::placeholder { color: var(--muted); opacity: 1; }
  form .btn { min-height: 48px; }
  h2 { margin-bottom: 0.85rem; }
  .tiles { display: grid; grid-template-columns: repeat(auto-fill, minmax(168px, 1fr)); grid-auto-flow: dense; gap: 1rem; }
  .add { min-height: 154px; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 0.5rem; border-radius: 20px; border: 2px dashed var(--line); color: var(--muted); font-weight: 600; transition: color 0.15s, border-color 0.15s; }
  .add.first { grid-column: 1 / -1; min-height: 72px; flex-direction: row; justify-content: flex-start; gap: 0.9rem; padding: 0.7rem 1.2rem; text-align: start; }
  .add small { margin-inline-start: auto; font-weight: 400; font-size: 0.92rem; }
  .add:hover { color: var(--ink); border-color: var(--sun); }
  article { grid-column: span 2; display: flex; flex-direction: column; justify-content: space-between; gap: 0.9rem; padding: 1.1rem; border-radius: 20px; background: var(--card); background: linear-gradient(200deg, color-mix(in srgb, var(--tint) 52%, var(--card)), var(--card) 78%); }
  .lead { display: flex; align-items: center; gap: 1rem; text-align: start; }
  .lead b { display: block; font-size: 1.35rem; line-height: 1.4; }
  .lead small { font-size: 0.92rem; opacity: 0.85; display: block; line-height: 1.6; }
  .parts { display: flex; flex-wrap: wrap; gap: 0.4rem; }
  .parts button { min-height: 36px; padding: 0.1rem 0.8rem; border-radius: 10px; background: color-mix(in srgb, var(--ink) 12%, transparent); font-size: 0.92rem; font-weight: 600; }
  .parts button:hover { background: var(--sun); color: var(--on-sun); }
  .offline { display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: 0.8rem; padding: 1rem 1.2rem; border-radius: 18px; background: var(--card); }
  .head { display: flex; align-items: center; justify-content: space-between; margin-bottom: 0.85rem; }
  .head h2 { margin: 0; }
  ul { list-style: none; padding: 0; display: grid; grid-template-columns: repeat(auto-fill, minmax(290px, 1fr)); gap: 0.7rem; }
  li button { display: flex; align-items: center; gap: 0.85rem; width: 100%; padding: 0.7rem; border-radius: 16px; background: var(--card); text-align: start; }
  li button:hover { background: var(--card-2); }
  li span { min-width: 0; }
  li b { display: block; font-weight: 600; line-height: 1.5; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  li small { display: block; color: var(--muted); text-align: right; line-height: 1.4; }
  :global(:root[data-theme='light']) header svg { fill: #fff; opacity: 0.75; }
  @media (max-width: 760px) {
    .home { padding-top: calc(var(--safe-top) + 0.6rem); gap: 1.6rem; padding-bottom: 1.5rem; }
    header { border-radius: 24px; padding: 1.4rem 1.1rem 1.1rem; }
    header svg, header.watched svg { width: 10rem; left: -3.6rem; bottom: auto; top: -4.6rem; }
    header.watched { grid-template-columns: minmax(0, 1fr); gap: 1.2rem; padding-block: 1.2rem 1.1rem; }
    header.watched > :global(.last) { order: -1; }
    header.watched h1 { display: none; }
    .total { font-size: 0.95rem; }
    .films { grid-auto-columns: 124px; gap: 0.8rem; }
    form { min-height: 56px; padding-inline-start: 0.85rem; gap: 0.5rem; }
    form input { font-size: 1rem; }
    .tiles { grid-template-columns: repeat(auto-fill, minmax(142px, 1fr)); gap: 0.8rem; }
    .add { min-height: 132px; }
    .add small { display: none; }
  }
</style>
