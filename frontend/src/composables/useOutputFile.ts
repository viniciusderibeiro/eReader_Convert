import { useI18n } from 'vue-i18n'
import { api } from '../lib/api'
import { toCommandError } from '../lib/types'
import { errorMessage } from '../i18n'
import { useUiStore } from '../stores/ui'

/** Abre arquivos convertidos no computador do usuário, avisando quando não for possível. */
export function useOutputFile() {
  const ui = useUiStore()
  const { t } = useI18n()

  /** Abre no programa padrão; sem programa associado, o backend mostra o arquivo na pasta. */
  async function openFile(path: string) {
    try {
      if (!(await api.openOutput(path))) ui.notify(t('outputs.noApp'))
    } catch (e) {
      ui.notify(errorMessage(toCommandError(e).code), 'error')
    }
  }

  async function showInFolder(path: string) {
    try {
      await api.revealOutput(path)
    } catch (e) {
      ui.notify(errorMessage(toCommandError(e).code), 'error')
    }
  }

  return { openFile, showInFolder }
}
