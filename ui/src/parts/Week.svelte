<script lang="ts">
  import { onMount } from 'svelte';
  import { period, scale } from '../lib/days';
  import { library } from '../lib/library.svelte';
  import { app } from '../lib/state.svelte';
  import { span } from '../lib/text';
  import Icon from './Icon.svelte';
  onMount(() => { library.loadDays(); });
  const week = $derived(period(library.days, 'week', 0));
  const top = $derived(scale(Math.max(...week.columns.map((c) => c.ms))).top);
</script>

<button class="week" onclick={() => (app.view = 'stats')}>
  <span class="bars" aria-hidden="true">{#each week.columns as c (c.name)}<span><i style:height="{c.ms ? Math.max(12, (c.ms / top) * 100) : 0}%"></i></span>{/each}</span>
  <span class="text"><b>{week.ms ? `ئەم هەفتەیە ${span(week.ms)}` : 'کاتی سەیرکردنت'}</b><small>کۆی گشتی {span(library.milliseconds < 36e6 ? library.milliseconds : Math.floor(library.milliseconds / 36e5) * 36e5)}</small></span>
  <Icon name="left" size={20} />
</button>

<style>
  .week { display: flex; align-items: center; gap: 0.9rem; width: min(640px, 100%); margin-top: 0.8rem; padding: 0.6rem 0.9rem; border-radius: 18px; background: var(--veil); text-align: start; }
  .week:hover { box-shadow: 0 0 0 2px var(--sun); }
  .bars { display: flex; align-items: flex-end; gap: 3px; height: 36px; flex: none; }
  .bars span { position: relative; width: 7px; height: 100%; border-radius: 3px; background: var(--line); overflow: hidden; }
  i { position: absolute; bottom: 0; right: 0; left: 0; border-radius: 3px; background: var(--sun); }
  .text { flex: 1; min-width: 0; }
  b { display: block; line-height: 1.5; }
  small { display: block; color: var(--muted); font-size: 0.88rem; line-height: 1.5; }
  :global(:root[data-theme='light']) i { background: #c47400; }
</style>
