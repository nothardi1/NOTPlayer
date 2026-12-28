<script lang="ts">
  import { onMount } from 'svelte';
  import { api, on } from '../lib/api';
  import Icon from '../parts/Icon.svelte';
  import { app } from '../lib/state.svelte';
  import { num } from '../lib/text';
  import Update from '../parts/Update.svelte';

  const s = $derived(app.settings);
  let progress = $state<{ done: number; total: number } | null>(null);
  let updating = $state(false);

  onMount(() => {
    const off = on('offline', (p) => (progress = p));
    return () => { off.then((f) => f()); app.save(true); };
  });

  const megabytes = (n: number) => num(Math.round(n / 1e6));
  const updated = $derived(app.shield.updated ? num(new Date(app.shield.updated * 1000).toLocaleDateString('en-GB')) : 'هێشتا نا');

  async function download() {
    progress = { done: 0, total: 912e6 };
    try { await api.offlineDownload(); app.offline = await api.offlineStatus(); app.say('مۆدێلی ئۆفلاین ئامادەیە.'); } catch (e) { app.fail(e); }
    progress = null;
  }
  async function remove() {
    try { await api.offlineRemove(); app.offline = await api.offlineStatus(); } catch (e) { app.fail(e); }
  }
  let checking = $state(false);
  async function check() {
    checking = true;
    try { if (!(await app.checkUpdate())) app.say('ئەمە نوێترین وەشانە.'); } catch (e) { app.fail(e); }
    checking = false;
  }
  async function update() {
    updating = true;
    try { app.shield = await api.shieldUpdate(); app.say('لیستەکان نوێ کرانەوە.'); } catch (e) { app.fail(e); }
    updating = false;
  }
</script>

<div class="settings scroll" oninput={() => app.save()} onchange={() => app.save()}>
  <h1>ڕێکخستنەکان</h1>

  <section>
    <h2>وەرگێڕان بۆ کوردی</h2>
    <div class="choices" role="radiogroup" aria-label="بزوێنەری وەرگێڕان">
      <label class={{ on: s.engine === 'gemini' }}><input type="radio" bind:group={s.engine} value="gemini" />{#if app.shared}<b>خۆکار</b><span>ئامادەیە و پێویستت بە هیچ کلیلێک نییە.</span>{:else}<b>Gemini</b><span>ئۆنلاین، بە کلیلی خۆت. کلیلی خۆڕایی لە Google AI Studio دەست دەکەوێت.</span>{/if}</label>
      <label class={{ on: s.engine === 'compatible' }}><input type="radio" bind:group={s.engine} value="compatible" /><b>خزمەتگوزارییەکی تر</b><span>هەر سێرڤەرێک کە API ـی شێوازی OpenAI هەبێت، یان مۆدێلێک لەسەر کۆمپیوتەرەکەت.</span></label>
      {#if app.offline.available}
        <label class={{ on: s.engine === 'offline' }}><input type="radio" bind:group={s.engine} value="offline" /><b>تەنها ئۆفلاین</b><span>بێ ئینتەرنێت لەسەر ئەم کۆمپیوتەرە. وەرگێڕانەکەی سادەترە.</span></label>
      {/if}
    </div>
    {#if s.engine === 'gemini'}
      <label class="f"><span>{app.shared ? 'کلیلی Gemini ـی خۆت (ئارەزوومەندانە)' : 'کلیلی Gemini'}</span><input class="field" type="password" bind:value={s.geminiKey} dir="ltr" autocomplete="off" /></label>
      <button class="btn" onclick={() => api.keyPage().catch((e) => app.fail(e))}><Icon name="open" size={18} /> وەرگرتنی کلیلی خۆڕایی</button>
      <label class="f"><span>وەرگێڕان</span><select class="field" bind:value={s.geminiModel}>
        <option value="">خێرا، بۆ کاتی سەیرکردن (پێشنیارکراو)</option>
        <option value="gemini-3.8-flash">وردتر، بەڵام هێواشتر</option>
        {#if s.geminiModel && s.geminiModel !== 'gemini-3.8-flash'}<option value={s.geminiModel}>{s.geminiModel}</option>{/if}
      </select></label>
    {:else if s.engine === 'compatible'}
      <label class="f"><span>ناونیشانی API</span><input class="field" bind:value={s.baseUrl} placeholder="http://localhost:11434/v1" dir="ltr" autocomplete="off" spellcheck="false" /></label>
      <label class="f"><span>کلیل، ئەگەر پێویست بوو</span><input class="field" type="password" bind:value={s.apiKey} dir="ltr" autocomplete="off" /></label>
      <label class="f"><span>مۆدێل</span><input class="field" bind:value={s.model} dir="ltr" autocomplete="off" spellcheck="false" /></label>
    {/if}
    <p class="note">کلیلەکان تەنها لەسەر ئەم ئامێرە هەڵدەگیرێن. بۆ وەرگێڕان، دەقی ژێرنووسەکە بۆ ئەو خزمەتگوزارییە دەنێردرێت کە هەڵتبژاردووە.</p>
    <label class="switch"><input type="checkbox" bind:checked={s.autoTranslate} /><span>هەر کە ژێرنووسی ئینگلیزی دۆزرایەوە، خۆکار بیکە بە کوردی</span></label>
  </section>

  {#if app.offline.available}
    <section>
      <h2>مۆدێلی ئۆفلاین</h2>
      {#if progress}
        <progress max={progress.total} value={progress.done} aria-label="دابەزاندن"></progress>
        <p class="note">{megabytes(progress.done)} لە {megabytes(progress.total)} مێگابایت. ئەگەر وەستا، دواتر لە هەمان شوێنەوە بەردەوام دەبێت.</p>
      {:else if app.offline.installed}
        <p>دابەزێنراوە و ئامادەیە.</p>
        {#if s.engine !== 'offline'}<label class="switch"><input type="checkbox" bind:checked={s.offlineBackup} /><span>کاتێک ئینتەرنێت نەبوو، ئەمە بەکار بهێنە</span></label>{/if}
        <button class="btn" onclick={remove}>سڕینەوەی مۆدێلەکە</button>
      {:else}
        <p class="note">نزیکەی {num(910)} مێگابایت. مۆدێلی NLLB ـی Metaیە و تەنها بۆ بەکارهێنانی نابازرگانییە.</p>
        <button class="btn" onclick={download}>دابەزاندنی مۆدێل</button>
      {/if}
    </section>
  {/if}

  <section>
    <h2>ڕێگری لە ڕیکلام</h2>
    <label class="switch"><input type="checkbox" bind:checked={s.shield} /><span>ڕیکلام و پەنجەرەی نەخوازراو ڕابگرە</span></label>
    <div class="line"><p class="note">دوا نوێکردنەوەی لیستەکان: {updated}</p><button class="btn" disabled={updating} onclick={update}>{updating ? 'نوێ دەکرێنەوە…' : 'نوێکردنەوە'}</button></div>
    {#if s.pausedHosts.length}
      <p class="note">لەم ماڵپەڕانە ناچالاکە:</p>
      <ul>{#each s.pausedHosts as h (h)}<li><bdi>{h}</bdi><button class="btn" onclick={() => { s.pausedHosts = s.pausedHosts.filter((x) => x !== h); app.save(); }}>چالاککردنەوە</button></li>{/each}</ul>
    {/if}
  </section>

  <section>
    <h2>گەڕان</h2>
    <label class="f"><span>بزوێنەری گەڕان</span><select class="field" bind:value={s.search}><option value="google">Google</option><option value="duckduckgo">DuckDuckGo</option></select></label>
    <label class="f"><span>کلیلی OpenSubtitles بۆ گەڕانی ژێرنووس</span><input class="field" type="password" bind:value={s.openSubsKey} dir="ltr" autocomplete="off" /></label>
  </section>

  <section>
    <h2>ڕووکار</h2>
    <label class="switch"><input type="checkbox" checked={s.theme === 'light'} onchange={(e) => (s.theme = e.currentTarget.checked ? 'light' : 'dark')} /><span>ڕووکاری ڕووناک</span></label>
  </section>

  <section>
    <h2>نوێکردنەوە</h2>
    <div class="line"><p>وەشانی {num(app.info.version)}</p><button class="btn" disabled={checking} onclick={check}>{checking ? 'دەگەڕێت…' : 'بگەڕێ بۆ وەشانی نوێ'}</button></div>
    <Update />
  </section>
</div>

<style>
  .settings { height: 100%; padding: calc(var(--safe-top) + 1.75rem) clamp(1rem, 4vw, 3.25rem) 3rem; }
  section { max-width: 760px; margin-top: 1rem; padding: 1.3rem 1.4rem; border-radius: 24px; background: var(--card); display: flex; flex-direction: column; align-items: stretch; gap: 0.8rem; }
  section > .btn { align-self: flex-start; }
  .choices { display: grid; gap: 0.6rem; }
  .choices label { display: grid; grid-template-columns: auto 1fr; column-gap: 0.8rem; padding: 0.8rem 1rem; border-radius: 14px; border: 1.5px solid var(--line); cursor: pointer; }
  .choices label.on { border-color: var(--sun); background: var(--card-2); }
  .choices input { grid-row: span 2; margin-top: 0.45rem; width: 18px; height: 18px; }
  .choices span, .note { color: var(--muted); font-size: 0.95rem; }
  .f { display: grid; gap: 0.25rem; }
  .f span { font-weight: 600; }
  .switch { display: flex; align-items: center; gap: 0.8rem; min-height: 44px; cursor: pointer; }
  .switch input { width: 22px; height: 22px; flex: none; }
  input[type='radio'], input[type='checkbox'], progress { accent-color: var(--sun); }
  .line { display: flex; align-items: center; justify-content: space-between; gap: 1rem; flex-wrap: wrap; }
  progress { width: 100%; height: 10px; }
  ul { list-style: none; padding: 0; }
  li { display: flex; align-items: center; justify-content: space-between; gap: 1rem; padding: 0.3rem 0; border-bottom: 1px solid var(--line); }
  .settings :global(aside) { background: var(--card-2); }
  h1 { margin-bottom: 1.2rem; }
</style>
