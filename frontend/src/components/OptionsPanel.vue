<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { Save, TriangleAlert } from '@lucide/vue'
import Segmented from './fields/Segmented.vue'
import RangeField from './fields/RangeField.vue'
import ToggleField from './fields/ToggleField.vue'
import { useSettingsStore } from '../stores/settings'
import { useQueueStore } from '../stores/queue'
import { api } from '../lib/api'
import { plain } from '../lib/format'
import { PAGED_FORMATS, type Depth, type DitherAlgorithm, type FontFamily, type Format, type Orientation, type PdfLayout, type Split, type TextAlign, type Warning } from '../lib/types'

const settings = useSettingsStore()
const queue = useQueueStore()
const { t } = useI18n()

const opts = computed(() => settings.settings.options)
const target = computed(() => opts.value.target)
const source = computed<Format | null>(() => queue.selected?.format ?? null)
const targetPaged = computed(() => PAGED_FORMATS.includes(target.value))
const sourceIsText = computed(() => source.value === 'epub' || source.value === 'txt')
const sourcePaged = computed(() => !!source.value && PAGED_FORMATS.includes(source.value))
// PDF com texto refluído vira texto diagramado; sem texto, continua como página (ver D-A15).
const pdfReflow = computed(
  () => source.value === 'pdf' && opts.value.pdfLayout === 'reflow' && queue.selected?.hasText !== false,
)

// Cada grupo de opções só aparece quando se aplica à combinação origem → destino.
const show = computed(() => ({
  pageImage: targetPaged.value && !sourceIsText.value && !pdfReflow.value,
  pdfLayout: targetPaged.value && source.value === 'pdf',
  // XTC e XTCH já têm os tons finais: realçar de novo só degradaria a página.
  enhance: targetPaged.value && source.value !== 'xtc' && source.value !== 'xtch',
  threshold: target.value === 'xtc' || (opts.value.depth === 'mono' && ['pdf', 'bmp'].includes(target.value)),
  depth: target.value === 'pdf' || target.value === 'bmp',
  chapters: ['xtc', 'xtch', 'pdf'].includes(target.value),
  text: targetPaged.value && (sourceIsText.value || pdfReflow.value || !source.value),
  ocr: !targetPaged.value && (sourcePaged.value || !source.value),
}))

const formatOptions = computed(() =>
  settings.allowedFormats.map((f) => ({ value: f, label: t(`formats.${f}`), title: t(`formatsHint.${f}`) })),
)
const orientationOptions = computed(() =>
  (['portrait', 'landscape', 'auto'] as Orientation[]).map((v) => ({ value: v, label: t(`options.orientations.${v}`) })),
)
const splitOptions = computed(() =>
  (['none', 'two', 'three'] as Split[]).map((v) => ({ value: v, label: t(`options.splits.${v}`) })),
)
const ditherOptions = computed(() =>
  (['atkinson', 'floydSteinberg'] as DitherAlgorithm[]).map((v) => ({ value: v, label: t(`options.ditherAlgorithms.${v}`) })),
)
const depthOptions = computed(() =>
  (['mono', 'gray4', 'gray8'] as Depth[]).map((v) => ({ value: v, label: t(`options.depths.${v}`) })),
)
const fontOptions = computed(() =>
  (['serif', 'sansSerif', 'monospace'] as FontFamily[]).map((v) => ({ value: v, label: t(`options.fonts.${v}`) })),
)
const alignOptions = computed(() =>
  (['original', 'justify', 'left'] as TextAlign[]).map((v) => ({ value: v, label: t(`options.aligns.${v}`) })),
)
const pdfLayoutOptions = computed(() =>
  (['reflow', 'page'] as PdfLayout[]).map((v) => ({ value: v, label: t(`options.pdfLayouts.${v}`) })),
)

const targetModel = computed({
  get: () => opts.value.target,
  set: (v: Format) => settings.setTarget(v),
})
const profileModel = computed({
  get: () => settings.settings.profileId,
  set: (v: string) => settings.setProfile(v),
})

// Avisos antes de converter (OCR, perdas de cor e de layout).
const warnings = ref<Warning[]>([])
watch(
  () => [source.value, queue.selected?.hasText, opts.value],
  async () => {
    if (!source.value) {
      warnings.value = []
      return
    }
    try {
      warnings.value = await api.planWarnings(source.value, queue.selected?.hasText ?? null, plain(opts.value))
    } catch {
      warnings.value = []
    }
  },
  { deep: true, immediate: true },
)

const presetName = ref('')
const presetId = ref('')
async function savePreset() {
  const name = presetName.value.trim()
  if (!name) return
  await settings.savePreset(name)
  presetName.value = ''
}
function applyPreset() {
  const p = settings.presets.find((x) => x.id === presetId.value)
  if (p) settings.applyPreset(p)
}
</script>

<template>
  <aside class="flex w-[300px] shrink-0 flex-col border-l border-line bg-surface" :aria-label="t('options.title')">
    <header class="flex h-10 shrink-0 items-center px-4">
      <h2 class="section-title">{{ t('options.title') }}</h2>
    </header>
    <div class="flex min-h-0 flex-1 flex-col gap-5 overflow-y-auto px-4 pb-4">
      <p v-if="!settings.profile" class="text-muted">{{ t('common.loading') }}</p>
      <template v-else>
        <!-- Dispositivo e formato -->
        <div class="flex flex-col gap-3">
          <div class="flex flex-col gap-1">
            <label for="opt-profile" class="field-label">{{ t('options.profile') }}</label>
            <select id="opt-profile" v-model="profileModel" class="input">
              <option v-for="p in settings.profiles" :key="p.id" :value="p.id">{{ p.name }} ({{ p.width }}×{{ p.height }})</option>
            </select>
            <p v-if="!settings.profile.confirmed" class="text-[12px] text-warning">{{ t('options.unconfirmed') }}</p>
          </div>
          <Segmented v-model="targetModel" :options="formatOptions" :label="t('options.target')" :columns="3" />
          <p class="-mt-1.5 text-[12px] text-faint">{{ t(`formatsHint.${targetModel}`) }}</p>
          <div v-if="settings.presets.length" class="flex flex-col gap-1">
            <label for="opt-preset" class="field-label">{{ t('options.preset') }}</label>
            <div class="flex gap-1.5">
              <select id="opt-preset" v-model="presetId" class="input">
                <option value="">{{ t('options.presetNone') }}</option>
                <option v-for="p in settings.presets" :key="p.id" :value="p.id">{{ p.name }}</option>
              </select>
              <button type="button" class="btn" :disabled="!presetId" @click="applyPreset">{{ t('common.apply') }}</button>
            </div>
          </div>
        </div>

        <!-- Página -->
        <div v-if="targetPaged" class="flex flex-col gap-3">
          <h3 class="section-title">{{ t('options.page') }}</h3>
          <template v-if="show.pdfLayout">
            <Segmented v-model="opts.pdfLayout" :options="pdfLayoutOptions" :label="t('options.pdfLayout')" />
            <p class="-mt-1.5 text-[12px] text-faint">{{ t(`options.pdfLayoutHints.${opts.pdfLayout}`) }}</p>
          </template>
          <template v-if="show.pageImage">
            <ToggleField v-if="show.enhance" v-model="opts.image.cropMargins" :label="t('options.cropMargins')" />
            <Segmented v-model="opts.image.split" :options="splitOptions" :label="t('options.split')" />
            <p v-if="opts.image.split !== 'none'" class="-mt-1.5 text-[12px] text-faint">{{ t('options.splitHint') }}</p>
            <Segmented v-else v-model="opts.image.orientation" :options="orientationOptions" :label="t('options.orientation')" />
          </template>
          <template v-if="show.enhance">
            <ToggleField v-model="opts.image.enhance" :label="t('options.enhance')" />
            <p v-if="opts.image.enhance" class="-mt-1.5 text-[12px] text-faint">{{ t('options.enhanceHint') }}</p>
            <RangeField v-model="opts.image.sharpen" :label="t('options.sharpen')" :min="0" :max="1" :step="0.05" :digits="2" />
          </template>
          <RangeField v-model="opts.image.contrast" :label="t('options.contrast')" :min="-100" :max="100" :step="5" />
          <Segmented v-if="show.depth" v-model="opts.depth" :options="depthOptions" :label="t('options.depth')" />
          <ToggleField v-model="opts.image.dither" :label="t('options.dither')" />
          <template v-if="opts.image.dither">
            <Segmented v-model="opts.image.ditherAlgorithm" :options="ditherOptions" :label="t('options.ditherAlgorithm')" />
            <p class="-mt-1.5 text-[12px] text-faint">{{ t(`options.ditherHints.${opts.image.ditherAlgorithm}`) }}</p>
          </template>
          <RangeField
            v-if="opts.image.dither"
            v-model="opts.image.ditherStrength"
            :label="t('options.ditherStrength')"
            :min="0" :max="1" :step="0.05" :digits="2"
          />
          <RangeField
            v-if="show.threshold && !opts.image.dither"
            v-model="opts.image.threshold"
            :label="t('options.threshold')"
            :min="32" :max="224" :step="4"
          />
          <ToggleField v-if="show.chapters" v-model="opts.includeChapters" :label="t('options.chapters')" />
        </div>

        <!-- Texto -->
        <div v-if="show.text" class="flex flex-col gap-3">
          <h3 class="section-title">{{ t('options.text') }}</h3>
          <Segmented v-model="opts.text.font" :options="fontOptions" :label="t('options.font')" />
          <RangeField v-model="opts.text.fontSize" :label="t('options.fontSize')" :min="6" :max="20" :step="0.5" :digits="1" />
          <RangeField v-model="opts.text.marginMm" :label="t('options.margins')" :min="0" :max="15" :step="0.5" :digits="1" />
          <RangeField v-model="opts.text.lineHeight" :label="t('options.lineHeight')" :min="1" :max="2" :step="0.05" :digits="2" />
          <Segmented v-model="opts.text.align" :options="alignOptions" :label="t('options.align')" />
          <p class="-mt-1.5 text-[12px] text-faint">{{ t('options.alignHint') }}</p>
          <ToggleField v-model="opts.text.hyphenate" :label="t('options.hyphenate')" />
        </div>

        <!-- OCR -->
        <div v-if="show.ocr" class="flex flex-col gap-2">
          <ToggleField v-model="opts.ocr.enabled" :label="t('options.ocr')" />
          <p v-if="settings.info && !settings.info.ocr" class="text-[12px] text-warning">{{ t('options.ocrUnavailable') }}</p>
        </div>

        <!-- Avisos -->
        <div v-if="warnings.length" class="flex flex-col gap-1.5 rounded-md bg-warning-soft px-3 py-2" role="note">
          <span class="flex items-center gap-1.5 text-[12px] font-medium text-warning"><TriangleAlert :size="13" /> {{ t('options.warnings') }}</span>
          <ul class="flex flex-col gap-1">
            <li v-for="w in warnings" :key="w.code" class="text-[12px] text-fg">{{ w.message }}</li>
          </ul>
        </div>

        <!-- Salvar preset -->
        <form class="flex gap-1.5" @submit.prevent="savePreset">
          <input v-model="presetName" class="input" :placeholder="t('options.presetName')" :aria-label="t('options.presetName')" maxlength="80" />
          <button type="submit" class="icon-btn shrink-0" :disabled="!presetName.trim()" :aria-label="t('options.savePreset')" :title="t('options.savePreset')"><Save :size="15" /></button>
        </form>
      </template>
    </div>
  </aside>
</template>
