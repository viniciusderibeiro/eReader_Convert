import { open } from '@tauri-apps/plugin-dialog'
import { ALL_FORMATS } from './types'

/** Abre o seletor de arquivos nativo; devolve os caminhos escolhidos. */
export async function pickFiles(filterName: string): Promise<string[]> {
  const res = await open({
    multiple: true,
    directory: false,
    filters: [{ name: filterName, extensions: [...ALL_FORMATS] }],
  })
  if (!res) return []
  return Array.isArray(res) ? res : [res]
}

/** Abre o seletor de pasta nativo. */
export async function pickFolder(): Promise<string | null> {
  const res = await open({ directory: true, multiple: false })
  return typeof res === 'string' ? res : null
}
