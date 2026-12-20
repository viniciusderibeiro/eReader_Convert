// Pergunta ao usuário onde salvar as conversões e traduz a resposta para o backend.
import { pickFolder, pickSaveFile } from './dialogs'
import { basename, dirname, joinPath, stem } from './format'
import type { ConflictPolicy, Format } from './types'

export interface Destination {
  outputDir: string
  /** Nome-base escolhido; `null` usa o nome de cada origem. */
  outputStem: string | null
  conflict: ConflictPolicy
}

export interface DestinationRequest {
  /** Arquivos de origem de cada documento que será convertido. */
  documents: string[][]
  target: Format
  /** Pasta sugerida; `null` sugere a pasta do original. */
  suggestedDir: string | null
  /** Regra de conflito das configurações. */
  conflict: ConflictPolicy
  titles: { file: string; folder: string }
}

/** Nome sugerido: o do arquivo ou, para vários BMPs combinados, o da pasta deles. */
function suggestedStem(inputs: string[]): string {
  const first = inputs[0] ?? ''
  if (inputs.length > 1) return basename(dirname(first)) || stem(first)
  return stem(first)
}

/** Interpreta o caminho devolvido pela janela "Salvar como". */
export function parseSavePath(path: string, target: Format, conflict: ConflictPolicy): Destination {
  const name = basename(path)
  const hasExtension = name.toLowerCase().endsWith(`.${target}`)
  return {
    outputDir: dirname(path),
    outputStem: hasExtension ? name.slice(0, -(target.length + 1)) : name,
    // O sistema já confirmou a substituição deste arquivo exato. Isso não vale quando o nome final
    // será outro: extensão não digitada, ou BMP com várias páginas (nome_001.bmp…).
    conflict: hasExtension && target !== 'bmp' ? 'overwrite' : conflict,
  }
}

/**
 * Um documento: janela "Salvar como" (pasta e nome). Vários: uma única pasta para todos.
 * Devolve `null` se o usuário cancelar.
 */
export async function askDestination(req: DestinationRequest): Promise<Destination | null> {
  const first = req.documents[0]
  if (!first?.[0]) return null
  const dir = req.suggestedDir ?? dirname(first[0])
  if (req.documents.length === 1) {
    const path = await pickSaveFile(joinPath(dir, `${suggestedStem(first)}.${req.target}`), req.target, req.titles.file)
    return path ? parseSavePath(path, req.target, req.conflict) : null
  }
  const folder = await pickFolder(dir, req.titles.folder)
  return folder ? { outputDir: folder, outputStem: null, conflict: req.conflict } : null
}
