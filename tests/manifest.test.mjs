import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import { test } from 'node:test'

const readJson = (path) => JSON.parse(readFileSync(new URL(path, import.meta.url), 'utf8'))
const manifest = readJson('../manifest.json')
const packageJson = readJson('../package.json')
const configuration = readJson('../configuration.json')
const sdkPackage = createRequire(import.meta.url)('@nonsplayer/plugin-sdk/package.json')
const lock = readFileSync(new URL('../pnpm-lock.yaml', import.meta.url), 'utf8')

test('manifest declares the capabilities used by the Last.fm backend and settings page', () => {
  assert.equal(manifest.id, 'lastfm')
  assert.equal(manifest.version, packageJson.version)
  assert.equal(manifest.backend, 'backend.wasm')
  assert.equal(manifest.frontend, 'ui.mjs')
  assert.equal(manifest.configuration, 'configuration.json')
  assert.deepEqual(manifest.permissions, ['ui', 'config', 'player:read', 'secrets', 'storage'])
  assert.equal(manifest.engines.pluginApi, '^3.2.0')
  assert.equal(manifest.engines.uiApi, '^3.2.0')
  assert.equal(sdkPackage.version, '3.2.0')
  assert.equal(sdkPackage.nons.pluginApi, '3.2.0')
  assert.equal(sdkPackage.nons.uiApi, '3.2.0')
  for (const legacy of ['httpHosts', 'websocketHosts', 'coverHosts']) {
    assert.equal(legacy in manifest, false)
  }
  assert.equal(
    manifest.permissions.some((permission) => permission.startsWith('http:')),
    false
  )
  assert.equal(packageJson.devDependencies['@nonsplayer/plugin-sdk'], '3.2.0')
  assert.ok(lock.includes("'@nonsplayer/plugin-sdk@3.2.0':"))
  assert.equal(lock.includes('@nonsplayer/plugin-sdk@file:'), false)
})

test('configuration exposes the custom Last.fm settings page and two live sync switches', () => {
  assert.deepEqual(configuration.page, { mode: 'custom', pageId: 'settings' })
  const settingsPage = manifest.contributes.pages.find((page) => page.id === 'settings')
  assert.equal(settingsPage?.export, 'SettingsPage')
  assert.deepEqual(
    configuration.fields.map((field) => [field.key, field.default, field.apply]),
    [
      ['nowPlaying', true, 'live'],
      ['scrobble', true, 'live']
    ]
  )
})
