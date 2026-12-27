<script lang="ts">
  import Icon from './Icon.svelte';
  import { api } from '../lib/api';
  import { app } from '../lib/state.svelte';

  let { onready }: { onready: () => void } = $props();
  let key = $state('');

  async function use(e: SubmitEvent) {
    e.preventDefault();
    app.settings.geminiKey = key.trim();
    app.settings.engine = 'gemini';
    await app.save(true);
    onready();
  }
</script>

<form class="setup" onsubmit={use}>
  <b>{app.shared ? 'کلیلی خۆت بەکار بهێنە' : 'بۆ وەرگێڕان کلیلێک پێویستە'}</b>
  <p>گووگڵ کلیلی Gemini بەخۆڕایی دەدات. تەنها یەک جار پێویستە.</p>
  <button type="button" class="btn" onclick={() => api.keyPage().catch((e) => app.fail(e))}><Icon name="open" size={18} /> وەرگرتنی کلیلی خۆڕایی</button>
  <input class="field" type="password" bind:value={key} placeholder="کلیلەکە لێرە دابنێ" aria-label="کلیلی Gemini" dir="auto" autocomplete="off" />
  <button class="btn main" disabled={!key.trim()}>دەستپێکردنی وەرگێڕان</button>
</form>

<style>
  .setup { display: grid; gap: 0.65rem; padding: 1rem; border-radius: 16px; background: var(--night); border: 1px solid var(--sun); }
  p { color: var(--muted); font-size: 0.95rem; }
</style>
