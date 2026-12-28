<script lang="ts">
  import { api, asFailure } from '../lib/api';
  import { squareOf } from '../lib/face';
  import { library } from '../lib/library.svelte';
  import { app } from '../lib/state.svelte';
  import { errorText } from '../lib/text';
  import Face from './Face.svelte';
  import Icon from './Icon.svelte';

  let box: HTMLDialogElement;
  let file: HTMLInputElement;
  let busy = $state(false);
  let problem = $state('');

  export function open() { problem = ''; box.showModal(); }
  function choose() { if (app.info.platform === 'android') fromPhone(); else file.click(); }
  async function fromPhone() {
    busy = true;
    problem = '';
    try { const data = await api.photo(); if (data) await library.setPicture(data); }
    catch (e) { problem = errorText(asFailure(e).code); }
    busy = false;
  }
  async function pick(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const chosen = input.files?.[0];
    if (!chosen) return;
    busy = true;
    problem = '';
    const data = await squareOf(chosen);
    input.value = '';
    if (data) await library.setPicture(data);
    else problem = 'ئەم وێنەیە ناکرێتەوە. وێنەیەکی JPG یان PNG هەڵبژێرە.';
    busy = false;
  }
  async function leave() {
    busy = true;
    try { await library.signOut(); box.close(); app.say('لیستەکەت لە هەژمارەکەتدا پارێزراوە.'); } catch (e) { problem = errorText(asFailure(e).code); }
    busy = false;
  }
</script>

<dialog bind:this={box} aria-labelledby="me" onclick={(e) => e.target === box && box.close()}>
  <div class="all">
    <button class="icon-btn close" onclick={() => box.close()} aria-label="داخستن"><Icon name="close" /></button>
    <button class="picture" onclick={choose} disabled={busy} aria-label="هەڵبژاردنی وێنەی پڕۆفایل"><Face size={132} /><span class="mark"><Icon name="camera" size={20} /></span></button>
    <h2 id="me" dir="auto">{library.account}</h2>
    <input bind:this={file} type="file" accept="image/*" hidden onchange={pick} />
    <div class="line">
      <button class="btn main" onclick={choose} disabled={busy}>{busy ? 'چاوەڕێ بکە…' : library.picture ? 'گۆڕینی وێنە' : 'هەڵبژاردنی وێنە'}</button>
      {#if library.picture}<button class="btn" onclick={() => library.setPicture(null)} disabled={busy}><Icon name="trash" size={18} /> لابردنی وێنە</button>{/if}
    </div>
    {#if problem}<p role="alert">{problem}</p>{/if}
    <button class="btn out" onclick={leave} disabled={busy}>چوونە دەرەوە</button>
  </div>
</dialog>

<style>
  dialog { margin: auto; width: min(400px, calc(100vw - 2rem)); padding: 0; border: 0; border-radius: 28px; background: var(--card); color: var(--ink); }
  dialog::backdrop { background: rgba(4, 7, 18, 0.66); }
  .all { position: relative; display: flex; flex-direction: column; align-items: center; padding: 2rem 1.4rem 1.4rem; }
  .close { position: absolute; top: 0.7rem; inset-inline-end: 0.7rem; }
  .picture { position: relative; border-radius: 50%; }
  .mark { position: absolute; bottom: 0; inset-inline-end: 4px; display: flex; align-items: center; justify-content: center; width: 40px; height: 40px; border-radius: 50%; border: 3px solid var(--card); background: var(--sun); color: var(--on-sun); }
  h2 { margin: 0.9rem 0 1.2rem; font-size: 1.35rem; overflow-wrap: anywhere; text-align: center; }
  .line { display: flex; flex-wrap: wrap; justify-content: center; gap: 0.6rem; }
  p { margin-top: 1rem; color: var(--live); text-align: center; }
  .out { margin-top: 1.4rem; background: none; color: var(--muted); }
</style>
