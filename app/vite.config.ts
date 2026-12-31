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
  // WebView2 se actualiza con Windows, así que no hacen falta versiones antiguas.
  build: { target: 'chrome130', reportCompressedSize: false },
});
