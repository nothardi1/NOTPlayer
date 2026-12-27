<script lang="ts">
  import { finder } from '../lib/finder.svelte';
  import { isAddress, toUrl } from '../lib/sites';
  import { app } from '../lib/state.svelte';
  import { num } from '../lib/text';
  import Film from '../parts/Film.svelte';
  import Icon from '../parts/Icon.svelte';
  import SiteIcon from '../parts/SiteIcon.svelte';

  let words = $state(finder.words);
  const done = $derived(finder.groups.filter((g) => !g.busy).length);

  function go(e: SubmitEvent) {
    e.preventDefault();
    if (isAddress(words)) app.open(toUrl(words, app.settings.search));
    else if (words.trim()) finder.run(words);
  }
</script>

<div class="search scroll">
  <header>
    <button class="icon-btn" onclick={() => (app.view = 'home')} aria-label="گەڕانەوە بۆ سەرەکی"><Icon name="right" /></button>
    <form onsubmit={go} role="search">
      <Icon name="search" />
      <input bind:value={words} placeholder="ناوی فیلم یان زنجیرە" aria-label="ناوی فیلم یان زنجیرە" autocomplete="off" autocapitalize="none" spellcheck="false" enterkeyhint="search" dir="auto" />
      <button class="btn main" disabled={!words.trim()}>بگەڕێ</button>
    </form>
  </header>

  <p class="state" role="status">
    {#if finder.busy}لە {num(done)} لە {num(finder.groups.length)} ماڵپەڕدا گەڕا…
    {:else if finder.withResults.length}لە {num(finder.withResults.length)} ماڵپەڕدا دۆزرایەوە.
    {:else}خۆکار هیچ نەدۆزرایەوە. لە خوارەوە ماڵپەڕێک هەڵبژێرە بۆ گەڕان تێیدا.{/if}
  </p>
  {#if finder.busy}<progress max={finder.groups.length} value={done} aria-label="گەڕان"></progress>{/if}

  {#each finder.withResults as g (g.host)}
    <section>
      <div class="head">
        <SiteIcon url={g.site.url} name={g.site.title} size={38} /><h2 dir="auto">{g.site.title}</h2>
        <button class="btn" onclick={() => app.open(g.page)}>هەموو ئەنجامەکان</button>
      </div>
      <div class="row">{#each g.found as f (f.url)}<Film film={f} />{/each}</div>
    </section>
  {/each}

  {#if finder.others.length}
    <section>
      <h2>لەم ماڵپەڕانەدا خۆت بگەڕێ</h2>
      <div class="others">
        {#each finder.others as g (g.host)}
          <button onclick={() => app.open(g.page)}><SiteIcon url={g.site.url} name={g.site.title} size={34} /><span dir="auto">{g.site.title}</span></button>
        {/each}
      </div>
    </section>
  {/if}
  {#if !finder.busy}
    <button class="btn web" onclick={() => app.open(toUrl(finder.words, app.settings.search))}><Icon name="open" size={18} /> گەڕان لە هەموو ئینتەرنێت</button>
  {/if}
</div>

<style>
  .search { height: 100%; padding: calc(var(--safe-top) + 1.25rem) clamp(1rem, 2.4vw, 2rem) 3rem; display: flex; flex-direction: column; gap: 1.4rem; }
  .search > * { flex: none; }
  header { display: flex; align-items: center; gap: 0.5rem; }
  form { flex: 1; max-width: 680px; display: flex; align-items: center; gap: 0.7rem; padding: 0.4rem; padding-inline-start: 1rem; border-radius: 18px; background: var(--card); color: var(--muted); }
  form:focus-within { box-shadow: 0 0 0 3px var(--sun); }
  form input { flex: 1; min-width: 0; height: 46px; border: 0; outline: 0; background: none; color: var(--ink); font-size: 1.05rem; text-align: right; user-select: text; }
  form input::placeholder { color: var(--muted); opacity: 1; }
  .state { color: var(--muted); margin-bottom: -0.6rem; }
  progress { width: min(680px, 100%); height: 6px; accent-color: var(--sun); }
  section { min-width: 0; }
  .head { display: flex; align-items: center; gap: 0.75rem; margin-bottom: 0.8rem; }
  .head h2 { flex: 1; text-align: right; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .row { display: grid; grid-auto-flow: column; grid-auto-columns: 158px; gap: 1rem; overflow-x: auto; margin-inline: -4px; padding: 4px; scrollbar-width: thin; scrollbar-color: var(--line) transparent; }
  section > h2 { margin-bottom: 0.8rem; }
  .others { display: flex; flex-wrap: wrap; gap: 0.6rem; }
  .others button { display: flex; align-items: center; gap: 0.6rem; min-height: 50px; padding: 0.4rem 0.6rem; padding-inline-end: 1.1rem; border-radius: 15px; background: var(--card); font-weight: 600; max-width: 100%; }
  .others button:hover { background: var(--card-2); }
  .others span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .web { align-self: flex-start; }
  @media (max-width: 760px) { .search { padding-top: calc(var(--safe-top) + 0.7rem); } header .icon-btn { margin-inline-start: -0.5rem; } .row { grid-auto-columns: 124px; gap: 0.8rem; } }
</style>
