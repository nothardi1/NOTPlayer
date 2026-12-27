<script lang="ts">
  import GeminiKey from './GeminiKey.svelte';
  import Icon from './Icon.svelte';
  import { api } from '../lib/api';
  import { app } from '../lib/state.svelte';
  import type { SubSession } from '../lib/subs.svelte';
  import { num } from '../lib/text';
  import type { Found } from '../lib/types';

  let { subs, page = false, video = true, onclose }: { subs: SubSession; page?: boolean; video?: boolean; onclose?: () => void } = $props();

  let files: HTMLInputElement;
  let searching = $state(false);
  let query = $state('');
  let results = $state<Found[] | null>(null);
  let busy = $state(false);

  const total = $derived(subs.source.length);
  const percent = $derived(total ? Math.round((subs.translated / total) * 100) : 0);
  const seconds = $derived(num((Math.abs(subs.shift) / 1000).toFixed(1)));

  async function pick(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = '';
    if (file && (await subs.openFile(file))) subs.begin();
  }
  async function search(e: SubmitEvent) {
    e.preventDefault();
    if (!query.trim()) return;
    busy = true;
    try { results = await api.search(query); } catch (err) { app.fail(err); }
    busy = false;
  }
  async function take(f: Found) {
    busy = true;
    try {
      subs.load(await api.download(f.fileId), f.title || f.release);
      searching = false;
      results = null;
      subs.begin();
    } catch (err) { app.fail(err); }
    busy = false;
  }
  /** The key was just added: start with what is open, or with the best subtitle of the page. */
  async function start() {
    if (!subs.source.length) await subs.found(subs.tracks);
    if (!subs.working) subs.translate();
  }
  function look() {
    app.save();
    subs.refresh();
  }
</script>

<aside class="scroll" aria-label="ژێرنووس">
  <header>
    <h2>ژێرنووس</h2>
    {#if onclose}<button class="icon-btn" onclick={onclose} aria-label="داخستن"><Icon name="close" /></button>{/if}
  </header>

  {#if page && subs.tracks.length}
    <fieldset>
      <legend>لەم پەڕەیەدا دۆزرایەوە</legend>
      {#each subs.tracks as t (t.id)}
        <label class="track">
          <input type="radio" name="track" checked={subs.trackId === t.id} onchange={() => subs.useTrack(t).then(() => subs.begin())} />
          <span dir="auto">{t.label || t.lang || 'بێ ناو'}</span>
          <small>{num(t.count)} دێڕ</small>
        </label>
      {/each}
    </fieldset>
  {:else if page && !total}
    <p class="note">هێشتا هیچ ژێرنووسێک نەدۆزراوەتەوە. ڤیدیۆکە لێبدە و ژێرنووسی ئینگلیزی (CC) لە لێدەری ماڵپەڕەکە چالاک بکە، یان فایلێکی خۆت بکەرەوە.</p>
  {/if}

  <div class="row">
    <button class="btn" onclick={() => files.click()}><Icon name="file" size={18} /> کردنەوەی فایل</button>
    <button class="btn" aria-expanded={searching} onclick={() => (searching = !searching)}><Icon name="search" size={18} /> گەڕان</button>
    <input bind:this={files} type="file" accept=".srt,.vtt,.ass,.ssa,.zip,application/x-subrip,text/vtt,application/zip" hidden onchange={pick} />
  </div>

  {#if searching}
    {#if app.settings.openSubsKey.trim()}
      <form onsubmit={search}>
        <input class="field" bind:value={query} placeholder="ناوی فیلم بە ئینگلیزی" aria-label="ناوی فیلم" dir="auto" />
        <button class="btn" disabled={busy || !query.trim()}>بگەڕێ</button>
      </form>
      {#if results}
        <ul>
          {#each results as r (r.fileId)}
            <li><button disabled={busy} onclick={() => take(r)}><b dir="auto">{r.title}</b><small dir="ltr">{r.release}</small><i>{r.language === 'ku' ? 'کوردی' : 'ئینگلیزی'}</i></button></li>
          {:else}<li class="note">هیچ ژێرنووسێک بەم ناوە نەدۆزرایەوە.</li>{/each}
        </ul>
      {/if}
    {:else}
      <p class="note">بۆ گەڕان لە OpenSubtitles کلیلێکی خۆڕایی پێویستە. <button class="link" onclick={() => (app.view = 'settings')}>لە ڕێکخستنەکان زیادی بکە</button></p>
    {/if}
  {/if}

  {#if !app.canTranslate && !subs.isKurdish && (total || subs.tracks.length)}<GeminiKey onready={start} />{/if}

  {#if total}
    <section>
      {#if subs.isKurdish}
        <p class="note">ئەم ژێرنووسە پێشتر بە کوردییە و پێویستی بە وەرگێڕان نییە.</p>
      {:else if app.canTranslate || subs.translated}
        <div class={['bar', { busy: subs.working }]} role="progressbar" aria-label="وەرگێڕان" aria-valuenow={percent} aria-valuemin="0" aria-valuemax="100"><span style:width="{percent}%"></span></div>
        <p class="count" aria-live="polite">{subs.waiting || (subs.working && !subs.translated ? 'وەرگێڕان دەستی پێکرد. یەکەم دێڕەکان لە ڕێگەدان…' : `${num(subs.translated)} لە ${num(total)} دێڕ کراوە بە کوردی`)}</p>
        {#if subs.working}
          <button class="btn wide" onclick={() => subs.stop()}>وەستاندنی وەرگێڕان</button>
        {:else if subs.translated < total && !subs.needsKey}
          <button class="btn main wide" onclick={() => subs.translate()}>{subs.translated ? 'تەواوکردنی وەرگێڕان' : 'وەرگێڕان بۆ کوردی'}</button>
        {/if}
        {#if subs.error}
          <div class="error" role="alert"><p>{subs.error}</p>{#if subs.detail}<small dir="ltr">{subs.detail}</small>{/if}</div>
          {#if subs.needsKey}<GeminiKey onready={start} />{/if}
        {/if}
      {/if}
    </section>

    <section class="look">
      {#if video}<label class="switch"><span>پیشاندان لەسەر ڤیدیۆ</span><input type="checkbox" checked={subs.visible} onchange={() => subs.toggle()} /></label>{/if}
      <div class="line">
        <span>کات</span>
        <div class="stepper">
          <button class="icon-btn" onclick={() => subs.move(-500)} aria-label="نیو چرکە زووتر">−</button>
          <output>{subs.shift === 0 ? 'وەک خۆی' : seconds + (subs.shift < 0 ? ' چ زووتر' : ' چ درەنگتر')}</output>
          <button class="icon-btn" onclick={() => subs.move(500)} aria-label="نیو چرکە درەنگتر">+</button>
        </div>
      </div>
      {#if video}
      <label class="line"><span>قەبارە</span><input type="range" min="0.7" max="1.8" step="0.05" bind:value={app.settings.subSize} oninput={look} /></label>
      <label class="line"><span>بەرزی</span><input type="range" min="2" max="40" step="1" bind:value={app.settings.subPosition} oninput={look} /></label>
      {/if}
      <button class="btn wide" onclick={() => subs.save()}><Icon name="save" size={18} /> پاشەکەوتکردن وەک SRT</button>
    </section>
  {/if}
</aside>

<style>
  aside { height: 100%; padding: 0.9rem 1.1rem 1.4rem; background: var(--card); display: flex; flex-direction: column; gap: 1rem; }
  header { display: flex; align-items: center; justify-content: space-between; min-height: 44px; }
  fieldset { border: 0; padding: 0; }
  legend { color: var(--muted); margin-bottom: 0.25rem; padding: 0; }
  .track { display: grid; grid-template-columns: auto 1fr auto; align-items: center; gap: 0.6rem; min-height: 44px; border-bottom: 1px solid var(--line); cursor: pointer; }
  .track span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; text-align: right; }
  small, .count, .note { color: var(--muted); font-size: 0.92rem; }
  .row { display: grid; grid-template-columns: 1fr 1fr; gap: 0.6rem; }
  .row .btn { padding-inline: 0.5rem; }
  form { display: flex; gap: 0.5rem; }
  ul { list-style: none; padding: 0; max-height: 260px; overflow-y: auto; }
  li button { display: grid; grid-template-columns: 1fr auto; width: 100%; text-align: start; padding: 0.5rem 0; border-bottom: 1px solid var(--line); }
  li b { font-weight: 600; } li i { font-style: normal; color: var(--good); font-size: 0.9rem; grid-row: 1; grid-column: 2; }
  li small { grid-column: 1 / -1; text-align: end; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .bar { height: 8px; background: var(--night); border-radius: 4px; overflow: hidden; }
  .bar span { display: block; height: 100%; background: var(--sun); border-radius: 4px; transition: width 0.3s; }
  .bar.busy { background: linear-gradient(90deg, var(--night) 30%, color-mix(in srgb, var(--sun) 55%, var(--night)) 50%, var(--night) 70%) 0 0 / 220% 100%; animation: move 1.4s linear infinite; }
  @keyframes move { from { background-position: 160% 0; } to { background-position: -60% 0; } }
  .count { margin: 0.35rem 0 0.7rem; }
  .wide { width: 100%; }
  .error { color: var(--live); font-size: 0.95rem; margin: 0.6rem 0; }
  .error small { display: block; margin-top: 0.3rem; font-size: 0.8rem; overflow-wrap: anywhere; user-select: text; }
  .link { color: var(--sun); text-decoration: underline; text-underline-offset: 4px; }
  .look { display: flex; flex-direction: column; gap: 0.5rem; padding-top: 0.6rem; border-top: 1px solid var(--line); }
  .line, .switch { display: flex; align-items: center; justify-content: space-between; gap: 1rem; min-height: 44px; }
  .line input[type='range'] { flex: 1; max-width: 190px; }
  .stepper { display: flex; align-items: center; }
  .stepper button { font-size: 1.4rem; line-height: 1; }
  output { min-width: 6.2em; text-align: center; }
  input[type='range'], input[type='radio'], input[type='checkbox'] { accent-color: var(--sun); }
  .switch input { width: 22px; height: 22px; }
</style>
