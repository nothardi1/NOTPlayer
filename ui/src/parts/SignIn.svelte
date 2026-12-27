<script lang="ts">
  import { asFailure } from '../lib/api';
  import { library } from '../lib/library.svelte';
  import { errorText } from '../lib/text';

  let box: HTMLDialogElement;
  let name = $state('');
  let password = $state('');
  let error = $state('');
  let busy = $state(false);

  export function open() {
    name = password = error = '';
    box.showModal();
  }
  async function go(e: SubmitEvent) {
    e.preventDefault();
    busy = true;
    error = '';
    try { await library.signIn(name, password); box.close(); }
    catch (f) { error = errorText(asFailure(f).code); }
    password = '';
    busy = false;
  }
</script>

<dialog bind:this={box} aria-labelledby="in-title" onclick={(e) => e.target === box && box.close()}>
  <form onsubmit={go}>
    <h2 id="in-title">چوونە ژوورەوە</h2>
    <p>ناو و وشەی نهێنی لە بەڕێوەبەری ئەپەکە وەربگرە. لیستەکەت لەسەر سێرڤەری ئەپەکە هەڵدەگیرێت و لە هەموو ئامێرەکانت دەبێت.</p>
    <label><span>ناو</span><input class="field" bind:value={name} oninput={() => (error = '')} dir="auto" autocomplete="username" autocapitalize="none" spellcheck="false" required maxlength="32" /></label>
    <label><span>وشەی نهێنی</span><input class="field" type="password" bind:value={password} oninput={() => (error = '')} dir="ltr" autocomplete="current-password" required /></label>
    {#if error}<p class="bad" role="alert">{error}</p>{/if}
    <div><button type="button" class="btn" onclick={() => box.close()}>پاشگەزبوونەوە</button><button class="btn main" disabled={busy}>{busy ? 'چاوەڕێ بکە…' : 'چوونە ژوورەوە'}</button></div>
  </form>
</dialog>

<style>
  dialog { margin: auto; width: min(440px, calc(100vw - 2rem)); padding: 1.5rem; border: 0; border-radius: 24px; background: var(--card); color: var(--ink); }
  dialog::backdrop { background: rgba(4, 7, 18, 0.66); }
  form { display: grid; gap: 1rem; }
  label { display: grid; gap: 0.3rem; }
  label span { font-weight: 600; }
  p { color: var(--muted); font-size: 0.95rem; }
  .bad { color: var(--live); }
  div { display: flex; justify-content: flex-end; gap: 0.6rem; margin-top: 0.3rem; }
</style>
