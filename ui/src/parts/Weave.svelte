<script lang="ts">
  import { kilim } from '../lib/kilim';
  let { name, width = 48, height = 20 }: { name: string; width?: number; height?: number } = $props();
  const k = $derived(kilim(name, width, height));
</script>

<svg viewBox="0 0 {k.width} {k.height}" preserveAspectRatio="xMidYMid slice" shape-rendering="crispEdges" aria-hidden="true">
  <rect width={k.width} height={k.height} fill={k.ground} />
  {#each k.paths as p (p.fill)}<path d={p.d} fill={p.fill} />{/each}
</svg>

<style>
  svg { display: block; width: 100%; height: 100%; }
</style>
