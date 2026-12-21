// Chamadas à API HTTP do servidor local. Os arquivos são enviados uma vez e depois referidos pelo id.
import type {
  AppInfo,
  ConvertOptions,
  ConvertReport,
  DeviceProfile,
  FileInfo,
  Format,
  HistoryEntry,
  Preset,
  PreviewResult,
  ProfileFile,
  Progress,
  RemoteFile,
  Settings,
  UploadedFile,
  Warning,
} from './types'
import { isCommandError, type CommandError } from './types'

export interface ConvertRequest {
  inputs: string[]
  profile: DeviceProfile
  options: ConvertOptions
  password: string | null
}

const offline = (): CommandError => ({ code: 'offline', message: '' })

function parseError(status: number, body: string): CommandError {
  try {
    const value: unknown = JSON.parse(body)
    if (isCommandError(value)) return { code: value.code, message: value.message }
  } catch {
    // Resposta que não veio da API (por exemplo, o proxy sem o servidor por trás).
  }
  return status >= 502 && status <= 504 ? offline() : { code: 'internal', message: `HTTP ${status}` }
}

async function send(method: string, path: string, body?: unknown): Promise<Response> {
  let response: Response
  try {
    response = await fetch(`/api${path}`, {
      method,
      headers: body === undefined ? undefined : { 'content-type': 'application/json' },
      body: body === undefined ? undefined : JSON.stringify(body),
    })
  } catch {
    throw offline()
  }
  if (!response.ok) throw parseError(response.status, await response.text())
  return response
}

async function json<T>(method: string, path: string, body?: unknown): Promise<T> {
  return (await (await send(method, path, body)).json()) as T
}

/** Envia um arquivo. Usa XMLHttpRequest porque `fetch` não informa o progresso do envio. */
function uploadFile(file: File, onProgress: (sent: number) => void, signal?: AbortSignal): Promise<UploadedFile> {
  return new Promise((resolve, reject) => {
    const cancelled: CommandError = { code: 'cancelled', message: '' }
    if (signal?.aborted) return reject(cancelled)
    const xhr = new XMLHttpRequest()
    xhr.open('POST', `/api/files?name=${encodeURIComponent(file.name)}`)
    xhr.setRequestHeader('content-type', 'application/octet-stream')
    xhr.upload.onprogress = (e) => onProgress(e.loaded)
    xhr.onload = () => {
      if (xhr.status === 200) resolve(JSON.parse(xhr.responseText) as UploadedFile)
      else reject(parseError(xhr.status, xhr.responseText))
    }
    xhr.onerror = () => reject(offline())
    xhr.onabort = () => reject(cancelled)
    signal?.addEventListener('abort', () => xhr.abort(), { once: true })
    xhr.send(file)
  })
}

type JobEvent =
  | { event: 'progress'; data: Progress }
  | { event: 'done'; data: ConvertReport }
  | { event: 'error'; data: CommandError }

/** Converte e acompanha o progresso, que chega como uma linha JSON por evento. */
async function convert(jobId: string, request: ConvertRequest, onProgress: (p: Progress) => void): Promise<ConvertReport> {
  const response = await send('POST', '/jobs', { jobId, ...request })
  const reader = response.body?.pipeThrough(new TextDecoderStream()).getReader()
  let rest = ''
  for (;;) {
    let chunk: { done: boolean; value?: string } | undefined
    try {
      chunk = await reader?.read()
    } catch {
      throw offline()
    }
    // A conexão terminou sem `done` nem `error`: o servidor parou no meio.
    if (!chunk || chunk.done) throw offline()
    const lines = (rest + (chunk.value ?? '')).split('\n')
    rest = lines.pop() ?? ''
    for (const line of lines) {
      if (!line) continue
      const e = JSON.parse(line) as JobEvent
      if (e.event === 'progress') onProgress(e.data)
      else if (e.event === 'done') return e.data
      else throw e.data
    }
  }
}

export const api = {
  appInfo: () => json<AppInfo>('GET', '/info'),
  getSettings: () => json<Settings>('GET', '/settings'),
  saveSettings: (settings: Settings) => json<Settings>('PUT', '/settings', settings),
  listProfiles: () => json<ProfileFile>('GET', '/profiles'),
  listPresets: () => json<Preset[]>('GET', '/presets'),
  savePreset: (preset: Preset) => json<Preset[]>('POST', '/presets', preset),
  deletePreset: (id: string) => json<Preset[]>('DELETE', `/presets/${encodeURIComponent(id)}`),
  listHistory: () => json<HistoryEntry[]>('GET', '/history'),
  clearHistory: async () => void (await send('DELETE', '/history')),
  uploadFile,
  deleteFile: async (id: string) => void (await send('DELETE', `/files/${id}`)),
  inspectFile: (id: string, password: string | null = null) =>
    json<FileInfo>('POST', `/files/${id}/inspect`, { password }),
  planWarnings: (source: Format, hasText: boolean | null, options: ConvertOptions) =>
    json<Warning[]>('POST', '/warnings', { source, hasText, options }),
  previewPage: (request: ConvertRequest & { page: number }) => json<PreviewResult>('POST', '/preview', request),
  convert,
  /** Uma conversão que já terminou não é erro: não há mais o que cancelar. */
  cancelJob: async (jobId: string) => {
    try {
      await send('DELETE', `/jobs/${jobId}`)
    } catch (e) {
      if (!isCommandError(e) || e.code === 'offline') throw e
    }
  },
  outputUrl: (jobId: string, name: string) => `/api/outputs/${jobId}/${encodeURIComponent(name)}`,
  /** Junta os arquivos de uma ou mais conversões em um ZIP e devolve o endereço dele. */
  createArchive: async (jobIds: string[]) => {
    const { id, name } = await json<RemoteFile>('POST', '/archives', { jobs: jobIds })
    return `/api/archives/${id}/${encodeURIComponent(name)}`
  },
  /** Falha se o endereço não existir mais, em vez de o navegador baixar a mensagem de erro. */
  checkDownload: async (url: string) => {
    let response: Response
    try {
      response = await fetch(url, { method: 'HEAD' })
    } catch {
      throw offline()
    }
    if (!response.ok) throw { code: response.status === 404 ? 'expired' : 'internal', message: '' } satisfies CommandError
  },
}

export type Api = typeof api
