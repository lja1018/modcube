import react from '@vitejs/plugin-react';
import { defineConfig } from 'vite';

export default defineConfig({
  plugins: [react()],
  // 줍줍(5173)과 같이 띄울 수 있게 다른 포트. Rust 빌드 출력은 감시하지 않는다
  server: { port: 5183, strictPort: true, watch: { ignored: ['**/src-tauri/**'] } },
  clearScreen: false,
});
