import { svelte } from '@sveltejs/vite-plugin-svelte';
import { defineConfig } from 'vite';

export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  server: {
    port: 5173,
    strictPort: true,
    watch: { ignored: ['**/src-tauri/**'] },
  },
  build: {
    // WebView2 se actualiza con Windows, así que no hacen falta versiones antiguas.
    target: 'chrome130',
    // La CSP de tauri.conf.json no deja cargar una letra incrustada en el CSS.
    assetsInlineLimit: 0,
    reportCompressedSize: false,
  },
});
