<script lang="ts">
  import { app } from '../lib/state.svelte';
  import { num } from '../lib/text';
  import Icon from './Icon.svelte';
  const u = $derived(app.update);
  const percent = $derived(Math.round(u.progress * 100));
</script>

{#if u.release && u.phase !== 'hidden'}
  <aside aria-label="نوێکردنەوە">
    <span class="mark"><Icon name="update" size={24} /></span>
    <div class="text" aria-live="polite">
      <b>وەشانی {num(u.release.version)} ئامادەیە</b>
      {#if u.phase === 'loading'}<p>دادەبەزێت… {num(percent + '%')}</p>
      {:else if u.phase === 'installing'}<p>{app.info.platform === 'android' ? 'لە پەنجەرەکەی ئەندرۆیددا «Update» دابگرە، پاشان ئەپەکە بکەرەوە. ئەگەر داوای مۆڵەت کرا، ڕێگە بە NOTPlayer بدە.' : 'دادەمەزرێت. ئەپەکە دادەخرێت و خۆی دەکرێتەوە.'}</p>
      {:else if u.release.notes}<p class="notes" dir="auto">{u.release.notes}</p>{/if}
    </div>
    {#if u.phase === 'ready'}
      <button class="btn main" onclick={() => app.installUpdate()}>نوێکردنەوە</button>
      <button class="icon-btn" onclick={() => (u.phase = 'hidden')} aria-label="دواتر"><Icon name="close" size={20} /></button>
    {/if}
    {#if u.phase === 'loading'}<i style:width="{percent}%"></i>{/if}
  </aside>
{/if}

<style>
  aside { position: relative; overflow: hidden; display: flex; align-items: center; gap: 1rem; padding: 0.9rem 1.1rem; border-radius: 20px; background: var(--card); }
  .mark { display: grid; place-items: center; width: 46px; height: 46px; border-radius: 14px; flex: none; background: var(--sun); color: var(--on-sun); }
  .text { flex: 1; min-width: 0; }
  p { color: var(--muted); font-size: 0.95rem; }
  .notes { white-space: pre-line; display: -webkit-box; line-clamp: 2; -webkit-line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; }
  i { position: absolute; inset: auto 0 0 auto; height: 4px; background: var(--sun); transition: width 0.2s; }
  @media (max-width: 560px) { aside { flex-wrap: wrap; } .text { flex-basis: 60%; } .btn { flex: 1; } }
</style>
