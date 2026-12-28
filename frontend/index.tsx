import { useEffect, useRef, useState } from 'react'
import {
  Button,
  reportCaughtError,
  usePluginBackend,
  usePluginConfig,
  type ConfigSnapshot
} from '@nonsplayer/plugin-sdk'

const AUTH_POLL_MS = 2500
const AUTH_TIMEOUT_MS = 5 * 60 * 1000

type CredentialSource = 'custom' | 'builtin' | 'none'

interface LastfmStatus {
  connected: boolean
  username?: string | null
  credentials: CredentialSource
  pendingScrobbles: number
  message?: string | null
}

interface AuthPollResult extends LastfmStatus {
  pending?: boolean
}

function errorText(cause: unknown) {
  return cause instanceof Error ? cause.message : String(cause)
}

function wait(milliseconds: number) {
  return new Promise<void>((resolve) => {
    window.setTimeout(resolve, milliseconds)
  })
}

export function SettingsPage() {
  const backend = usePluginBackend()
  const config = usePluginConfig()
  const [snapshot, setSnapshot] = useState<ConfigSnapshot>()
  const [status, setStatus] = useState<LastfmStatus>()
  const [apiKey, setApiKey] = useState('')
  const [sharedSecret, setSharedSecret] = useState('')
  const [authorizationUrl, setAuthorizationUrl] = useState('')
  const [busy, setBusy] = useState('')
  const [connecting, setConnecting] = useState(false)
  const [error, setError] = useState('')
  const mounted = useRef(true)
  const loginRun = useRef(0)

  const ui = {
    openUrl: (url: string) => backend.call('ui.open-url', { url }),
    toast: (text: string) => backend.call('ui.toast', { text }),
    dialog: (options: {
      title: string
      message?: string
      confirmText?: string
      cancelText?: string
      danger?: boolean
    }) => backend.call<boolean>('ui.dialog', options)
  }

  useEffect(() => {
    mounted.current = true
    return () => {
      mounted.current = false
      loginRun.current += 1
    }
  }, [])

  useEffect(() => {
    let disposed = false
    let unsubscribe: (() => void) | undefined
    void (async () => {
      unsubscribe = await config.subscribe((value) => {
        if (!disposed) setSnapshot(value)
      })
      if (disposed) {
        unsubscribe()
        return
      }
      const initial = await config.getSnapshot()
      if (!disposed) setSnapshot(initial)
    })().catch((cause) => {
      reportCaughtError('lastfm.settings.config', cause)
      if (!disposed) setError(errorText(cause))
    })
    return () => {
      disposed = true
      unsubscribe?.()
    }
  }, [config])

  useEffect(() => {
    let disposed = false
    void backend
      .call<LastfmStatus>('auth.status')
      .then((value) => {
        if (!disposed && mounted.current) setStatus(value)
      })
      .catch((cause) => {
        reportCaughtError('lastfm.settings.status', cause)
        if (!disposed && mounted.current) setError(errorText(cause))
      })
    return () => {
      disposed = true
    }
  }, [backend])

  async function refreshStatus() {
    const next = await backend.call<LastfmStatus>('auth.status')
    if (mounted.current) setStatus(next)
    return next
  }

  async function updateSetting(key: 'nowPlaying' | 'scrobble', value: boolean) {
    if (!snapshot) return
    setBusy('settings')
    setError('')
    try {
      const next = await config.update({ [key]: value }, snapshot.revision)
      if (mounted.current) setSnapshot(next)
    } catch (cause) {
      reportCaughtError('lastfm.settings.update', cause)
      if (!mounted.current) return
      setError(errorText(cause))
      try {
        const latest = await config.getSnapshot()
        if (mounted.current) setSnapshot(latest)
      } catch (refreshCause) {
        reportCaughtError('lastfm.settings.refresh', refreshCause)
      }
    } finally {
      if (mounted.current) setBusy('')
    }
  }

  async function saveCredentials() {
    if (!apiKey.trim() || !sharedSecret.trim()) {
      setError('请同时填写 Last.fm API key 和 shared secret。')
      return
    }
    setBusy('credentials')
    setError('')
    try {
      const next = await backend.call<LastfmStatus>('credentials.save', {
        apiKey,
        sharedSecret
      })
      if (!mounted.current) return
      setStatus(next)
      setApiKey('')
      setSharedSecret('')
      await ui.toast('Last.fm 应用凭据已保存')
    } catch (cause) {
      if (!mounted.current) return
      setError(errorText(cause))
      reportCaughtError('lastfm.settings.credentials.save', cause)
    } finally {
      if (mounted.current) setBusy('')
    }
  }

  async function clearCredentials() {
    setBusy('credentials')
    setError('')
    try {
      const confirmed = await ui.dialog({
        title: '移除自定义凭据',
        message: '移除后会退出 Last.fm，并清除尚未补交的听歌记录。',
        confirmText: '移除',
        danger: true
      })
      if (!confirmed) return
      const next = await backend.call<LastfmStatus>('credentials.clear')
      if (!mounted.current) return
      setStatus(next)
      await ui.toast('已移除自定义 Last.fm 应用凭据')
    } catch (cause) {
      if (!mounted.current) return
      setError(errorText(cause))
      reportCaughtError('lastfm.settings.credentials.clear', cause)
    } finally {
      if (mounted.current) setBusy('')
    }
  }

  async function pollAuthorization(token: string, run: number, deadline: number) {
    for (;;) {
      await wait(AUTH_POLL_MS)
      if (!mounted.current || run !== loginRun.current) return
      try {
        const result = await backend.call<AuthPollResult>('auth.poll', { token })
        if (!mounted.current || run !== loginRun.current) return
        if (result.connected) {
          setStatus(result)
          setConnecting(false)
          setAuthorizationUrl('')
          await ui.toast(`已登录 Last.fm：${result.username ?? ''}`)
          void backend
            .call<{ reported: boolean }>('now-playing.report-current')
            .catch((cause) => reportCaughtError('lastfm.settings.auth.current', cause))
          return
        }
      } catch (cause) {
        if (!mounted.current || run !== loginRun.current) return
        setConnecting(false)
        setAuthorizationUrl('')
        setError(errorText(cause))
        reportCaughtError('lastfm.settings.auth.poll', cause)
        return
      }
      if (Date.now() >= deadline) {
        setConnecting(false)
        setAuthorizationUrl('')
        setError('等待 Last.fm 授权超时，请重新开始。')
        return
      }
    }
  }

  async function connect() {
    if (connecting || !status || status.credentials === 'none') return
    const run = ++loginRun.current
    setBusy('auth')
    setError('')
    try {
      const result = await backend.call<{ url: string; token: string }>('auth.begin')
      if (!mounted.current) return
      setAuthorizationUrl(result.url)
      setConnecting(true)
      try {
        await ui.openUrl(result.url)
      } catch (cause) {
        reportCaughtError('lastfm.settings.auth.open', cause)
        if (mounted.current) setError('无法自动打开浏览器，可使用下方按钮重试。')
      }
      void pollAuthorization(result.token, run, Date.now() + AUTH_TIMEOUT_MS)
    } catch (cause) {
      if (!mounted.current) return
      setError(errorText(cause))
      reportCaughtError('lastfm.settings.auth.begin', cause)
    } finally {
      if (mounted.current) setBusy('')
    }
  }

  function cancelConnect() {
    loginRun.current += 1
    setConnecting(false)
    setAuthorizationUrl('')
  }

  async function disconnect() {
    setBusy('auth')
    setError('')
    try {
      const next = await backend.call<LastfmStatus>('auth.disconnect')
      if (!mounted.current) return
      setStatus(next)
      await ui.toast('已退出 Last.fm')
    } catch (cause) {
      if (!mounted.current) return
      setError(errorText(cause))
      reportCaughtError('lastfm.settings.auth.disconnect', cause)
    } finally {
      if (mounted.current) setBusy('')
    }
  }

  async function retryPending() {
    setBusy('retry')
    setError('')
    try {
      const result = await backend.call<LastfmStatus & { sent: number }>('queue.retry')
      if (!mounted.current) return
      setStatus(result)
      await ui.toast(result.sent ? `已补交 ${result.sent} 条听歌记录` : '没有可补交的记录')
    } catch (cause) {
      if (!mounted.current) return
      setError(errorText(cause))
      reportCaughtError('lastfm.settings.queue.retry', cause)
    } finally {
      if (mounted.current) setBusy('')
    }
  }

  const credentialLabel =
    status?.credentials === 'custom'
      ? '已保存自定义应用凭据'
      : status?.credentials === 'builtin'
        ? '使用内置应用凭据'
        : '尚未配置应用凭据'

  return (
    <div className="flex flex-col gap-6">
      <div>
        <h3 className="text-lg font-semibold">Last.fm</h3>
        <p className="mt-1 text-sm leading-6 text-muted-foreground">
          登录后同步当前播放与听歌历史。插件不会询问或保存你的 Last.fm 密码。
        </p>
      </div>

      {error && (
        <p role="alert" className="text-sm leading-6 text-destructive">
          {error}
        </p>
      )}

      <section className="rounded-2xl border border-border bg-muted/20 p-5">
        <div className="flex flex-wrap items-start justify-between gap-4">
          <div>
            <h4 className="font-medium">Last.fm 账号</h4>
            <p className="mt-1 text-sm text-muted-foreground">
              {!status
                ? '正在读取登录状态…'
                : status.connected
                  ? `已登录：${status.username ?? ''}`
                  : '未登录'}
            </p>
            <p className="mt-1 text-xs text-muted-foreground">{credentialLabel}</p>
          </div>
          {status?.connected ? (
            <Button variant="outline" disabled={!!busy} onClick={() => void disconnect()}>
              退出登录
            </Button>
          ) : (
            <Button
              disabled={!!busy || connecting || !status || status.credentials === 'none'}
              onClick={() => void connect()}
            >
              {connecting ? '等待浏览器授权…' : '连接 Last.fm'}
            </Button>
          )}
        </div>
        {connecting && (
          <div className="mt-4 rounded-xl border border-border bg-background/60 p-4">
            <p className="text-sm leading-6">
              请在浏览器中登录你的 Last.fm 账号并授权应用，完成后回到这里等待自动确认。
            </p>
            <p className="mt-2 break-all text-xs text-muted-foreground">{authorizationUrl}</p>
            <div className="mt-3 flex flex-wrap gap-2">
              <Button
                variant="outline"
                size="sm"
                onClick={() => {
                  if (authorizationUrl) void ui.openUrl(authorizationUrl)
                }}
              >
                打开授权页面
              </Button>
              <Button variant="ghost" size="sm" onClick={cancelConnect}>
                停止等待
              </Button>
            </div>
          </div>
        )}
      </section>

      <section className="rounded-2xl border border-border p-5">
        <h4 className="font-medium">Last.fm 应用凭据</h4>
        <p className="mt-1 text-sm leading-6 text-muted-foreground">
          使用你在 Last.fm 注册的应用 API key 与 shared
          secret。两项只存入系统凭据库，不会写入普通配置或日志。
        </p>
        <div className="mt-4 grid gap-3 sm:grid-cols-2">
          <label className="flex flex-col gap-2 text-sm">
            <span>API key</span>
            <input
              aria-label="Last.fm API key"
              className="rounded-lg border border-border bg-background px-3 py-2 font-mono text-sm text-foreground"
              type="password"
              autoComplete="off"
              value={apiKey}
              onChange={(event) => setApiKey(event.target.value)}
              disabled={!!busy}
            />
          </label>
          <label className="flex flex-col gap-2 text-sm">
            <span>Shared secret</span>
            <input
              aria-label="Last.fm shared secret"
              className="rounded-lg border border-border bg-background px-3 py-2 font-mono text-sm text-foreground"
              type="password"
              autoComplete="off"
              value={sharedSecret}
              onChange={(event) => setSharedSecret(event.target.value)}
              disabled={!!busy}
            />
          </label>
        </div>
        <div className="mt-4 flex flex-wrap gap-2">
          <Button
            disabled={!!busy || !apiKey.trim() || !sharedSecret.trim()}
            onClick={() => void saveCredentials()}
          >
            保存凭据
          </Button>
          {status?.credentials === 'custom' && (
            <Button variant="ghost" disabled={!!busy} onClick={() => void clearCredentials()}>
              移除自定义凭据
            </Button>
          )}
        </div>
      </section>

      <section className="rounded-2xl border border-border p-5">
        <h4 className="font-medium">同步内容</h4>
        <div className="mt-4 space-y-4">
          <label className="flex items-start justify-between gap-4">
            <span>
              <span className="block text-sm font-medium">上报正在播放</span>
              <span className="mt-1 block text-xs leading-5 text-muted-foreground">
                开始实际播放时更新 Last.fm 上的当前歌曲。
              </span>
            </span>
            <input
              type="checkbox"
              aria-label="上报正在播放"
              checked={snapshot?.values.nowPlaying !== false}
              disabled={!snapshot || !!busy}
              onChange={(event) => void updateSetting('nowPlaying', event.target.checked)}
            />
          </label>
          <label className="flex items-start justify-between gap-4">
            <span>
              <span className="block text-sm font-medium">记录听歌历史</span>
              <span className="mt-1 block text-xs leading-5 text-muted-foreground">
                仅记录超过 30 秒且实际听完一半或 4 分钟的曲目，暂停和跳转不会计入。
              </span>
            </span>
            <input
              type="checkbox"
              aria-label="记录听歌历史"
              checked={snapshot?.values.scrobble !== false}
              disabled={!snapshot || !!busy}
              onChange={(event) => void updateSetting('scrobble', event.target.checked)}
            />
          </label>
        </div>
      </section>

      <section className="rounded-2xl border border-border p-5">
        <div className="flex flex-wrap items-start justify-between gap-4">
          <div>
            <h4 className="font-medium">待补交记录</h4>
            <p className="mt-1 text-sm text-muted-foreground">
              {status
                ? `当前有 ${status.pendingScrobbles} 条记录等待提交。`
                : '正在读取待补交记录…'}
            </p>
            {status?.message && (
              <p role="status" className="mt-2 text-xs leading-5 text-muted-foreground">
                {status.message}
              </p>
            )}
          </div>
          <Button
            variant="outline"
            disabled={!!busy || !status?.connected || !status.pendingScrobbles}
            onClick={() => void retryPending()}
          >
            立即重试
          </Button>
        </div>
        <p className="mt-4 text-xs leading-5 text-muted-foreground">
          网络故障或 Last.fm 暂时不可用时最多保留 50 条。Nons
          当前没有后台定时器；记录会在下一次听歌记录事件或点击“立即重试”时提交。
        </p>
      </section>
    </div>
  )
}
