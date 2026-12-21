import { defineConfig } from '@playwright/test'

// Execute pelo contêiner `e2e` (ver compose.test.yaml), que já traz os navegadores.
export default defineConfig({
  testDir: 'e2e',
  outputDir: '/tmp/test-results',
  reporter: 'list',
  timeout: 60_000,
  // Os testes compartilham as preferências guardadas no servidor.
  workers: 1,
  use: { baseURL: process.env.BASE_URL ?? 'http://localhost:8480', locale: 'pt-BR' },
  projects: [{ name: 'chromium', use: { browserName: 'chromium' } }, { name: 'firefox', use: { browserName: 'firefox' } }],
})
