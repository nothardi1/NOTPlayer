<script lang="ts">
  import { api } from '../lib/api';
  import { library } from '../lib/library.svelte';
  import { isAddress, toUrl } from '../lib/sites';
  import { app } from '../lib/state.svelte';
  import { num, span } from '../lib/text';
  import type { ListName } from '../lib/types';
  import Film from '../parts/Film.svelte';
  import Icon, { type IconName } from '../parts/Icon.svelte';
  import SignIn from '../parts/SignIn.svelte';

  let which = $state<ListName>('later');
  let address = $state('');
  let adding = $state(false);
  let leaving = $state(false);
  let door: ReturnType<typeof SignIn>;

  const tabs = $derived<{ id: ListName; label: string; icon: IconName; films: typeof library.later; empty: string }[]>([
    { id: 'later', label: 'دواتر', icon: 'later', films: library.later, empty: 'ئەو فیلم و زنجیرانەی دەتەوێت دواتر سەیریان بکەیت، لێرە کۆ دەبنەوە. لە پەڕەی فیلمەکەدا «دواتر» دابگرە.' },
    { id: 'watched', label: 'سەیرکراو', icon: 'watched', films: library.watched, empty: 'کە فیلمێک یان زنجیرەیەکت تەواو کرد، لە پەڕەکەیدا «سەیرکراو» دابگرە بۆ ئەوەی لێرە بمێنێت.' },
    { id: 'played', label: 'مێژوو', icon: 'clock', films: library.history, empty: 'هەر فیلم و ئەڵقەیەک کە لە ئەپەکەدا لێی دەدەیت، خۆکار لێرە دەنووسرێت.' },
  ]);
  const tab = $derived(tabs.find((t) => t.id === which)!);

  async function add(e: SubmitEvent) {
    e.preventDefault();
    if (!isAddress(address)) { app.say('ئەمە بەستەر نییە. بەستەری پەڕەی فیلمەکە کۆپی بکە و لێرە دایبنێ.', true); return; }
    adding = true;
    try {
      const film = await api.link(toUrl(address, 'google'));
      if (film) { await library.mark(film, which, true); address = ''; }
      else app.say('لەم بەستەرەدا ناوی فیلمێک نەدۆزرایەوە. بەستەری خودی فیلمەکە دابنێ، نەک پەڕەی سەرەکی.', true);
    } catch (f) { app.fail(f); }
    adding = false;
  }
  async function leave() {
    leaving = true;
    try { await library.signOut(); app.say('لیستەکەت لە هەژمارەکەتدا پارێزراوە.'); } catch (e) { app.fail(e); }
    leaving = false;
  }
</script>

<div class="list scroll">
  <header>
    <div><h1>لیستەکەم</h1><p><Icon name="clock" size={18} /> <bdi dir="rtl">کۆی کاتی سەیرکردن:</bdi> <b>{span(library.milliseconds)}</b></p></div>
    {#if library.account}
      <div class="who"><Icon name="user" /><b dir="auto">{library.account}</b><button class="btn" onclick={leave} disabled={leaving}>چوونە دەرەوە</button></div>
    {:else if app.shared}
      <button class="btn main" onclick={() => door.open()}><Icon name="user" size={20} /> چوونە ژوورەوە</button>
    {/if}
  </header>

  <div class="tabs" role="tablist" aria-label="لیستەکان">
    {#each tabs as t (t.id)}
      <button role="tab" aria-selected={which === t.id} onclick={() => (which = t.id)}><Icon name={t.icon} size={19} /> <bdi dir="rtl">{t.label}</bdi> <span>{num(t.films.length)}</span></button>
    {/each}
  </div>

  {#if which !== 'played'}
    <form onsubmit={add}>
      <Icon name="link" size={20} />
      <input bind:value={address} placeholder="بەستەری فیلمێک لێرە دابنێ" aria-label="بەستەری فیلم یان زنجیرە" dir="auto" autocomplete="off" autocapitalize="none" spellcheck="false" inputmode="url" />
      <button class="btn" disabled={adding || !address.trim()}>{adding ? 'دەیدۆزێتەوە…' : 'زیادکردن'}</button>
    </form>
  {/if}

  {#if tab.films.length}
    <div class="films">
      {#each tab.films as f (f.key)}<Film film={f} onremove={which === 'played' ? () => library.mark(f, 'played', false) : undefined} />{/each}
    </div>
  {:else}
    <p class="empty">{tab.empty}</p>
  {/if}
</div>
<SignIn bind:this={door} />

<style>
  .list { height: 100%; padding: calc(var(--safe-top) + 1.75rem) clamp(1rem, 2.4vw, 2rem) 3rem; display: flex; flex-direction: column; gap: 1.2rem; }
  .list > * { flex: none; }
  header { display: flex; align-items: center; justify-content: space-between; gap: 1rem; flex-wrap: wrap; }
  header p { display: flex; align-items: center; gap: 0.4rem; color: var(--muted); }
  header p b { color: var(--ink); font-weight: 600; }
  .who { display: flex; align-items: center; gap: 0.6rem; }
  .tabs { display: flex; gap: 0.4rem; overflow-x: auto; scrollbar-width: none; }
  .tabs button { display: flex; align-items: center; gap: 0.5rem; min-height: 46px; padding: 0 1.1rem; border-radius: 14px; background: var(--card); color: var(--muted); font-weight: 600; white-space: nowrap; }
  .tabs button:hover { color: var(--ink); }
  .tabs [aria-selected='true'] { background: var(--sun); color: var(--on-sun); }
  .tabs [aria-selected='true']:hover { color: var(--on-sun); }
  .tabs span { font-weight: 700; }
  form { display: flex; align-items: center; gap: 0.7rem; max-width: 620px; padding: 0.35rem; padding-inline-start: 1rem; border-radius: 16px; background: var(--card); color: var(--muted); }
  form:focus-within { box-shadow: 0 0 0 3px var(--sun); }
  form input { flex: 1; min-width: 0; height: 44px; border: 0; outline: 0; background: none; color: var(--ink); text-align: right; user-select: text; }
  form input::placeholder { color: var(--muted); opacity: 1; }
  .films { display: grid; grid-template-columns: repeat(auto-fill, minmax(158px, 1fr)); gap: 1.4rem 1.1rem; }
  .empty { max-width: 46ch; padding: 2.5rem 0; color: var(--muted); font-size: 1.05rem; }
  @media (max-width: 760px) {
    .list { padding-top: calc(var(--safe-top) + 1rem); gap: 1rem; }
    .tabs { margin-inline: -1rem; padding-inline: 1rem; }
    .tabs button { padding: 0 0.85rem; }
    .films { grid-template-columns: repeat(auto-fill, minmax(104px, 1fr)); gap: 1.1rem 0.8rem; }
  }
</style>
