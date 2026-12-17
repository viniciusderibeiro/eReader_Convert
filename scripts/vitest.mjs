// Lançador do Vitest. No Windows, se a pasta atual tiver a letra da unidade em minúscula
// ("c:\dev"), o Vitest 5 carrega dois exemplares do próprio módulo e todos os testes falham com
// "Cannot read properties of undefined (reading 'config')". Aqui a pasta é normalizada para
// "C:\dev" antes de iniciar o Vitest em um processo filho.
import { spawnSync } from 'node:child_process'
import { createRequire } from 'node:module'

const require = createRequire(import.meta.url)
let cwd = process.cwd()
if (process.platform === 'win32' && /^[a-z]:/.test(cwd)) cwd = cwd.charAt(0).toUpperCase() + cwd.slice(1)

const pkg = require.resolve('vitest/package.json', { paths: [cwd] })
const cli = pkg.replace(/package.json$/, 'vitest.mjs')
const result = spawnSync(process.execPath, [cli, ...process.argv.slice(2)], { cwd, stdio: 'inherit' })
process.exit(result.status ?? 1)
