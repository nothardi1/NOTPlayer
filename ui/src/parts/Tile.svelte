<script lang="ts">
  import { hostOf } from '../lib/sites';
  import type { Site } from '../lib/types';
  import Weave from './Weave.svelte';
  import Icon from './Icon.svelte';
  let { site, onopen, onremove }: { site: Site; onopen: (url: string) => void; onremove?: () => void } = $props();
</script>

<div class="tile">
  <button class="open" onclick={() => onopen(site.url)}>
    <span class="weave"><Weave name={hostOf(site.url)} /></span>
    <span class="name" dir="auto">{site.title}</span>
  </button>
  {#if onremove}
    <button class="remove" onclick={onremove} aria-label="لابردنی {site.title}"><Icon name="close" size={16} /></button>
  {/if}
</div>

<style>
  .tile { position: relative; }
  .open { display: block; width: 100%; text-align: start; border-radius: 4px; }
  .weave { display: block; height: 96px; overflow: hidden; border-radius: 4px; transition: transform 0.16s ease-out; }
  .open:hover .weave, .open:focus-visible .weave { transform: translateY(-4px); }
  .name { display: block; padding-top: 0.45rem; font-size: 1.05rem; font-weight: 600; line-height: 1.5; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .remove { position: absolute; top: 6px; inset-inline-end: 6px; width: 32px; height: 32px; display: grid; place-items: center; border-radius: 4px; background: var(--ground); }
  @media (max-width: 760px) { .weave { height: 76px; } .name { font-size: 1rem; } }
</style>
