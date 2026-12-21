import { defineConfig } from 'vite'
import vue from '@vitejs/plugin-vue'
import tailwindcss from '@tailwindcss/vite'

export default defineConfig({
  plugins: [vue(), tailwindcss()],
  clearScreen: false,
  server: {
    port: 5173,
    strictPort: true,
    // O servidor recusa pedidos de outra origem; sem `changeOrigin`, ele recebe o endereço do Vite.
    proxy: { '/api': { target: process.env.ERC_API_URL ?? 'http://127.0.0.1:8000' } },
    // Pastas do Windows montadas no contêiner não avisam mudanças ao Linux.
    watch: { usePolling: process.env.ERC_POLLING === '1', interval: 300 },
  },
})
