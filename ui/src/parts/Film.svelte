<script lang="ts">
  import { library } from '../lib/library.svelte';
  import { app } from '../lib/state.svelte';
  import { episodeText } from '../lib/text';
  import type { Entry, Title } from '../lib/types';
  import Icon from './Icon.svelte';
  import Poster from './Poster.svelte';

  let { film, onremove }: { film: Title | Entry; onremove?: () => void } = $props();
  const mine = $derived(library.of(film.key));
  const at = $derived('position' in film && film.duration ? film.position / film.duration : 0);
  const open = () => app.open(film.url, 'position' in film && film.position ? { position: film.position, duration: film.duration } : null);
</script>

<div class="film">
  <button class="open" onclick={open}>
    <Poster image={film.image} page={film.url} name={film.name} progress={at} />
    <b dir="auto">{film.name}</b>
    <small dir="auto">{episodeText(film) || film.site}</small>
  </button>
  <div class="marks">
    <button class={{ on: mine?.watched }} aria-pressed={!!mine?.watched} onclick={() => library.toggle(film, 'watched')} aria-label="سەیرکراو: {film.name}" title="سەیرکراو"><Icon name="watched" size={20} /></button>
    <button class={{ on: mine?.later }} aria-pressed={!!mine?.later} onclick={() => library.toggle(film, 'later')} aria-label="دواتر سەیری دەکەم: {film.name}" title="دواتر سەیری دەکەم"><Icon name="later" size={20} fill={!!mine?.later} /></button>
    {#if onremove}<button onclick={onremove} aria-label="لابردن لە مێژوو: {film.name}" title="لابردن"><Icon name="close" size={18} /></button>{/if}
  </div>
</div>

<style>
  .film { position: relative; min-width: 0; }
  .open { display: block; width: 100%; text-align: right; border-radius: 18px; }
  .open > :global(.poster) { transition: transform 0.16s ease-out, box-shadow 0.16s ease-out; }
  .open:hover > :global(.poster), .open:focus-visible > :global(.poster) { box-shadow: 0 0 0 3px var(--sun); }
  .open:active > :global(.poster) { transform: scale(0.98); }
  b { margin-top: 0.55rem; font-weight: 600; line-height: 1.45; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; overflow-wrap: anywhere; }
  small { display: block; color: var(--muted); font-size: 0.88rem; line-height: 1.5; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .marks { position: absolute; top: 8px; inset-inline-start: 8px; display: flex; flex-direction: column; gap: 6px; }
  .marks button { width: 38px; height: 38px; display: grid; place-items: center; border-radius: 12px; background: var(--veil); opacity: 0; transition: opacity 0.12s; }
  .marks button:hover { background: var(--card); }
  .marks .on { order: -1; opacity: 1; background: var(--sun); color: var(--on-sun); }
  .marks .on:hover { background: var(--sun); }
  .film:hover .marks button, .marks button:focus-visible { opacity: 1; }
  @media (hover: none) { .marks button { opacity: 1; } }
</style>
