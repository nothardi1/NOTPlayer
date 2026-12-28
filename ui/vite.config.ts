import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import { oldEngines } from './old-engines.mjs';

export default defineConfig({
  plugins: [svelte(), oldEngines()],
  clearScreen: false,
  server: { port: 5173, strictPort: true, host: process.env.TAURI_DEV_HOST || false },
  // Scripts have to run on old phones too; styles get a version of their own for those.
  build: { target: 'chrome70', cssTarget: 'chrome111', assetsInlineLimit: 0 },
});
