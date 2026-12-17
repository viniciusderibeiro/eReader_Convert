import { defineStore } from 'pinia'
import { computed, ref, watch } from 'vue'
import { api } from '../lib/api'
import { plain } from '../lib/format'
import type {
  AppInfo,
  ConvertOptions,
  DeviceProfile,
  Format,
  Preset,
  Settings,
  Theme,
} from '../lib/types'
import { toCommandError } from '../lib/types'

export function defaultOptions(): ConvertOptions {
  return {
    target: 'xtch',
    image: {
      orientation: 'portrait',
      cropMargins: false,
      contrast: 0,
      dither: true,
      ditherStrength: 0.8,
      threshold: 128,
    },
    depth: 'gray4',
    text: {
      font: 'serif',
      fontSize: 9,
      marginMm: 3,
      lineHeight: 1.3,
      justify: true,
      hyphenate: true,
    },
    ocr: { enabled: true, languages: 'por+eng' },
    includeChapters: true,
  }
}

export function defaultSettings(): Settings {
  return {
    schemaVersion: 1,
    theme: 'dark',
    outputDir: null,
    conflict: 'rename',
    historyLimit: 200,
    profileId: 'xteink-x4-classic',
    options: defaultOptions(),
    limits: {
      maxFileBytes: 500 * 1024 * 1024,
      maxPages: 5000,
      maxRenderDimension: 8000,
      maxImagePixels: 64_000_000,
      maxSeconds: 3600,
      maxUnpackedBytes: 1024 * 1024 * 1024,
      maxArchiveEntries: 20000,
      maxCompressionRatio: 200,
    },
    locale: 'pt-BR',
  }
}

/** Aplica o tema no elemento raiz; "system" segue a preferência do sistema operacional. */
export function applyTheme(theme: Theme, root: HTMLElement = document.documentElement) {
  const dark =
    theme === 'dark' ||
    (theme === 'system' && window.matchMedia?.('(prefers-color-scheme: dark)').matches)
  root.dataset.theme = dark ? 'dark' : 'light'
}

export const useSettingsStore = defineStore('settings', () => {
  const settings = ref<Settings>(defaultSettings())
  const profiles = ref<DeviceProfile[]>([])
  const presets = ref<Preset[]>([])
  const info = ref<AppInfo | null>(null)
  const loaded = ref(false)
  const loadError = ref<string | null>(null)
  const saving = ref(false)

  const profile = computed<DeviceProfile | null>(
    () =>
      profiles.value.find((p) => p.id === settings.value.profileId) ?? profiles.value[0] ?? null,
  )
  const options = computed(() => settings.value.options)

  /** Formatos que o dispositivo aceita, na ordem do perfil. */
  const allowedFormats = computed<Format[]>(() => profile.value?.formats ?? [])

  async function load() {
    try {
      const [s, p, pr] = await Promise.all([
        api.getSettings(),
        api.listProfiles(),
        api.listPresets(),
      ])
      settings.value = s
      profiles.value = p.profiles
      presets.value = pr
      loadError.value = null
    } catch (e) {
      loadError.value = toCommandError(e).message
    } finally {
      loaded.value = true
      applyTheme(settings.value.theme)
    }
    api
      .appInfo()
      .then((i) => (info.value = i))
      .catch(() => {})
  }

  let timer: ReturnType<typeof setTimeout> | undefined
  /** Grava as preferências com atraso, agrupando mudanças rápidas (sliders). */
  function scheduleSave(delay = 400) {
    clearTimeout(timer)
    timer = setTimeout(save, delay)
  }

  async function save() {
    saving.value = true
    try {
      settings.value = await api.saveSettings(settings.value)
    } catch (e) {
      loadError.value = toCommandError(e).message
    } finally {
      saving.value = false
    }
  }

  function setTheme(theme: Theme) {
    settings.value.theme = theme
    applyTheme(theme)
    scheduleSave(0)
  }

  function setTarget(format: Format) {
    settings.value.options.target = format
  }

  function setProfile(id: string) {
    settings.value.profileId = id
    const p = profiles.value.find((x) => x.id === id)
    if (p && !p.formats.includes(settings.value.options.target)) {
      settings.value.options.target = p.defaultFormat
    }
  }

  async function savePreset(name: string) {
    presets.value = await api.savePreset({
      id: '',
      name,
      profileId: settings.value.profileId,
      options: plain(settings.value.options),
    })
  }

  function applyPreset(preset: Preset) {
    settings.value.options = plain(preset.options)
    setProfile(preset.profileId)
  }

  async function deletePreset(id: string) {
    presets.value = await api.deletePreset(id)
  }

  // Mudanças de opções feitas pela interface são persistidas automaticamente.
  watch(
    () => [settings.value.options, settings.value.profileId, settings.value.outputDir],
    () => loaded.value && scheduleSave(),
    { deep: true },
  )

  if (typeof window !== 'undefined' && window.matchMedia) {
    window
      .matchMedia('(prefers-color-scheme: dark)')
      .addEventListener?.('change', () => applyTheme(settings.value.theme))
  }

  return {
    settings,
    profiles,
    presets,
    info,
    loaded,
    loadError,
    saving,
    profile,
    options,
    allowedFormats,
    load,
    save,
    scheduleSave,
    setTheme,
    setTarget,
    setProfile,
    savePreset,
    applyPreset,
    deletePreset,
  }
})
