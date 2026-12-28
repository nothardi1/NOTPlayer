<script lang="ts">
  import { library } from '../lib/library.svelte';
  let { size = 48 }: { size?: number } = $props();
</script>

<span class="face" style:--s="{size}px" aria-hidden="true">
  {#if library.picture}<img src={library.picture} alt="" draggable="false" />{:else}{[...(library.account ?? '?')][0]!.toUpperCase()}{/if}
</span>

<style>
  .face { display: flex; align-items: center; justify-content: center; width: var(--s); height: var(--s); flex: none; overflow: hidden; border-radius: 50%; background: var(--hero-a); color: var(--ink); font-weight: 700; font-size: calc(var(--s) * 0.42); line-height: 1; }
  img { width: 100%; height: 100%; object-fit: cover; }
</style>
