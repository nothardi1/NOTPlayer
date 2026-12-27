<script lang="ts">
  import { lookOf } from '../lib/icons.svelte';
  import type { Site } from '../lib/types';
  import Icon from './Icon.svelte';
  import SiteIcon from './SiteIcon.svelte';
  let { site, live = false, onopen, onremove }: { site: Site; live?: boolean; onopen: (url: string) => void; onremove?: () => void } = $props();
  const tint = $derived(lookOf(site.url).tint);
</script>

<div class="tile" style:--tint={tint}>
  <button class="open" onclick={() => onopen(site.url)}>
    <span class="art"><SiteIcon url={site.url} name={site.title} /></span>
    <span class="foot"><span class="name" dir="auto">{site.title}</span>{#if live}<span class="live">ڕاستەوخۆ</span>{/if}</span>
  </button>
  {#if onremove}
    <button class="remove" onclick={onremove} aria-label="لابردنی {site.title}"><Icon name="close" size={16} /></button>
  {/if}
</div>

<style>
  .tile { position: relative; }
  .open { display: flex; flex-direction: column; width: 100%; border-radius: 20px; overflow: hidden; background: var(--card); text-align: start; transition: transform 0.16s ease-out, box-shadow 0.16s ease-out; }
  .open:hover, .open:focus-visible { transform: translateY(-3px); box-shadow: 0 0 0 2px var(--tint); }
  .open:active { transform: scale(0.98); }
  .art { display: grid; place-items: center; height: 104px; background: var(--card-2); background: linear-gradient(200deg, color-mix(in srgb, var(--tint) 78%, var(--card)), color-mix(in srgb, var(--tint) 26%, var(--card))); }
  .foot { display: flex; align-items: center; justify-content: space-between; gap: 0.5rem; padding: 0.6rem 0.9rem 0.7rem; }
  .name { font-weight: 600; line-height: 1.5; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .live { display: inline-flex; align-items: center; gap: 0.3rem; flex: none; color: var(--live); font-size: 0.8rem; font-weight: 600; }
  .live::before { content: ''; width: 7px; height: 7px; border-radius: 50%; background: currentColor; }
  .remove { position: absolute; top: 8px; inset-inline-end: 8px; width: 32px; height: 32px; display: grid; place-items: center; border-radius: 10px; background: var(--veil); opacity: 0; transition: opacity 0.12s; }
  .tile:hover .remove, .remove:focus-visible { opacity: 1; }
  @media (hover: none) { .remove { opacity: 1; } }
  @media (max-width: 760px) { .art { height: 88px; } .foot { padding: 0.5rem 0.75rem 0.6rem; } .live { font-size: 0; gap: 0; } }
</style>
