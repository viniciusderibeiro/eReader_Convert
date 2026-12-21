// Utilidades compartilhadas pelos testes da interface.
import type { Component } from 'vue'
import { mount } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { i18n } from '../i18n'
import type { ConvertReport, DeviceProfile, FileInfo, HistoryEntry } from '../lib/types'
import type { InputFile, QueueItem } from '../stores/queue'

/** Monta um componente com Pinia nova e os textos em português. */
export function mountApp(component: Component, props: Record<string, unknown> = {}) {
  return mount(component, { props, global: { plugins: [i18n] }, attachTo: document.body })
}

export function freshPinia() {
  setActivePinia(createPinia())
}

/** O jsdom não calcula layout; sem uma altura, as listas virtualizadas não desenham linhas. */
export function fakeLayout() {
  for (const prop of ['clientHeight', 'clientWidth'] as const) {
    Object.defineProperty(HTMLElement.prototype, prop, { configurable: true, get: () => 600 })
  }
}

export const profile: DeviceProfile = {
  id: 'xteink-x4-classic',
  name: 'Xteink X4',
  width: 480,
  height: 800,
  ppi: 217,
  formats: ['xtc', 'xtch', 'pdf', 'epub', 'txt', 'bmp'],
  defaultFormat: 'xtch',
  confirmed: true,
}

/** Arquivo já enviado ao servidor. */
export function inputFile(name: string, id: string | null = `id-${name}`): InputFile {
  return { key: name, name, size: 1024, file: new File(['x'], name), id }
}

export function report(...names: string[]): ConvertReport {
  return {
    sourceFormat: 'pdf',
    target: 'xtch',
    sources: [],
    outputs: names.map((name) => ({ name, sha256: 'abc123', bytes: 2048 })),
    pages: 3,
    warnings: [],
    elapsedMs: 1500,
  }
}

export function queueItem(extra: Partial<QueueItem> = {}): QueueItem {
  return {
    id: 'item-1',
    inputs: [inputFile('livro.pdf')],
    name: 'livro.pdf',
    size: 1024,
    format: 'pdf',
    pages: 3,
    hasText: true,
    status: 'ready',
    progress: null,
    error: null,
    report: null,
    job: null,
    jobId: null,
    password: null,
    ...extra,
  }
}

export function fileInfo(extra: Partial<FileInfo> = {}): FileInfo {
  return { format: 'pdf', size: 1000, pages: 3, title: null, needsPassword: false, hasText: true, ...extra }
}

export function historyEntry(extra: Partial<HistoryEntry> = {}): HistoryEntry {
  return {
    id: 'h1',
    date: 0,
    sources: [{ name: 'livro.pdf', sha256: 's', bytes: 1 }],
    outputs: [{ name: 'livro.xtch', sha256: 'abc123', bytes: 2048 }],
    target: 'xtch',
    profileId: 'xteink-x4-classic',
    status: 'success',
    error: null,
    available: true,
    pages: 3,
    warnings: [],
    elapsedMs: 1500,
    ...extra,
  }
}
