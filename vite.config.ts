import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';

export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  server: {
    host: '127.0.0.1',
    port: 1420,
    strictPort: true,
    watch: { ignored: ['**/src-tauri/**', '**/.tools/**'] },
  },
  // 앱의 img-src에 data:를 허용하지 않으므로 아이콘도 로컬 파일로 묶는다.
  build: { target: 'es2022', assetsInlineLimit: 0 },
});
