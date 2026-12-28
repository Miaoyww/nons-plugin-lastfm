import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { runInNewContext } from 'node:vm'
import { test } from 'node:test'
import * as React from 'react'
import * as jsx from 'react/jsx-runtime'
import { JSDOM } from 'jsdom'
import ts from 'typescript'

function load(path, modules) {
  const exports = {}
  runInNewContext(
    ts.transpileModule(readFileSync(new URL(path, import.meta.url), 'utf8'), {
      compilerOptions: { module: ts.ModuleKind.CommonJS, jsx: ts.JsxEmit.ReactJSX }
    }).outputText,
    {
      exports,
      window: globalThis.window,
      document: globalThis.document,
      require: (name) => {
        assert.ok(name in modules, name)
        return modules[name]
      }
    }
  )
  return exports
}

const Button = ({ variant: _variant, size: _size, ...props }) =>
  React.createElement('button', props)

async function renderTest(fn) {
  const dom = new JSDOM('<div id="root"></div>')
  globalThis.window = dom.window
  globalThis.document = dom.window.document
  globalThis.IS_REACT_ACT_ENVIRONMENT = true
  const { createRoot } = await import('react-dom/client')
  const root = createRoot(document.getElementById('root'))
  try {
    await fn(root, dom)
  } finally {
    await React.act(() => root.unmount())
    dom.window.close()
    delete globalThis.window
    delete globalThis.document
    delete globalThis.IS_REACT_ACT_ENVIRONMENT
  }
}

test('settings save credentials through the backend and update live sync switches', async () => {
  await renderTest(async (root) => {
    const backendCalls = []
    let status = {
      connected: false,
      username: null,
      credentials: 'none',
      pendingScrobbles: 0,
      message: null
    }
    let snapshot = {
      values: { nowPlaying: true, scrobble: true },
      revision: 1,
      diagnostics: {},
      pendingReload: false
    }
    let subscriber
    const backend = {
      call: async (method, args) => {
        backendCalls.push([method, args])
        if (method === 'auth.status') return status
        if (method === 'credentials.save') {
          status = { ...status, credentials: 'custom' }
          return status
        }
        if (method === 'ui.toast' || method === 'ui.open-url') return null
        if (method === 'ui.dialog') return true
        throw new Error(`unexpected backend call: ${method}`)
      }
    }
    const config = {
      subscribe: async (callback) => {
        subscriber = callback
        return () => {
          subscriber = undefined
        }
      },
      getSnapshot: async () => snapshot,
      update: async (patch, revision) => {
        assert.equal(revision, snapshot.revision)
        snapshot = {
          ...snapshot,
          values: { ...snapshot.values, ...patch },
          revision: revision + 1
        }
        subscriber?.(snapshot)
        return snapshot
      }
    }
    const { SettingsPage } = load('../frontend/index.tsx', {
      react: React,
      'react/jsx-runtime': jsx,
      '@nonsplayer/plugin-sdk': {
        Button,
        reportCaughtError: () => {},
        usePluginBackend: () => backend,
        usePluginConfig: () => config
      }
    })
    await React.act(async () => {
      root.render(React.createElement(SettingsPage))
      await new Promise((resolve) => setTimeout(resolve, 0))
    })
    assert.match(document.body.textContent, /尚未配置应用凭据/)
    const connectButton = [...document.querySelectorAll('button')].find(
      (button) => button.textContent === '连接 Last.fm'
    )
    assert.equal(connectButton.disabled, true)

    const setInput = async (label, value) => {
      const input = document.querySelector(`input[aria-label="${label}"]`)
      const setter = Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, 'value').set
      await React.act(async () => {
        const previous = input.value
        setter.call(input, value)
        input._valueTracker?.setValue(previous)
        input.dispatchEvent(new window.Event('input', { bubbles: true }))
      })
    }
    await setInput('Last.fm API key', 'api-key')
    await setInput('Last.fm shared secret', 'shared-secret')
    const saveButton = [...document.querySelectorAll('button')].find(
      (button) => button.textContent === '保存凭据'
    )
    assert.equal(saveButton.disabled, false)
    await React.act(async () => {
      saveButton.click()
      await new Promise((resolve) => setTimeout(resolve, 0))
    })
    const saveCall = backendCalls.find(([method]) => method === 'credentials.save')
    assert.equal(saveCall?.[0], 'credentials.save')
    assert.equal(saveCall?.[1].apiKey, 'api-key')
    assert.equal(saveCall?.[1].sharedSecret, 'shared-secret')
    assert.match(document.body.textContent, /已保存自定义应用凭据/)
    assert.equal(
      [...document.querySelectorAll('button')].find(
        (button) => button.textContent === '连接 Last.fm'
      ).disabled,
      false
    )

    await React.act(async () => {
      document.querySelector('input[aria-label="记录听歌历史"]').click()
      await new Promise((resolve) => setTimeout(resolve, 0))
    })
    assert.equal(snapshot.values.scrobble, false)
    assert.equal(document.querySelector('input[aria-label="记录听歌历史"]').checked, false)
  })
})

test('connect opens the browser flow, polls authorization and reports the current track', async () => {
  await renderTest(async (root) => {
    const backendCalls = []
    let status = {
      connected: false,
      username: null,
      credentials: 'custom',
      pendingScrobbles: 0,
      message: null
    }
    const backend = {
      call: async (method, args) => {
        backendCalls.push([method, args])
        if (method === 'auth.status') return status
        if (method === 'auth.begin') {
          return { url: 'https://www.last.fm/api/auth/?api_key=key&token=token', token: 'token' }
        }
        if (method === 'auth.poll') {
          status = { ...status, connected: true, username: 'Listener' }
          return { ...status, pending: false }
        }
        if (method === 'auth.disconnect') {
          status = { ...status, connected: false, username: null }
          return status
        }
        if (method === 'now-playing.report-current') return { reported: true }
        if (method === 'ui.open-url' || method === 'ui.toast') return null
        throw new Error(`unexpected backend call: ${method}`)
      }
    }
    const snapshot = {
      values: { nowPlaying: true, scrobble: true },
      revision: 1,
      diagnostics: {},
      pendingReload: false
    }
    const config = {
      subscribe: async () => () => {},
      getSnapshot: async () => snapshot,
      update: async () => snapshot
    }
    const { SettingsPage } = load('../frontend/index.tsx', {
      react: React,
      'react/jsx-runtime': jsx,
      '@nonsplayer/plugin-sdk': {
        Button,
        reportCaughtError: () => {},
        usePluginBackend: () => backend,
        usePluginConfig: () => config
      }
    })
    await React.act(async () => {
      root.render(React.createElement(SettingsPage))
      await new Promise((resolve) => setTimeout(resolve, 0))
    })

    const connectButton = [...document.querySelectorAll('button')].find(
      (button) => button.textContent === '连接 Last.fm'
    )
    const originalSetTimeout = window.setTimeout
    window.setTimeout = (callback) => originalSetTimeout(callback, 0)
    try {
      await React.act(async () => {
        connectButton.click()
        await new Promise((resolve) => originalSetTimeout(resolve, 20))
      })
    } finally {
      window.setTimeout = originalSetTimeout
    }

    assert.ok(backendCalls.some(([method]) => method === 'auth.begin'))
    assert.ok(backendCalls.some(([method]) => method === 'auth.poll'))
    assert.ok(
      backendCalls.some(
        ([method, args]) =>
          method === 'ui.open-url' && args.url.startsWith('https://www.last.fm/api/auth/')
      )
    )
    assert.ok(backendCalls.some(([method]) => method === 'now-playing.report-current'))
    assert.match(document.body.textContent, /已登录：Listener/)

    const disconnectButton = [...document.querySelectorAll('button')].find(
      (button) => button.textContent === '退出登录'
    )
    await React.act(async () => {
      disconnectButton.click()
      await new Promise((resolve) => originalSetTimeout(resolve, 0))
    })
    assert.ok(backendCalls.some(([method]) => method === 'auth.disconnect'))
    assert.match(document.body.textContent, /未登录/)
  })
})
