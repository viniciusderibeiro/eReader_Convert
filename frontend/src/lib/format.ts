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

/** Formato pela extensão (apenas para filtrar na interface; o backend valida o conteúdo). */
export function formatFromName(name: string): Format | null {
  const ext = name.includes('.') ? name.split('.').pop()!.toLowerCase() : ''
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

/** UUID v4. `crypto.randomUUID` não existe em páginas http fora de localhost. */
export function uuid(): string {
  const bytes = crypto.getRandomValues(new Uint8Array(16))
  bytes[6] = (bytes[6]! & 0x0f) | 0x40
  bytes[8] = (bytes[8]! & 0x3f) | 0x80
  const hex = Array.from(bytes, (b) => b.toString(16).padStart(2, '0')).join('')
  return hex.replace(/^(.{8})(.{4})(.{4})(.{4})(.{12})$/, '$1-$2-$3-$4-$5')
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
