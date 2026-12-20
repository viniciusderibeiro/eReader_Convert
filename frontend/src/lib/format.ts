import type { Format } from './types'
import { ALL_FORMATS } from './types'

/** Formata bytes em B, KB, MB ou GB (base 1024), com vírgula decimal. */
export function formatBytes(bytes: number, locale = 'pt-BR'): string {
  if (!Number.isFinite(bytes) || bytes < 0) return '—'
  const units = ['B', 'KB', 'MB', 'GB']
  let v = bytes
  let i = 0
  while (v >= 1024 && i < units.length - 1) {
    v /= 1024
    i++
  }
  const digits = i === 0 || v >= 100 ? 0 : 1
  return `${v.toLocaleString(locale, { maximumFractionDigits: digits, minimumFractionDigits: digits })} ${units[i]}`
}

/** Nome do arquivo a partir de um caminho Windows ou Linux. */
export function basename(path: string): string {
  const parts = path.split(/[\\/]/)
  return parts[parts.length - 1] ?? path
}

/** Pasta de um caminho Windows ou Linux. */
export function dirname(path: string): string {
  const idx = Math.max(path.lastIndexOf('/'), path.lastIndexOf('\\'))
  if (idx < 0) return path
  const dir = path.slice(0, idx)
  // Na raiz ("/a.pdf", "E:\\a.pdf") a barra faz parte da pasta: "E:" sozinho seria outra pasta.
  return dir === '' || /^[A-Za-z]:$/.test(dir) ? path.slice(0, idx + 1) : dir
}

/** Nome do arquivo sem a extensão. */
export function stem(path: string): string {
  const name = basename(path)
  const dot = name.lastIndexOf('.')
  return dot > 0 ? name.slice(0, dot) : name
}

/** Junta pasta e nome com o separador usado pela própria pasta. */
export function joinPath(dir: string, name: string): string {
  if (/[\\/]$/.test(dir)) return dir + name
  return `${dir}${dir.includes('\\') ? '\\' : '/'}${name}`
}

/** Formato pela extensão (apenas para filtrar na interface; o backend valida o conteúdo). */
export function formatFromPath(path: string): Format | null {
  const ext = basename(path).split('.').pop()?.toLowerCase() ?? ''
  return (ALL_FORMATS as string[]).includes(ext) ? (ext as Format) : null
}

/** Comparação natural ("2" antes de "10"), sem diferenciar maiúsculas. */
export function naturalCompare(a: string, b: string): number {
  return a.localeCompare(b, undefined, { numeric: true, sensitivity: 'base' })
}

let counter = 0
export function uid(prefix = 'job'): string {
  counter += 1
  return `${prefix}-${Date.now().toString(36)}-${counter}`
}

/** Compara dois valores serializáveis, sem considerar a ordem das chaves. */
export function sameJson(a: unknown, b: unknown): boolean {
  const sorted = (_: string, v: unknown) =>
    v && typeof v === 'object' && !Array.isArray(v)
      ? Object.fromEntries(Object.entries(v).sort(([x], [y]) => (x < y ? -1 : 1)))
      : v
  return JSON.stringify(a, sorted) === JSON.stringify(b, sorted)
}

/** Cópia simples (JSON) de um valor possivelmente reativo, para enviar ao backend. */
export function plain<T>(value: T): T {
  return JSON.parse(JSON.stringify(value)) as T
}
