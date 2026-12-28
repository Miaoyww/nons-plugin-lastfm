# Last.fm for NonsPlayer

NonsPlayer 功能插件：通过 Last.fm 的桌面应用授权流程登录，上报当前正在播放的歌曲，并按 Last.fm 的收听规则记录听歌历史。

## 功能

- 开始实际播放时调用 `track.updateNowPlaying`。
- 达到 Last.fm 阈值后调用 `track.scrobble`：曲目必须长于 30 秒，并且实际播放满一半或 4 分钟。
- 使用系统浏览器完成 `auth.getToken` / `auth.getSession` 授权，不询问或保存 Last.fm 密码。
- API key、shared secret 和 session key 分开存入系统凭据库，不进入普通配置或日志。
- 网络故障、限流和 Last.fm 临时服务错误会保留最多 50 条待补交记录；下一次听歌记录事件或设置页的“立即重试”会再次提交。
- 设置页可分别关闭“上报正在播放”和“记录听歌历史”。

## 应用凭据

插件不会内置其他播放器的 Last.fm 应用凭据。普通构建需要在设置页填写你在 Last.fm 注册的 API key 与 shared secret。自 2026 年 12 月 1 日起，新申请的 Last.fm API key 要求持有者订阅 Last.fm Pro；使用已注册应用上报听歌的普通用户不需要 Pro。

官方发布构建可以在构建后端时通过环境变量注入自己的应用凭据，避免把凭据提交到源码：

```powershell
$env:NONS_LASTFM_API_KEY = 'your-api-key'
$env:NONS_LASTFM_SHARED_SECRET = 'your-shared-secret'
pnpm build
```

设置页中保存的自定义凭据优先于构建时注入的默认凭据。按照 Last.fm 的签名协议，客户端使用的 shared secret 会随插件分发，不能视为真正的秘密；它只用于标识应用，不会让持有者访问已授权用户的账号。

## 构建与验证

要求 Node.js 22.22.2+ 或 24.15+、pnpm 11、Rust 1.95 和 cargo-component 0.21.1。

```powershell
rustup target add wasm32-unknown-unknown
pnpm install --frozen-lockfile
pnpm format
pnpm test
pnpm build
pnpm format:check
```

`pnpm build` 构建 Rust WASM Component、TypeScript 前端和 Manifest，输出 `dist/` 与 `lastfm-<版本>.zip`。在 Nons 设置 → 插件中安装 ZIP，确认 `ui`、`config`、`player:read`、`secrets` 和 `storage` 权限后，在插件配置页配置凭据并登录。

## 行为与限制

- 运行环境需要包含 plugin API 3.2.0 的全局播放事件；旧宿主不会收到上报事件。
- 播放事件由 Nons 宿主直接投递给 WASM 后端，主窗口隐藏后仍可接收。
- Nons 当前没有向 WASM 插件提供定时器。待补交记录会在下一次听歌记录事件、用户手动重试，或后端再次执行提交流程时刷新，而不是按固定时间自动重试。
- `track.updateNowPlaying` 失败不会排队，因为正在播放状态是瞬时信息；下一次开始播放会重新上报。
- 登录失效或应用凭据改变时会清除旧会话和待补交记录，避免把上一账号的记录提交到新账号。
- 本次实现不读取 Last.fm 音乐库或听歌历史，也不实现 Last.fm 喜欢同步。

## 测试范围

- Rust 单元测试覆盖 Last.fm 签名、Unicode 表单编码、单条／批量 scrobble 参数、30 秒与收听时长门槛、RFC 3339 开始时间、错误分类和队列上限。
- Node.js 测试覆盖 Manifest／配置契约，以及设置页保存凭据和切换同步选项的可观察行为。
- 真实 Last.fm 授权、正在播放展示和听歌历史写入需要使用有效应用凭据在 NonsPlayer 中手动验收；仓库测试不会访问 Last.fm。

## 许可证

GPL-3.0-only，见 `LICENSE`。
