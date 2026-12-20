import assert from 'node:assert/strict'
import { it } from 'node:test'
import { duration, setupFilesOf } from './setup.mjs'

it('escolhe só os arquivos de setup da versão atual', () => {
  const files = [
    'eReader Convert_0.2.0_x64-setup.exe',
    'eReader Convert_0.1.0_x64-setup.exe',
    'eReader Convert_10.2.0_x64-setup.exe',
    'eReader Convert-0.2.0-1.x86_64.rpm',
    'eReader Convert_0.2.0_amd64.deb',
    'eReader Convert_0.2.0_amd64',
  ]
  assert.deepEqual(setupFilesOf(files, '0.2.0'), [files[0], files[3], files[4]])
})

it('mostra o tempo em minutos e segundos', () => {
  assert.equal(duration(9_400), '9 s')
  assert.equal(duration(125_000), '2 min 5 s')
})
