<script lang="ts">
  import { pictureOf } from '../lib/pictures.svelte';
  import Icon from './Icon.svelte';
  let { image, page, name, progress = 0 }: { image: string; page: string; name: string; progress?: number } = $props();
  // Asked for only once it is near the screen, because lists can be long.
  let seen = $state(false);
  const watch = (el: HTMLElement) => {
    const o = new IntersectionObserver((e) => { if (e.some((x) => x.isIntersecting)) { seen = true; o.disconnect(); } }, { rootMargin: '300px' });
    o.observe(el);
    return () => o.disconnect();
  };
  const picture = $derived(seen ? pictureOf(image, page) : undefined);
</script>

<span class="poster" {@attach watch} aria-hidden="true">
  {#if picture}
    {#if picture.wide}<img class="back" src={picture.src} alt="" draggable="false" />{/if}
    <img class={{ wide: picture.wide }} src={picture.src} alt="" draggable="false" />
  {:else if picture === null}
    <span class="none"><Icon name="film" size={30} /><b dir="auto">{name}</b></span>
  {/if}
  {#if progress > 0}<i style:width="{Math.min(100, progress * 100)}%"></i>{/if}
</span>

<style>
  .poster { position: relative; display: block; width: 100%; aspect-ratio: 2 / 3; overflow: hidden; border-radius: 16px; background: var(--card-2); }
  img { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; }
  img.wide { object-fit: contain; }
  .back { filter: blur(18px) brightness(0.6); transform: scale(1.25); }
  .none { position: absolute; inset: 0; display: grid; place-content: center; justify-items: center; gap: 0.5rem; padding: 0.8rem; color: var(--muted); text-align: center; }
  .none b { font-size: 0.95rem; line-height: 1.5; display: -webkit-box; -webkit-line-clamp: 3; line-clamp: 3; -webkit-box-orient: vertical; overflow: hidden; overflow-wrap: anywhere; }
  i { position: absolute; bottom: 0; inset-inline-start: 0; height: 5px; background: var(--sun); border-end-end-radius: 3px; border-start-end-radius: 3px; }
</style>
