<script lang="ts">
  import { hostOf } from '../lib/sites';
  import { app } from '../lib/state.svelte';

  let box: HTMLDialogElement;
  let address = $state('');
  let title = $state('');
  let wrong = $state(false);

  export function open() {
    address = title = '';
    wrong = false;
    box.showModal();
  }
  function add(e: SubmitEvent) {
    e.preventDefault();
    const text = address.trim();
    const url = /^https?:\/\//i.test(text) ? text : 'https://' + text;
    const host = hostOf(url);
    if (!host.includes('.') || /\s/.test(text)) { wrong = true; return; }
    const s = app.settings;
    s.bookmarks = [...s.bookmarks.filter((b) => b.url !== url), { title: title.trim() || host, url }];
    app.save();
    box.close();
  }
</script>

<dialog bind:this={box} aria-labelledby="add-title" onclick={(e) => e.target === box && box.close()}>
  <form onsubmit={add}>
    <h2 id="add-title">زیادکردنی ماڵپەڕ</h2>
    <label><span>ناونیشان</span><input class="field" bind:value={address} oninput={() => (wrong = false)} placeholder="example.com" dir="ltr" autocomplete="off" autocapitalize="none" spellcheck="false" inputmode="url" required aria-invalid={wrong} /></label>
    {#if wrong}<p role="alert">ئەمە ناونیشانی ماڵپەڕ نییە. وەک example.com بینووسە.</p>{/if}
    <label><span>ناو، ئەگەر بتەوێت</span><input class="field" bind:value={title} dir="auto" autocomplete="off" /></label>
    <div><button type="button" class="btn" onclick={() => box.close()}>پاشگەزبوونەوە</button><button class="btn main">زیادکردن</button></div>
  </form>
</dialog>

<style>
  dialog { margin: auto; width: min(440px, calc(100vw - 2rem)); padding: 1.5rem; border: 0; border-radius: 24px; background: var(--card); color: var(--ink); }
  dialog::backdrop { background: rgba(4, 7, 18, 0.66); }
  form { display: grid; gap: 1rem; }
  label { display: grid; gap: 0.3rem; }
  label span { font-weight: 600; }
  p { color: var(--live); margin-top: -0.5rem; }
  div { display: flex; justify-content: flex-end; gap: 0.6rem; margin-top: 0.3rem; }
</style>
