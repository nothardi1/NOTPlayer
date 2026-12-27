<script lang="ts" module>
  const PATHS = {
    home: 'M4 11 12 4l8 7M6 9.5V20h12V9.5',
    play: 'M7 4.5v15l12-7.5z',
    pause: 'M8 5v14M16 5v14',
    subs: 'M3 6h18v12H3zM7 11h4M13 11h4M7 14.5h7M16 14.5h1',
    settings: 'M4 7h9M17 7h3M4 17h3M11 17h9M15 4.5v5M9 14.5v5',
    back: 'm15 5-7 7 7 7',
    forward: 'm9 5 7 7-7 7',
    reload: 'M19 12a7 7 0 1 1-2-4.9M19 4v4h-4',
    close: 'M6 6l12 12M18 6 6 18',
    star: 'm12 4 2.4 5 5.6.8-4 3.9 1 5.5-5-2.7-5 2.7 1-5.5-4-3.9 5.6-.8z',
    shield: 'M12 3.5 5 6v5.5c0 4.3 2.9 7.6 7 9 4.1-1.4 7-4.7 7-9V6z',
    file: 'M6 3.5h8l4 4v13H6zM14 3.5v4h4',
    search: 'M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM16 16l4.5 4.5',
    save: 'M12 4v11M7.5 10.5 12 15l4.5-4.5M5 20h14',
    full: 'M4 9V4h5M15 4h5v5M20 15v5h-5M9 20H4v-5',
    volume: 'M4 9.5v5h3.5L12 18.5v-13L7.5 9.5zM15.5 9a4 4 0 0 1 0 6M18 6.5a7.5 7.5 0 0 1 0 11',
    mute: 'M4 9.5v5h3.5L12 18.5v-13L7.5 9.5zM16 9.5l5 5M21 9.5l-5 5',
    trash: 'M5 7h14M9 7V4.5h6V7M7 7l1 13h8l1-13',
    plus: 'M12 5v14M5 12h14',
  };
  export type IconName = keyof typeof PATHS;
</script>

<script lang="ts">
  let { name, size = 22, fill = false }: { name: IconName; size?: number; fill?: boolean } = $props();
</script>

<svg width={size} height={size} viewBox="0 0 24 24" fill={fill ? 'currentColor' : 'none'} stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
  <path d={PATHS[name]} />
</svg>
