import { createI18n } from 'vue-i18n'
import ptBR from './pt-BR'

export type MessageSchema = typeof ptBR

export const i18n = createI18n<[MessageSchema], 'pt-BR'>({
  legacy: false,
  locale: 'pt-BR',
  fallbackLocale: 'pt-BR',
  messages: { 'pt-BR': ptBR },
})

/** Mensagem traduzida para um código de erro do backend, com o detalhe técnico como apoio. */
export function errorMessage(code: string): string {
  const key = `errors.${code}`
  const t = i18n.global.t as (k: string) => string
  const msg = t(key)
  return msg === key ? t('errors.internal') : msg
}
