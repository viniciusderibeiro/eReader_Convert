import { api } from '../lib/api'
import { toCommandError } from '../lib/types'
import { errorMessage } from '../i18n'
import { useUiStore } from '../stores/ui'

/** Entrega o endereço ao navegador, que salva na pasta de downloads ou pergunta onde salvar. */
function save(url: string) {
  const link = document.createElement('a')
  link.href = url
  link.download = ''
  link.click()
}

/** Baixa arquivos convertidos, avisando quando eles já foram apagados do servidor. */
export function useDownload() {
  const ui = useUiStore()

  async function attempt(getUrl: () => string | Promise<string>) {
    try {
      const url = await getUrl()
      await api.checkDownload(url)
      save(url)
    } catch (e) {
      const { code } = toCommandError(e)
      ui.notify(errorMessage(code === 'not_found' ? 'expired' : code), 'error')
    }
  }

  return {
    downloadFile: (jobId: string, name: string) => attempt(() => api.outputUrl(jobId, name)),
    downloadArchive: (jobIds: string[]) => attempt(() => api.createArchive(jobIds)),
  }
}
