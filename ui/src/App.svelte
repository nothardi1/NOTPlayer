<script lang="ts">
  import Icon, { type IconName } from './parts/Icon.svelte';
  import { app, type View } from './lib/state.svelte';
  import Browser from './views/Browser.svelte';
  import Home from './views/Home.svelte';
  import Player from './views/Player.svelte';
  import Settings from './views/Settings.svelte';
  import Subs from './views/Subs.svelte';

  app.start().catch((e) => app.fail(e));

  const places: { id: View; label: string; icon: IconName }[] = [
    { id: 'home', label: 'سەرەکی', icon: 'home' },
    { id: 'player', label: 'لێدەر', icon: 'play' },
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
          <button aria-current={app.view === p.id ? 'page' : undefined} onclick={() => (app.view = p.id)}><Icon name={p.icon} size={24} /><span>{p.label}</span></button>
        {/each}
      </nav>
    {/if}
    <main>
      {#if app.view === 'home'}<Home />
      {:else if app.view === 'browser'}<Browser />
      {:else if app.view === 'player'}<Player />
      {:else if app.view === 'subs'}<Subs />
      {:else}<Settings />{/if}
    </main>
  </div>
{/if}
{#if app.toast}<div class={['toast', { bad: app.toast.bad }]} role={app.toast.bad ? 'alert' : 'status'}>{app.toast.text}</div>{/if}

<style>
  .shell { height: 100%; display: grid; grid-template-columns: var(--nav) minmax(0, 1fr); padding-inline: var(--safe-right) var(--safe-left); }
  .shell.wide { grid-template-columns: minmax(0, 1fr); }
  main { min-width: 0; min-height: 0; height: 100%; }
  nav { display: flex; flex-direction: column; gap: 0.3rem; padding: calc(var(--safe-top) + 1.5rem) 0 1rem; border-inline-end: 1px solid var(--line); }
  nav button { position: relative; display: grid; justify-items: center; gap: 0.1rem; padding: 0.65rem 0.2rem; color: var(--muted); font-size: 0.88rem; }
  nav button:hover { color: var(--ink); }
  nav button[aria-current] { color: var(--brass); }
  nav button[aria-current]::before { content: ''; position: absolute; inset-block: 0.6rem; inset-inline-start: 0; width: 3px; background: var(--brass); }
  .toast { position: fixed; z-index: 10; bottom: calc(var(--safe-bottom) + 1.5rem); inset-inline: 1rem; margin-inline: auto; width: fit-content; max-width: 560px; padding: 0.7rem 1.2rem; border-radius: 6px; background: var(--ink); color: var(--ground); user-select: text; }
  .toast.bad { background: var(--madder); color: #1c0508; }
  :global(:root[data-theme='light']) .toast.bad { color: #fff; }
  @media (max-width: 760px) {
    .shell { grid-template: minmax(0, 1fr) auto / minmax(0, 1fr); }
    .shell.wide { grid-template: minmax(0, 1fr) / minmax(0, 1fr); }
    main { grid-row: 1; }
    nav { grid-row: 2; flex-direction: row; gap: 0; padding: 0 0 var(--safe-bottom); border: 0; border-top: 1px solid var(--line); background: var(--raised); }
    nav button { flex: 1; padding: 0.45rem 0.2rem 0.35rem; font-size: 0.82rem; }
    nav button[aria-current]::before { inset: 0 25% auto; width: auto; height: 3px; }
    .toast { bottom: calc(var(--safe-bottom) + 5rem); }
  }
</style>
