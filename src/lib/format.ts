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
  return idx > 0 ? path.slice(0, idx) : path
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

/** Cópia simples (JSON) de um valor possivelmente reativo, para enviar ao backend. */
export function plain<T>(value: T): T {
  return JSON.parse(JSON.stringify(value)) as T
}
