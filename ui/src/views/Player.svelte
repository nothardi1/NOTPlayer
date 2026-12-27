<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from '../lib/api';
  import Icon from '../parts/Icon.svelte';
  import SubPanel from '../parts/SubPanel.svelte';
  import { library } from '../lib/library.svelte';
  import { app } from '../lib/state.svelte';
  import { SubSession } from '../lib/subs.svelte';
  import { clock, num } from '../lib/text';
  import type { Cue } from '../lib/types';

  let stage = $state<HTMLDivElement>();
  let video = $state<HTMLVideoElement>();
  let files: HTMLInputElement;
  let src = $state('');
  let name = $state('');
  let time = $state(0);
  let duration = $state(0);
  let paused = $state(true);
  let volume = $state(1);
  let muted = $state(false);
  let rate = $state(1);
  let panel = $state(false);
  let full = $state(false);
  let awake = $state(true);
  let broken = $state(false);
  let dragging = $state(false);
  let height = $state(0);
  let width = $state(0);
  let cues = $state.raw<Cue[]>([]);
  let shift = $state(0);
  let sleep = 0;

  const line = $derived.by(() => {
    const now = time * 1000 - shift;
    return cues.filter((c) => c.start <= now && c.end > now).slice(-3).map((c) => c.text).join('\n');
  });
  const subs = new SubSession({
    time: () => time * 1000,
    show: (c, s) => { cues = c ?? []; shift = s; },
  });

  $effect(() => subs.follow(time * 1000));

  // Films of one's own count for the total time too.
  onMount(() => {
    const timer = setInterval(() => { if (video && !video.paused && !video.ended) library.play(null, 0, 0, 5000).catch(() => {}); }, 5000);
    return () => { clearInterval(timer); api.keep().catch(() => {}); };
  });

  const SUBTITLE = /\.(srt|vtt|ass|ssa|zip)$/i;
  function take(list: FileList | null | undefined) {
    for (const f of list ?? []) {
      if (SUBTITLE.test(f.name)) {
        subs.openFile(f).then((ok) => { if (ok) subs.begin(); });
        panel = true;
      } else {
        if (src) URL.revokeObjectURL(src);
        src = URL.createObjectURL(f);
        name = f.name.replace(/\.[^.]+$/, '');
        broken = false;
        subs.reset();
        cues = [];
      }
    }
  }
  function wake() {
    awake = true;
    clearTimeout(sleep);
    sleep = window.setTimeout(() => (awake = false), 2600);
  }
  const play = () => { if (video) void (video.paused ? video.play().catch(() => {}) : video.pause()); };
  const skip = (s: number) => { if (video) video.currentTime = Math.min(duration, Math.max(0, video.currentTime + s)); };
  const fullscreen = () => void (document.fullscreenElement ? document.exitFullscreen() : stage?.requestFullscreen().catch(() => {}));

  function keys(e: KeyboardEvent) {
    if (!src || (e.target as HTMLElement).closest('input, select, textarea, button')) return;
    const act: Record<string, () => void> = {
      ' ': play, k: play, f: fullscreen, m: () => (muted = !muted), c: () => subs.toggle(),
      ArrowLeft: () => skip(-10), ArrowRight: () => skip(10),
      ArrowUp: () => (volume = Math.min(1, volume + 0.1)), ArrowDown: () => (volume = Math.max(0, volume - 0.1)),
    };
    if (act[e.key]) { e.preventDefault(); act[e.key]!(); wake(); }
  }
  onMount(() => () => {
    subs.destroy();
    clearTimeout(sleep);
    if (src) URL.revokeObjectURL(src);
  });
</script>

<svelte:window onkeydown={keys} />
<svelte:document onfullscreenchange={() => (full = !!document.fullscreenElement)} />

<div class={['player', { panel }]} role="region" aria-label="لێدەر"
  ondragover={(e) => { e.preventDefault(); dragging = true; }} ondragleave={() => (dragging = false)}
  ondrop={(e) => { e.preventDefault(); dragging = false; take(e.dataTransfer?.files); }}>
  <input bind:this={files} type="file" accept="video/*,.mkv,.srt,.vtt,.ass,.ssa,.zip" multiple hidden onchange={(e) => { take(e.currentTarget.files); e.currentTarget.value = ''; }} />

  {#if !src}
    <div class={['empty', { dragging }]}>
      <h1>فیلمێکی خۆت بکەرەوە</h1>
      <p>ڤیدیۆ و ژێرنووسەکەی پێکەوە هەڵبژێرە، یان ڕایانکێشە بۆ ئێرە. ژێرنووسی ئینگلیزی دەکرێت بە کوردی.</p>
      <button class="btn main" onclick={() => files.click()}><Icon name="file" size={20} /> هەڵبژاردنی فایل</button>
    </div>
  {:else}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class={['stage', { idle: !awake && !paused }]} bind:this={stage} bind:clientHeight={height} bind:clientWidth={width} onpointermove={wake} onpointerdown={wake}>
      <!-- svelte-ignore a11y_media_has_caption -->
      <video bind:this={video} {src} autoplay playsinline bind:currentTime={time} bind:duration bind:paused bind:volume bind:muted bind:playbackRate={rate}
        onclick={play} ondblclick={fullscreen} onerror={() => (broken = true)}></video>
      {#if broken}
        <div class="broken"><p>ئەم جۆرە ڤیدیۆیە لەسەر ئەم ئامێرە ناکرێتەوە. MP4 (H.264) یان WebM تاقی بکەرەوە.</p><button class="btn main" onclick={() => files.click()}>فایلێکی تر</button></div>
      {/if}
      {#if line}
        <div class="subtitle" style:bottom="calc({app.settings.subPosition}% + {awake || paused ? 96 : 0}px)" style:font-size="{Math.max(14, Math.min(height, width * 0.5625) * 0.044 * app.settings.subSize)}px"><span dir="auto">{line}</span></div>
      {/if}
      <div class="controls">
        <b dir="auto">{name}</b>
        <div class="seek" dir="ltr">
          <span>{clock(time * 1000)}</span>
          <input type="range" min="0" max={duration || 0} step="0.1" value={time} oninput={(e) => (time = +e.currentTarget.value)} aria-label="شوێنی ڤیدیۆ" />
          <span>{clock((duration || 0) * 1000)}</span>
        </div>
        <div class="keys" dir="ltr">
          <button class="icon-btn" onclick={play} aria-label={paused ? 'لێدان' : 'وەستاندن'}><Icon name={paused ? 'play' : 'pause'} fill={paused} size={26} /></button>
          <button class="icon-btn" onclick={() => skip(-10)} aria-label="١٠ چرکە بۆ دواوە"><Icon name="rewind" size={24} /><small>{num(10)}</small></button>
          <button class="icon-btn" onclick={() => skip(10)} aria-label="١٠ چرکە بۆ پێشەوە"><Icon name="skip" size={24} /><small>{num(10)}</small></button>
          <button class="icon-btn" onclick={() => (muted = !muted)} aria-label={muted ? 'دەنگ بکەرەوە' : 'بێدەنگ'}><Icon name={muted ? 'mute' : 'volume'} /></button>
          <input class="vol" type="range" min="0" max="1" step="0.05" bind:value={volume} aria-label="دەنگ" />
          <i></i>
          <select bind:value={rate} aria-label="خێرایی">{#each [0.75, 1, 1.25, 1.5, 2] as r (r)}<option value={r}>{num(r)}×</option>{/each}</select>
          <button class="icon-btn" onclick={() => files.click()} aria-label="فایلێکی تر"><Icon name="file" /></button>
          <button class={['icon-btn', { on: panel }]} onclick={() => { if (full) document.exitFullscreen(); panel = !panel; }} aria-label="ژێرنووس" aria-pressed={panel}><Icon name="subs" /></button>
          <button class="icon-btn" onclick={fullscreen} aria-label="پڕ شاشە"><Icon name="full" /></button>
        </div>
      </div>
    </div>
    {#if panel}<div class="side"><SubPanel {subs} onclose={() => (panel = false)} /></div>{/if}
  {/if}
</div>

<style>
  .player { height: 100%; display: grid; grid-template-columns: minmax(0, 1fr); }
  .player.panel { grid-template-columns: minmax(0, 1fr) 340px; }
  .empty { grid-column: 1 / -1; display: flex; flex-direction: column; justify-content: center; align-items: flex-start; gap: 0.9rem; padding: 2rem clamp(1.2rem, 8vw, 7rem); margin: 1.5rem; border-radius: 28px; background: var(--card); }
  .empty.dragging { box-shadow: inset 0 0 0 3px var(--sun); }
  .empty p { color: var(--muted); max-width: 46ch; margin-bottom: 0.6rem; }
  .stage { position: relative; background: #000; min-height: 0; min-width: 0; color: #f4f6fd; overflow: hidden; }
  .stage.idle { cursor: none; }
  video { width: 100%; height: 100%; object-fit: contain; display: block; }
  .subtitle { position: absolute; inset-inline: 0; text-align: center; pointer-events: none; transition: bottom 0.15s; }
  .subtitle span { display: inline-block; max-width: 86%; white-space: pre-line; font-weight: 600; line-height: 1.55; padding: 0.05em 0.5em 0.12em; border-radius: 0.3em; color: #fff; background: rgba(8, 10, 14, 0.62); text-shadow: 0 1px 3px rgba(0, 0, 0, 0.9); }
  .controls { position: absolute; inset: auto 0 0 0; padding: 2.6rem 1rem calc(0.5rem + var(--safe-bottom)); background: linear-gradient(transparent, rgba(0, 0, 0, 0.82)); transition: opacity 0.2s; }
  .idle .controls { opacity: 0; pointer-events: none; }
  .idle .controls:focus-within { opacity: 1; pointer-events: auto; }
  .controls b { display: block; font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .seek, .keys { display: flex; align-items: center; gap: 0.7rem; }
  .keys { gap: 0.2rem; }
  .seek input { flex: 1; min-width: 0; height: 28px; }
  .keys i { flex: 1; }
  .keys small { position: absolute; font-size: 0.62rem; font-weight: 700; line-height: 1; }
  .keys select { background: transparent; border: 0; min-height: 44px; }
  .keys option { color: #121a33; background: #fff; }
  .vol { width: 90px; }
  input[type='range'] { accent-color: #ffb833; }
  .on { color: #ffb833; }
  .side { min-height: 0; }
  .broken { position: absolute; inset: 0; display: grid; place-content: center; justify-items: center; gap: 1rem; padding: 2rem; text-align: center; background: #000; }
  @media (max-width: 760px) {
    .player { padding-top: var(--safe-top); }
    .player.panel { grid-template: 40% minmax(0, 1fr) / minmax(0, 1fr); }
    .side { border: 0; }
    .vol { display: none; }
    .controls { padding-inline: 0.7rem; }
    .keys { gap: 0; } .keys .icon-btn { width: 40px; }
    .empty { margin: 1rem; }
  }
</style>
