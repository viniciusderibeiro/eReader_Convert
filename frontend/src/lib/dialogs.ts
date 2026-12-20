import { open, save } from '@tauri-apps/plugin-dialog'
import { ALL_FORMATS, type Format } from './types'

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

/** Abre o seletor de pasta nativo, a partir de `defaultPath`, se informado. */
export async function pickFolder(defaultPath?: string, title?: string): Promise<string | null> {
  const res = await open({ directory: true, multiple: false, defaultPath, title })
  return typeof res === 'string' ? res : null
}

/** Abre a janela nativa "Salvar como"; devolve o caminho escolhido ou `null` se cancelada. */
export async function pickSaveFile(defaultPath: string, format: Format, title?: string): Promise<string | null> {
  return save({ defaultPath, title, filters: [{ name: format.toUpperCase(), extensions: [format] }] })
}
