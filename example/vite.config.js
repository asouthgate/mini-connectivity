import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';

const wasmThreadHeaders = {
  'Cross-Origin-Opener-Policy': 'same-origin',
  'Cross-Origin-Embedder-Policy': 'require-corp',
};

export default defineConfig({
  plugins: [react()],
  appType: 'spa',
  server: {
    port: 8080,
    strictPort: false,
    headers: wasmThreadHeaders,
    fs: {
      allow: ['.', '../lib']
    }
  },
  preview: { headers: wasmThreadHeaders },
  build: {
    target: 'esnext',
  },
});
