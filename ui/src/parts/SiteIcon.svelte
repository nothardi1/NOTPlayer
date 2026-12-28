<script lang="ts">
  import { lookOf } from '../lib/icons.svelte';
  import { hostOf } from '../lib/sites';
  let { url, name, size = 56 }: { url: string; name: string; size?: number } = $props();
  const look = $derived(lookOf(url));
  const letter = $derived([...(name || hostOf(url)).trim()][0]?.toUpperCase() ?? '•');
</script>

<span class={['icon', { plain: !look.src }]} style:--s="{size}px" style:--tint={look.tint} aria-hidden="true">
  {#if look.src}<img src={look.src} alt="" draggable="false" />{:else}<b>{letter}</b>{/if}
</span>

<style>
  .icon { display: grid; place-items: center; width: var(--s); height: var(--s); flex: none; border-radius: calc(var(--s) * 0.26); overflow: hidden; background: #fff; }
  .icon.plain { background: var(--tint); }
  img { width: 100%; height: 100%; object-fit: contain; padding: calc(var(--s) * 0.1); }
  b { color: #fff; font-size: calc(var(--s) * 0.5); line-height: 1; font-weight: 700; }
</style>
