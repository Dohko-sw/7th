import { fileURLToPath } from 'node:url'
import vue from '@vitejs/plugin-vue'
import { defineConfig } from 'vite'

// Runs in the folder build.py makes: ours in src, Sky Phone's kit in src/ui, src/utils, src/assets.
export default defineConfig({
  base: './',
  plugins: [vue()],
  resolve: { alias: { '@': fileURLToPath(new URL('./src', import.meta.url)) } },
  build: { target: 'es2022', modulePreload: false, assetsInlineLimit: 0 },
})
