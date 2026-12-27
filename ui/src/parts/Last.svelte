<script lang="ts">
  import { app } from '../lib/state.svelte';
  import { clock, episodeText } from '../lib/text';
  import type { Entry } from '../lib/types';
  import Icon from './Icon.svelte';
  import Poster from './Poster.svelte';
  let { film }: { film: Entry } = $props();
  const share = $derived(film.duration ? Math.min(1, film.position / film.duration) : 0);
</script>

<button class="last" onclick={() => app.open(film.url, { position: film.position, duration: film.duration })}>
  <Poster image={film.image} page={film.url} name={film.name} />
  <span class="text">
    <small>دوایین سەیرکراو</small>
    <b dir="auto">{film.name}</b>
    {#if episodeText(film)}<span class="ep">{episodeText(film)}</span>{/if}
    <span class="bar"><i style:width="{share * 100}%"></i></span>
    <span class="time">{clock(film.position)} لە {clock(film.duration)}</span>
    <span class="go"><Icon name="play" size={18} fill /> بەردەوام بە</span>
  </span>
</button>

<style>
  .last { position: relative; display: flex; flex-direction: row-reverse; justify-content: space-between; align-items: center; gap: 1.1rem; min-width: 0; text-align: right; border-radius: 20px; }
  .last > :global(.poster) { width: 148px; flex: none; box-shadow: 0 12px 34px rgba(4, 7, 18, 0.45); transition: transform 0.16s ease-out; }
  .last:hover > :global(.poster) { transform: translateY(-3px); }
  .text { flex: 1; min-width: 0; display: grid; justify-items: start; gap: 0.2rem; }
  small { font-size: 0.92rem; opacity: 0.8; }
  b { font-size: 1.35rem; line-height: 1.4; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; overflow-wrap: anywhere; }
  .ep { font-weight: 600; }
  .bar { justify-self: stretch; height: 6px; margin-top: 0.5rem; border-radius: 3px; background: color-mix(in srgb, var(--ink) 24%, transparent); overflow: hidden; }
  .bar i { display: block; height: 100%; border-radius: 3px; background: var(--sun); }
  .time { font-size: 0.9rem; opacity: 0.85; }
  .go { display: inline-flex; align-items: center; gap: 0.45rem; margin-top: 0.45rem; min-height: 42px; padding: 0.2rem 1.05rem; border-radius: 12px; background: var(--sun); color: var(--on-sun); font-weight: 600; }
  :global(:root[data-theme='light']) .bar i { background: var(--ink); }
  :global(:root[data-theme='light']) .go { background: var(--ink); color: #fff; }
  @media (max-width: 760px) {
    .last { width: 100%; gap: 0.9rem; flex-direction: row; }
    .last > :global(.poster) { width: 96px; }
    b { font-size: 1.12rem; }
    .bar { margin-top: 0.3rem; width: 80%; }
    .go { min-height: 38px; margin-top: 0.25rem; }
  }
</style>
