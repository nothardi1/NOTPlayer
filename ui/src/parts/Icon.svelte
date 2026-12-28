<script lang="ts" module>
  import ArrowRight from '@lucide/svelte/icons/arrow-right';
  import ArrowLeft from '@lucide/svelte/icons/arrow-left';
  import Captions from '@lucide/svelte/icons/captions';
  import CirclePlay from '@lucide/svelte/icons/circle-play';
  import Download from '@lucide/svelte/icons/download';
  import ExternalLink from '@lucide/svelte/icons/external-link';
  import FileVideo from '@lucide/svelte/icons/folder-open';
  import House from '@lucide/svelte/icons/house';
  import Maximize from '@lucide/svelte/icons/maximize';
  import Pause from '@lucide/svelte/icons/pause';
  import Play from '@lucide/svelte/icons/play';
  import Plus from '@lucide/svelte/icons/plus';
  import Refresh from '@lucide/svelte/icons/rotate-cw';
  import Search from '@lucide/svelte/icons/search';
  import Settings from '@lucide/svelte/icons/settings';
  import Shield from '@lucide/svelte/icons/shield-check';
  import ShieldOff from '@lucide/svelte/icons/shield-off';
  import Sparkles from '@lucide/svelte/icons/sparkles';
  import Star from '@lucide/svelte/icons/star';
  import Trash from '@lucide/svelte/icons/trash-2';
  import Volume from '@lucide/svelte/icons/volume-2';
  import Mute from '@lucide/svelte/icons/volume-x';
  import X from '@lucide/svelte/icons/x';
  import Bookmark from '@lucide/svelte/icons/bookmark';
  import Check from '@lucide/svelte/icons/circle-check';
  import Clock from '@lucide/svelte/icons/clock';
  import Film from '@lucide/svelte/icons/clapperboard';
  import Library from '@lucide/svelte/icons/library-big';
  import Link from '@lucide/svelte/icons/link';
  import User from '@lucide/svelte/icons/circle-user-round';
  import Camera from '@lucide/svelte/icons/camera';
  import Chart from '@lucide/svelte/icons/chart-column';
  import Up from '@lucide/svelte/icons/trending-up';
  import Down from '@lucide/svelte/icons/trending-down';
  import Back10 from '@lucide/svelte/icons/rotate-ccw';

  const ICONS = {
    home: House, player: CirclePlay, play: Play, pause: Pause, subs: Captions, settings: Settings,
    // Named by where the arrow points on screen.
    right: ArrowRight, left: ArrowLeft, reload: Refresh, close: X, star: Star, shield: Shield, shieldOff: ShieldOff,
    file: FileVideo, search: Search, save: Download, full: Maximize, volume: Volume, mute: Mute, trash: Trash, plus: Plus,
    open: ExternalLink, update: Sparkles, rewind: Back10, skip: Refresh,
    later: Bookmark, watched: Check, clock: Clock, film: Film, list: Library, link: Link, user: User, camera: Camera, chart: Chart, more: Up, less: Down,
  };
  export type IconName = keyof typeof ICONS;
</script>

<script lang="ts">
  let { name, size = 22, fill = false }: { name: IconName; size?: number; fill?: boolean } = $props();
  const Shape = $derived(ICONS[name]);
</script>

<Shape {size} strokeWidth={1.9} fill={fill ? 'currentColor' : 'none'} aria-hidden="true" />
