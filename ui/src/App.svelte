<script lang="ts">
  import Icon, { type IconName } from './parts/Icon.svelte';
  import Face from './parts/Face.svelte';
  import { library } from './lib/library.svelte';
  import { app, type View } from './lib/state.svelte';
  import Browser from './views/Browser.svelte';
  import Home from './views/Home.svelte';
  import MyList from './views/MyList.svelte';
  import Player from './views/Player.svelte';
  import Search from './views/Search.svelte';
  import Settings from './views/Settings.svelte';
  import Stats from './views/Stats.svelte';
  import Subs from './views/Subs.svelte';

  app.start().catch((e) => app.fail(e));

  const places: { id: View; label: string; icon: IconName }[] = [
    { id: 'home', label: 'سەرەکی', icon: 'home' },
    { id: 'list', label: 'لیستەکەم', icon: 'list' },
    { id: 'player', label: 'لێدەر', icon: 'player' },
    { id: 'subs', label: 'ژێرنووس', icon: 'subs' },
    { id: 'settings', label: 'ڕێکخستن', icon: 'settings' },
  ];
  $effect(() => {
    if (app.ready) document.documentElement.dataset.theme = app.settings.theme;
  });
</script>

{#if app.ready}
  <div class={['shell', { wide: app.view === 'browser' }]}>
    {#if app.view !== 'browser'}
      <nav aria-label="بەشەکان">
        {#each places as p (p.id)}
          <button aria-current={app.view === p.id || (p.id === 'home' && (app.view === 'search' || app.view === 'stats')) ? 'page' : undefined} onclick={() => (app.view = p.id)}>{#if p.id === 'list' && library.picture}<Face size={26} />{:else}<Icon name={p.icon} size={24} />{/if}<span>{p.label}</span></button>
        {/each}
      </nav>
    {/if}
    <main>
      {#if app.view === 'home'}<Home />
      {:else if app.view === 'browser'}<Browser />
      {:else if app.view === 'list'}<MyList />
      {:else if app.view === 'search'}<Search />
      {:else if app.view === 'stats'}<Stats />
      {:else if app.view === 'player'}<Player />
      {:else if app.view === 'subs'}<Subs />
      {:else}<Settings />{/if}
    </main>
  </div>
{/if}
{#if app.toast}<div class={['toast', { bad: app.toast.bad }]} role={app.toast.bad ? 'alert' : 'status'}>{app.toast.text}</div>{/if}

<style>
  .shell { height: 100%; display: grid; grid-template-columns: 104px minmax(0, 1fr); padding-inline: var(--safe-right) var(--safe-left); }
  .shell.wide { grid-template-columns: minmax(0, 1fr); }
  main { min-width: 0; min-height: 0; height: 100%; }
  nav { display: flex; flex-direction: column; justify-content: center; gap: 0.4rem; margin-block: 1.25rem; margin-inline-start: 1.25rem; padding: 0.6rem; border-radius: 28px; background: var(--card); }
  nav button { display: grid; justify-items: center; gap: 0.15rem; padding: 0.7rem 0.2rem 0.55rem; border-radius: 20px; color: var(--muted); font-size: 0.82rem; font-weight: 600; transition: background 0.15s, color 0.15s; }
  nav button:hover { color: var(--ink); background: var(--card-2); }
  nav button[aria-current] { background: var(--sun); color: var(--on-sun); }
  .toast { position: fixed; z-index: 10; bottom: calc(var(--safe-bottom) + 1.5rem); inset-inline: 1rem; margin-inline: auto; width: fit-content; max-width: 560px; padding: 0.7rem 1.2rem; border-radius: 14px; background: var(--ink); color: var(--night); user-select: text; }
  .toast.bad { background: var(--live); color: #1f0308; }
  :global(:root[data-theme='light']) .toast.bad { color: #fff; }
  @media (max-width: 760px) {
    .shell { grid-template: minmax(0, 1fr) auto / minmax(0, 1fr); }
    .shell.wide { grid-template: minmax(0, 1fr) / minmax(0, 1fr); }
    main { grid-row: 1; }
    nav { grid-row: 2; flex-direction: row; gap: 0.3rem; margin: 0 0.8rem calc(var(--safe-bottom) + 0.6rem); padding: 0.4rem; border-radius: 22px; }
    nav button { flex: 1; padding: 0.45rem 0.2rem 0.3rem; border-radius: 16px; font-size: 0.74rem; }
    nav button span { white-space: nowrap; }
    .toast { bottom: calc(var(--safe-bottom) + 5rem); }
  }
</style>
