<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { FolderOpen, Trash2, Undo2 } from '@lucide/vue'
import Segmented from '../components/fields/Segmented.vue'
import StateMessage from '../components/StateMessage.vue'
import { useSettingsStore } from '../stores/settings'
import { useUiStore } from '../stores/ui'
import { pickFolder } from '../lib/dialogs'
import type { ConflictPolicy, Theme } from '../lib/types'

const store = useSettingsStore()
const ui = useUiStore()
const { t } = useI18n()
const s = computed(() => store.settings)

const themeModel = computed({ get: () => s.value.theme, set: (v: Theme) => store.setTheme(v) })
const themeOptions = computed(() => (['dark', 'light', 'system'] as Theme[]).map((v) => ({ value: v, label: t(`settings.themes.${v}`) })))
const conflictOptions = computed(() => (['rename', 'overwrite', 'skip'] as ConflictPolicy[]).map((v) => ({ value: v, label: t(`settings.conflicts.${v}`) })))

const MB = 1024 * 1024
const maxFileMb = computed({
  get: () => Math.round(s.value.limits.maxFileBytes / MB),
  set: (v: number) => (s.value.limits.maxFileBytes = Math.max(1, Math.round(v)) * MB),
})

async function chooseOutput() {
  const dir = await pickFolder()
  if (dir) s.value.outputDir = dir
}

async function save() {
  s.value.historyLimit = Math.min(2000, Math.max(50, Math.round(s.value.historyLimit || 200)))
  s.value.limits.maxPages = Math.max(1, Math.round(s.value.limits.maxPages || 5000))
  s.value.limits.maxSeconds = Math.max(0, Math.round(s.value.limits.maxSeconds || 0))
  await store.save()
  ui.notify(t('settings.saved'), 'success')
}
</script>

<template>
  <main class="flex min-w-0 flex-1 flex-col">
    <header class="flex h-10 shrink-0 items-center border-b border-line px-4">
      <h1 class="section-title flex-1">{{ t('settings.title') }}</h1>
      <button type="button" class="btn btn-primary" :disabled="store.saving" @click="save">{{ t('common.save') }}</button>
    </header>
    <StateMessage v-if="!store.loaded" kind="loading" :title="t('common.loading')" />
    <div v-else class="min-h-0 flex-1 overflow-auto">
      <div class="mx-auto flex max-w-2xl flex-col gap-8 px-6 py-6">
        <p v-if="store.loadError" class="rounded-md bg-danger-soft px-3 py-2 text-danger" role="alert">{{ store.loadError }}</p>

        <section class="flex flex-col gap-3">
          <h2 class="section-title">{{ t('settings.appearance') }}</h2>
          <Segmented v-model="themeModel" :options="themeOptions" :label="t('settings.theme')" />
        </section>

        <section class="flex flex-col gap-3">
          <h2 class="section-title">{{ t('settings.files') }}</h2>
          <div class="flex flex-col gap-1">
            <span class="field-label">{{ t('settings.outputDir') }}</span>
            <div class="flex items-center gap-2">
              <span class="input flex items-center truncate">{{ s.outputDir ?? t('options.sameFolder') }}</span>
              <button type="button" class="btn" @click="chooseOutput"><FolderOpen :size="14" /> {{ t('options.chooseFolder') }}</button>
              <button v-if="s.outputDir" type="button" class="icon-btn" :aria-label="t('options.sameFolder')" @click="s.outputDir = null"><Undo2 :size="14" /></button>
            </div>
          </div>
          <Segmented v-model="s.conflict" :options="conflictOptions" :label="t('settings.conflict')" />
        </section>

        <section class="flex flex-col gap-3">
          <h2 class="section-title">{{ t('settings.history') }}</h2>
          <label class="flex flex-col gap-1">
            <span class="field-label">{{ t('settings.historyLimit') }}</span>
            <input v-model.number="s.historyLimit" type="number" min="50" max="2000" step="50" class="input w-40" />
          </label>
        </section>

        <section class="flex flex-col gap-3">
          <h2 class="section-title">{{ t('settings.limits') }}</h2>
          <div class="grid grid-cols-3 gap-3">
            <label class="flex flex-col gap-1"><span class="field-label">{{ t('settings.maxFileMb') }}</span><input v-model.number="maxFileMb" type="number" min="1" class="input" /></label>
            <label class="flex flex-col gap-1"><span class="field-label">{{ t('settings.maxPages') }}</span><input v-model.number="s.limits.maxPages" type="number" min="1" class="input" /></label>
            <label class="flex flex-col gap-1"><span class="field-label">{{ t('settings.maxSeconds') }}</span><input v-model.number="s.limits.maxSeconds" type="number" min="0" class="input" /></label>
          </div>
        </section>

        <section class="flex flex-col gap-2">
          <h2 class="section-title">{{ t('settings.presets') }}</h2>
          <p v-if="!store.presets.length" class="text-muted">{{ t('settings.noPresets') }}</p>
          <ul v-else class="flex flex-col">
            <li v-for="p in store.presets" :key="p.id" class="flex h-9 items-center gap-2 rounded-md px-2 hover:bg-hover">
              <span class="flex-1 truncate">{{ p.name }}</span>
              <span class="text-[12px] text-faint">{{ p.options.target.toUpperCase() }}</span>
              <button type="button" class="btn btn-ghost h-6" @click="store.applyPreset(p)">{{ t('common.apply') }}</button>
              <button type="button" class="icon-btn" :aria-label="`${t('common.delete')} ${p.name}`" @click="store.deletePreset(p.id)"><Trash2 :size="14" /></button>
            </li>
          </ul>
        </section>

        <section class="flex flex-col gap-2">
          <h2 class="section-title">{{ t('settings.about') }}</h2>
          <dl v-if="store.info" class="grid grid-cols-[160px_1fr] gap-y-1.5 text-[13px]">
            <dt class="text-muted">{{ t('settings.version') }}</dt><dd>{{ store.info.version }}</dd>
            <dt class="text-muted">{{ t('settings.pdfium') }}</dt>
            <dd :class="store.info.pdfium ? 'text-success' : 'text-danger'">{{ store.info.pdfium ? t('settings.available') : t('settings.unavailable') }}</dd>
            <dt class="text-muted">{{ t('settings.tesseract') }}</dt>
            <dd :class="store.info.ocr ? 'text-success' : 'text-warning'">{{ store.info.ocr ? t('settings.available') : t('settings.unavailable') }}</dd>
            <dt class="text-muted">{{ t('settings.dataDir') }}</dt><dd class="truncate font-mono text-[12px]" :title="store.info.dataDir">{{ store.info.dataDir }}</dd>
          </dl>
        </section>
      </div>
    </div>
  </main>
</template>
