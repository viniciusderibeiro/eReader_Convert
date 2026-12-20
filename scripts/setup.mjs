// Gera o setup do sistema atual e o copia para a pasta setup/, na raiz.
// Uso: npm run setup
import { spawnSync } from 'node:child_process'
import { copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync } from 'node:fs'
import path from 'node:path'
import { pathToFileURL } from 'node:url'

const ROOT = path.resolve(import.meta.dirname, '..')
const WINDOWS = process.platform === 'win32'

/** Arquivos de setup da versão pedida; ignora os de builds anteriores, que continuam na pasta do Cargo. */
export function setupFilesOf(files, version) {
  return files.filter((f) => /\.(exe|deb|rpm)$/.test(f) && new RegExp(`[_-]${version.replaceAll('.', '\\.')}[_-]`).test(f))
}

export function duration(ms) {
  const s = Math.round(ms / 1000)
  return s < 60 ? `${s} s` : `${Math.floor(s / 60)} min ${s % 60} s`
}

/** Anuncia a etapa, executa e informa quanto demorou. */
function step(title, action) {
  console.log(`\n▶ ${title}`)
  const start = Date.now()
  action()
  console.log(`✔ Concluído em ${duration(Date.now() - start)}`)
}

function run(command, args) {
  const result = spawnSync(command, args, { cwd: ROOT, stdio: 'inherit' })
  if (result.status !== 0) throw new Error(`Falhou: ${command} ${args.join(' ')}`)
}

function main() {
  if (spawnSync('cargo', ['--version']).status !== 0) {
    throw new Error('Rust não encontrado. Veja os pré-requisitos em docs/desenvolvimento.md.')
  }
  const tauri = path.join(ROOT, 'node_modules/@tauri-apps/cli/tauri.js')
  if (!existsSync(tauri)) throw new Error('Dependências ausentes. Execute "npm ci" antes.')

  // O PDFium vai dentro do setup; os scripts não baixam de novo se ele já existir.
  step('Etapa 1 de 3: baixar o PDFium, se faltar', () => {
    if (WINDOWS) run('powershell', ['-ExecutionPolicy', 'Bypass', '-File', 'scripts/fetch-pdfium.ps1'])
    else run('bash', ['scripts/fetch-pdfium.sh', 'linux-x64'])
  })

  const kinds = WINDOWS ? ['nsis'] : ['deb', 'rpm']
  step('Etapa 2 de 3: compilar e empacotar (a mais longa; "Compiling" indica que está em andamento)', () => {
    run(process.execPath, [tauri, 'build', '--bundles', kinds.join(',')])
  })

  const { version } = JSON.parse(readFileSync(path.join(ROOT, 'package.json'), 'utf8'))
  const target = process.env.CARGO_TARGET_DIR ?? path.join(ROOT, 'backend/target')
  console.log('\n▶ Etapa 3 de 3: copiar para a pasta setup/')
  const output = path.join(ROOT, 'setup')
  mkdirSync(output, { recursive: true })
  for (const kind of kinds) {
    const bundle = path.join(target, 'release/bundle', kind)
    const files = setupFilesOf(readdirSync(bundle), version)
    if (!files.length) throw new Error(`Nenhum setup da versão ${version} em ${bundle}`)
    for (const file of files) {
      copyFileSync(path.join(bundle, file), path.join(output, file))
      console.log(`Pronto: ${path.join('setup', file)}`)
    }
  }
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  try {
    main()
  } catch (e) {
    console.error(e.message)
    process.exit(1)
  }
}
