// Testes ponta a ponta com tauri-driver (WebDriver). Executar após:
//   npm run tauri build -- --debug --no-bundle
// e com o tauri-driver instalado (cargo install tauri-driver --version 2.1.0 --locked).
// No Windows é preciso o msedgedriver da mesma versão do WebView2 (no PATH ou em
// TAURI_NATIVE_DRIVER); no Linux, o WebKitWebDriver (pacote webkit2gtk-driver).
import { after, before, describe, it } from 'node:test'
import assert from 'node:assert/strict'
import { spawn } from 'node:child_process'
import os from 'node:os'
import path from 'node:path'
import { Builder, By, until } from 'selenium-webdriver'

const exe = path.resolve(
  import.meta.dirname,
  '../../backend/target',
  'debug',
  process.platform === 'win32' ? 'ereader-convert.exe' : 'ereader-convert',
)
let driverProcess
let driver

/** Espera o tauri-driver aceitar conexões na porta 4444. */
async function waitForDriver(timeoutMs = 20000) {
  const start = Date.now()
  while (Date.now() - start < timeoutMs) {
    try {
      const res = await fetch('http://127.0.0.1:4444/status')
      if (res.ok) return
    } catch {
      // ainda iniciando
    }
    await new Promise((r) => setTimeout(r, 250))
  }
  throw new Error('tauri-driver não respondeu na porta 4444')
}

before(async () => {
  const driverExe = path.join(
    os.homedir(),
    '.cargo',
    'bin',
    process.platform === 'win32' ? 'tauri-driver.exe' : 'tauri-driver',
  )
  // TAURI_NATIVE_DRIVER: caminho do msedgedriver/WebKitWebDriver quando não estiver no PATH.
  const args = process.env.TAURI_NATIVE_DRIVER ? ['--native-driver', process.env.TAURI_NATIVE_DRIVER] : []
  driverProcess = spawn(driverExe, args, { stdio: [null, process.stdout, process.stderr] })
  await waitForDriver()
  const capabilities = { browserName: 'wry', 'tauri:options': { application: exe } }
  driver = await new Builder()
    .withCapabilities(capabilities)
    .usingServer('http://127.0.0.1:4444/')
    .build()
})

after(async () => {
  await driver?.quit()
  driverProcess?.kill()
})

describe('eReader Convert', () => {
  it('abre na tela de conversão com a área de importação', async () => {
    const title = await driver.wait(until.elementLocated(By.xpath("//*[contains(., 'Solte arquivos aqui')]")), 20000)
    assert.ok(await title.isDisplayed())
  })

  it('mostra as opções do dispositivo Xteink', async () => {
    const select = await driver.findElement(By.id('opt-profile'))
    assert.match(await select.getText(), /Xteink X4/)
  })

  it('navega para Configurações e Histórico pela barra lateral', async () => {
    await driver.findElement(By.css('nav button[aria-label="Configurações"]')).click()
    await driver.wait(until.elementLocated(By.xpath("//h1[contains(., 'Configurações')]")), 5000)
    await driver.findElement(By.css('nav button[aria-label="Histórico"]')).click()
    await driver.wait(until.elementLocated(By.xpath("//h1[contains(., 'Histórico')]")), 5000)
  })

  it('abre a paleta de comandos e filtra', async () => {
    await driver.findElement(By.css('nav button[aria-label="Paleta de comandos"]')).click()
    const input = await driver.wait(until.elementLocated(By.css('[role=dialog] input')), 5000)
    await input.sendKeys('tema claro')
    const options = await driver.findElements(By.css('[role=dialog] [role=option]'))
    assert.equal(options.length, 1)
  })

  it('não abre arquivos que não sejam documentos suportados', async () => {
    const code = await driver.executeAsyncScript((path, done) => {
      window.__TAURI_INTERNALS__.invoke('open_output', { path }).then(() => done('aberto'), (e) => done(e.code))
    }, exe)
    // No Linux o executável não tem extensão; nos dois casos o formato é recusado.
    assert.equal(code, 'unsupported_format')
  })
})
