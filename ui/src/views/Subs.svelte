<script lang="ts">
  import { onMount } from 'svelte';
  import SubPanel from '../parts/SubPanel.svelte';
  import { SubSession } from '../lib/subs.svelte';
  import { clock } from '../lib/text';

  const subs = new SubSession({ time: () => 0, show: () => {} });
  onMount(() => () => subs.destroy());
  const keyOf = (c: { start: number; text: string }) => c.start + '|' + c.text;
</script>

<div class="page">
  <div class="list scroll">
    {#if !subs.source.length}
      <div class="empty">
        <h1>ژێرنووس بکە بە کوردی</h1>
        <p>فایلێکی SRT، VTT یان ASS بکەرەوە، بیکە بە کوردی، هەڵەکان ڕاست بکەرەوە و وەک SRT پاشەکەوتی بکە.</p>
      </div>
    {:else}
      <h1 dir="auto">{subs.name}</h1>
      <ol>
        {#each subs.source as c, i (i)}
          <li>
            <span class="time" dir="ltr">{clock(c.start + subs.shift)}</span>
            <p class="en" dir="auto">{c.text}</p>
            {#if !subs.isKurdish}
              <textarea rows={Math.max(1, (subs.done.get(keyOf(c)) ?? '').split('\n').length)} dir="auto" lang="ckb" aria-label="کوردی" placeholder="…"
                value={subs.done.get(keyOf(c)) ?? ''} onchange={(e) => subs.edit(c, e.currentTarget.value.trim() || c.text)}></textarea>
            {/if}
          </li>
        {/each}
      </ol>
    {/if}
  </div>
  <div class="side"><SubPanel {subs} video={false} /></div>
</div>

<style>
  .page { height: 100%; display: grid; grid-template-columns: minmax(0, 1fr) 340px; }
  .list { padding: calc(var(--safe-top) + 1.75rem) clamp(1rem, 4vw, 3.25rem) 2rem; min-height: 0; }
  .side { min-height: 0; border-inline-start: 1px solid var(--line); }
  .empty { height: 100%; display: flex; flex-direction: column; justify-content: center; gap: 0.8rem; }
  .empty p { color: var(--muted); max-width: 46ch; }
  h1 { margin-bottom: 0.8rem; }
  ol { list-style: none; padding: 0; }
  li { display: grid; grid-template-columns: 5rem 1fr 1fr; gap: 1rem; align-items: start; padding: 0.55rem 0; border-bottom: 1px solid var(--line); content-visibility: auto; contain-intrinsic-size: auto 52px; }
  .time { color: var(--muted); padding-top: 0.3rem; text-align: right; }
  .en { white-space: pre-line; padding-top: 0.3rem; user-select: text; text-align: left; }
  textarea { width: 100%; resize: none; field-sizing: content; padding: 0.3rem 0.6rem; border: 1px solid transparent; border-radius: 4px; background: var(--raised); user-select: text; }
  textarea:hover { border-color: var(--line); }
  @media (max-width: 760px) {
    .page { grid-template: minmax(0, 1fr) 46% / minmax(0, 1fr); }
    li { grid-template-columns: 1fr; gap: 0.2rem; }
    .side { border: 0; }
    .empty h1 { font-size: 1.45rem; }
  }
</style>
