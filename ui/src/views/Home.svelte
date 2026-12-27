<script lang="ts">
  import Icon from '../parts/Icon.svelte';
  import Tile from '../parts/Tile.svelte';
  import Weave from '../parts/Weave.svelte';
  import { films, hostOf, kurdbin, live, sport, toUrl } from '../lib/sites';
  import { app } from '../lib/state.svelte';

  let query = $state('');
  const s = $derived(app.settings);

  function go(e: SubmitEvent) {
    e.preventDefault();
    if (query.trim()) app.open(toUrl(query, s.search));
  }
  function removeBookmark(url: string) {
    s.bookmarks = s.bookmarks.filter((b) => b.url !== url);
    app.save();
  }
  function clearRecent() {
    s.recent = [];
    app.save();
  }
</script>

<div class="home scroll">
  <form onsubmit={go} role="search">
    <Icon name="search" />
    <input bind:value={query} placeholder="گەڕان یان ناونیشانی ماڵپەڕ" aria-label="گەڕان یان ناونیشان" autocomplete="off" autocapitalize="none" spellcheck="false" enterkeyhint="go" dir="auto" />
    <button class="btn main" disabled={!query.trim()}>بکەرەوە</button>
  </form>

  {#if s.bookmarks.length}
    <section>
      <h2>ماڵپەڕەکانم</h2>
      <div class="tiles">
        {#each s.bookmarks as b (b.url)}<Tile site={b} onopen={(u) => app.open(u)} onremove={() => removeBookmark(b.url)} />{/each}
      </div>
    </section>
  {/if}

  <section>
    <h2>فیلم و زنجیرە</h2>
    <div class="films">
      <article>
        <button class="art" onclick={() => app.open(kurdbin.url)} aria-label={kurdbin.title}><Weave name="kurdbin.kurdsat.tv" width={64} height={26} /></button>
        <div class="about">
          <h3>{kurdbin.title}</h3>
          <p>{kurdbin.about}</p>
          <div class="parts">
            {#each kurdbin.parts as p (p.url)}<button onclick={() => app.open(p.url)}>{p.title}</button>{/each}
          </div>
        </div>
      </article>
      <div class="tiles side">
        {#each films as f (f.url)}<Tile site={f} onopen={(u) => app.open(u)} />{/each}
      </div>
    </div>
  </section>

  <section>
    <h2>پەخشی ڕاستەوخۆ</h2>
    <div class="tiles">{#each live as c (c.url)}<Tile site={c} onopen={(u) => app.open(u)} />{/each}</div>
  </section>

  <section>
    <h2>وەرزش</h2>
    <div class="tiles">{#each sport as c (c.url)}<Tile site={c} onopen={(u) => app.open(u)} />{/each}</div>
  </section>

  {#if s.recent.length}
    <section>
      <div class="head">
        <h2>دوایین پەڕەکان</h2>
        <button class="btn" onclick={clearRecent}>سڕینەوەی هەموو</button>
      </div>
      <ul>
        {#each s.recent as r (r.url)}
          <li><button onclick={() => app.open(r.url)}><span dir="auto">{r.title}</span><small dir="ltr">{hostOf(r.url)}</small></button></li>
        {/each}
      </ul>
    </section>
  {:else if !s.bookmarks.length}
    <p class="hint">هەر ماڵپەڕێک بکەرەوە و ئەستێرەکەی دابگرە، ئینجا لێرە دەیبینیتەوە.</p>
  {/if}
</div>

<style>
  .home { height: 100%; padding: calc(var(--safe-top) + 1.75rem) clamp(1rem, 4vw, 3.25rem) 3rem; }
  form { display: flex; align-items: center; gap: 0.75rem; max-width: 860px; min-height: 60px; padding: 0.4rem; padding-inline-start: 1.1rem; background: var(--raised); border: 1px solid var(--line); border-radius: 8px; color: var(--muted); }
  form:focus-within { border-color: var(--brass); }
  form input { flex: 1; min-width: 0; height: 44px; border: 0; outline: 0; background: none; color: var(--ink); font-size: 1.1rem; text-align: right; user-select: text; }
  form input::placeholder { color: var(--muted); opacity: 1; }
  section { margin-top: 2.4rem; }
  h2 { margin-bottom: 0.9rem; }
  .tiles { display: grid; grid-template-columns: repeat(auto-fill, minmax(158px, 1fr)); gap: 1.1rem; }
  .films { display: grid; grid-template-columns: minmax(0, 2.4fr) minmax(0, 1fr); gap: 1.6rem; align-items: stretch; }
  article { display: grid; grid-template-columns: minmax(180px, 38%) 1fr; background: var(--raised); border-radius: 4px; overflow: hidden; min-height: 268px; }
  .art { display: block; height: 100%; }
  .about { padding: 1.5rem 1.6rem; display: flex; flex-direction: column; }
  h3 { font-size: 1.9rem; font-weight: 700; line-height: 1.3; }
  .about p { color: var(--muted); margin: 0.3rem 0 1.2rem; max-width: 34ch; }
  .parts { display: flex; flex-wrap: wrap; gap: 0.5rem; margin-top: auto; }
  .parts button { min-height: 40px; padding: 0.2rem 0.9rem; border: 1px solid var(--line); border-radius: 4px; font-weight: 600; }
  .parts button:hover { border-color: var(--brass); }
  .side { grid-template-columns: 1fr; gap: 0.7rem; align-content: space-between; }
  .side :global(.weave) { height: 48px; }
  .side :global(.name) { padding-top: 0.2rem; font-size: 0.98rem; }
  .head { display: flex; align-items: center; justify-content: space-between; margin-bottom: 0.6rem; }
  .head h2 { margin: 0; }
  ul { list-style: none; padding: 0; }
  li button { display: flex; width: 100%; align-items: center; justify-content: space-between; gap: 1.5rem; min-height: 48px; text-align: start; border-bottom: 1px solid var(--line); }
  li button:hover span { color: var(--brass); }
  li span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  li small { color: var(--muted); flex: none; }
  .hint { margin-top: 2rem; color: var(--muted); }
  @media (max-width: 980px) {
    .films { grid-template-columns: 1fr; }
    .side { grid-template-columns: repeat(3, 1fr); }
    .side :global(.weave) { height: 76px; }
  }
  @media (max-width: 760px) {
    .home { padding-top: calc(var(--safe-top) + 1rem); padding-bottom: 1.5rem; }
    .tiles { grid-template-columns: repeat(auto-fill, minmax(140px, 1fr)); gap: 0.9rem; }
    .side { grid-template-columns: repeat(3, 1fr); }
    article { grid-template-columns: 1fr; min-height: 0; }
    .art { height: 92px; }
    .about { padding: 1rem 1.1rem 1.2rem; }
    h3 { font-size: 1.6rem; }
    form { min-height: 56px; padding-inline-start: 0.8rem; }
    form input { font-size: 1rem; }
    section { margin-top: 1.9rem; }
  }
</style>
