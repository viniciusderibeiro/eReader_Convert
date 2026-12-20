// Chamadas ao backend. A interface só envia caminhos e opções; nunca o conteúdo dos arquivos.
import { Channel, invoke } from '@tauri-apps/api/core'
import type {
  AppInfo,
  ConvertOptions,
  ConvertReport,
  DeviceProfile,
  FileInfo,
  Format,
  HistoryEntry,
  JobEvent,
  Preset,
  PreviewResult,
  ProfileFile,
  Settings,
  Warning,
  ConflictPolicy,
} from './types'

export interface ConvertRequest {
  inputs: string[]
  outputDir: string | null
  outputStem: string | null
  profile: DeviceProfile
  options: ConvertOptions
  conflict: ConflictPolicy
  password: string | null
}

export const api = {
  appInfo: () => invoke<AppInfo>('app_info'),
  getSettings: () => invoke<Settings>('get_settings'),
  saveSettings: (settings: Settings) => invoke<Settings>('save_settings', { settings }),
  listProfiles: () => invoke<ProfileFile>('list_profiles'),
  listPresets: () => invoke<Preset[]>('list_presets'),
  savePreset: (preset: Preset) => invoke<Preset[]>('save_preset', { preset }),
  deletePreset: (id: string) => invoke<Preset[]>('delete_preset', { id }),
  listHistory: () => invoke<HistoryEntry[]>('list_history'),
  clearHistory: () => invoke<void>('clear_history'),
  inspectFile: (path: string, password?: string | null) =>
    invoke<FileInfo>('inspect_file', { path, password: password ?? null }),
  planWarnings: (source: Format, hasText: boolean | null, options: ConvertOptions) =>
    invoke<Warning[]>('plan_warnings', { source, hasText, options }),
  naturalSort: (paths: string[]) => invoke<string[]>('natural_sort', { paths }),
  previewPage: (request: {
    inputs: string[]
    page: number
    profile: DeviceProfile
    options: ConvertOptions
    password: string | null
  }) => invoke<PreviewResult>('preview_page', { request }),
  convert: (
    jobId: string,
    request: ConvertRequest,
    preset: string | null,
    onEvent: (e: JobEvent) => void,
  ) => {
    const channel = new Channel<JobEvent>()
    channel.onmessage = onEvent
    return invoke<ConvertReport>('convert', { args: { jobId, request, preset }, onEvent: channel })
  },
  cancelJob: (jobId: string) => invoke<boolean>('cancel_job', { jobId }),
  /** Abre no programa padrão; `false` se não houver um (o arquivo é mostrado na pasta). */
  openOutput: (path: string) => invoke<boolean>('open_output', { path }),
  revealOutput: (path: string) => invoke<void>('reveal_output', { path }),
}

export type Api = typeof api
