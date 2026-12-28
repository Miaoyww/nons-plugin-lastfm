#[rustfmt::skip]
#[cfg(not(test))]
mod bindings;
mod protocol;
mod queue;

#[cfg(not(test))]
use bindings::{nons::plugin::host, Guest};
#[cfg(not(test))]
use protocol::{ApiFailure, FailureKind, ListeningPayload, NowPlayingPayload, PublicTrack};
#[cfg(not(test))]
use serde::{Deserialize, Serialize};
#[cfg(not(test))]
use serde_json::{json, Value};
#[cfg(not(test))]
use std::collections::BTreeMap;

#[cfg(not(test))]
const API_URL: &str = "https://ws.audioscrobbler.com/2.0/";
#[cfg(not(test))]
const AUTH_PAGE_URL: &str = "https://www.last.fm/api/auth/";
#[cfg(not(test))]
const HTTP_TIMEOUT_MS: u32 = 8_000;
#[cfg(not(test))]
const AUTH_TIMEOUT_MS: u32 = 12_000;
#[cfg(not(test))]
const STORAGE_PROFILE: &str = "lastfm-profile";
#[cfg(not(test))]
const STORAGE_PENDING: &str = "lastfm-pending-scrobbles";
#[cfg(not(test))]
const STORAGE_SYNC_STATE: &str = "lastfm-sync-state";
#[cfg(not(test))]
const SECRET_API_KEY: &str = "api-key";
#[cfg(not(test))]
const SECRET_SHARED_SECRET: &str = "shared-secret";
#[cfg(not(test))]
const SECRET_SESSION_KEY: &str = "session-key";
#[cfg(not(test))]
const BUILTIN_API_KEY: Option<&str> = option_env!("NONS_LASTFM_API_KEY");
#[cfg(not(test))]
const BUILTIN_SHARED_SECRET: Option<&str> = option_env!("NONS_LASTFM_SHARED_SECRET");

#[cfg(not(test))]
struct Lastfm;

#[cfg(not(test))]
#[derive(Clone)]
struct Credentials {
    api_key: String,
    shared_secret: String,
    source: &'static str,
}

#[cfg(not(test))]
impl Credentials {
    fn fingerprint(&self) -> String {
        protocol::md5_hex(&format!(
            "nons-plugin-lastfm-v1\n{}\n{}",
            self.api_key, self.shared_secret
        ))
    }
}

#[cfg(not(test))]
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Profile {
    username: String,
    fingerprint: String,
}

#[cfg(not(test))]
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ConfigValues {
    #[serde(default = "default_true")]
    now_playing: bool,
    #[serde(default = "default_true")]
    scrobble: bool,
}

#[cfg(not(test))]
fn default_true() -> bool {
    true
}

#[cfg(not(test))]
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Status {
    connected: bool,
    username: Option<String>,
    credentials: &'static str,
    pending_scrobbles: usize,
    message: Option<String>,
}

#[cfg(not(test))]
fn report(operation: &str, message: &str) {
    let _ = host::call(
        "diagnostic.report",
        &json!({
            "operation": operation,
            "message": message.chars().take(1024).collect::<String>(),
        })
        .to_string(),
    );
}

#[cfg(not(test))]
fn parse_json(operation: &str, message: &str, text: &str) -> Result<Value, String> {
    serde_json::from_str(text).map_err(|error| {
        report(operation, &error.to_string());
        message.to_owned()
    })
}

#[cfg(not(test))]
fn host_json(operation: &str, args: Value) -> Result<Value, String> {
    let text = host::call(operation, &args.to_string())?;
    parse_json(operation, "插件宿主返回了无效响应", &text)
}

#[cfg(not(test))]
fn secret_get(key: &str) -> Result<Option<String>, String> {
    match host_json("secrets.get", json!({"key": key}))? {
        Value::String(value) => Ok(Some(value)),
        Value::Null => Ok(None),
        _ => Err("系统凭据返回了无效内容".into()),
    }
}

#[cfg(not(test))]
fn secret_set(key: &str, value: &str) -> Result<(), String> {
    host_json("secrets.set", json!({"key": key, "value": value})).map(|_| ())
}

#[cfg(not(test))]
fn secret_delete(key: &str) -> Result<(), String> {
    host_json("secrets.delete", json!({"key": key})).map(|_| ())
}

#[cfg(not(test))]
fn storage_get(key: &str) -> Result<Value, String> {
    host_json("storage.get", json!({"key": key}))
}

#[cfg(not(test))]
fn storage_set(key: &str, value: Value) -> Result<(), String> {
    host_json("storage.set", json!({"key": key, "value": value})).map(|_| ())
}

#[cfg(not(test))]
fn storage_delete(key: &str) -> Result<(), String> {
    host_json("storage.delete", json!({"key": key})).map(|_| ())
}

#[cfg(not(test))]
fn builtin_credentials() -> Option<Credentials> {
    let api_key = BUILTIN_API_KEY
        .map(str::trim)
        .filter(|value| !value.is_empty())?;
    let shared_secret = BUILTIN_SHARED_SECRET
        .map(str::trim)
        .filter(|value| !value.is_empty())?;
    Some(Credentials {
        api_key: api_key.to_owned(),
        shared_secret: shared_secret.to_owned(),
        source: "builtin",
    })
}

#[cfg(not(test))]
fn load_credentials() -> Result<Option<Credentials>, String> {
    let api_key = secret_get(SECRET_API_KEY)?.map(|value| value.trim().to_owned());
    let shared_secret = secret_get(SECRET_SHARED_SECRET)?.map(|value| value.trim().to_owned());
    match (api_key, shared_secret) {
        (Some(api_key), Some(shared_secret))
            if !api_key.is_empty() && !shared_secret.is_empty() =>
        {
            Ok(Some(Credentials {
                api_key,
                shared_secret,
                source: "custom",
            }))
        }
        (None, None) => Ok(builtin_credentials()),
        _ => {
            report(
                "lastfm.credentials.read",
                "stored API credentials are incomplete; custom credentials ignored",
            );
            Ok(None)
        }
    }
}

#[cfg(not(test))]
fn load_profile() -> Result<Option<Profile>, String> {
    let value = storage_get(STORAGE_PROFILE)?;
    if value.is_null() {
        return Ok(None);
    }
    serde_json::from_value(value)
        .map(Some)
        .map_err(|_| "Last.fm 登录信息损坏".into())
}

#[cfg(not(test))]
fn save_profile(profile: &Profile) -> Result<(), String> {
    storage_set(
        STORAGE_PROFILE,
        serde_json::to_value(profile).map_err(|e| e.to_string())?,
    )
}

#[cfg(not(test))]
fn pending_queue() -> Result<Vec<protocol::ScrobbleEntry>, String> {
    Ok(queue::parse_queue(&storage_get(STORAGE_PENDING)?))
}

#[cfg(not(test))]
fn save_pending(entries: &[protocol::ScrobbleEntry]) -> Result<(), String> {
    if entries.is_empty() {
        storage_delete(STORAGE_PENDING)
    } else {
        storage_set(
            STORAGE_PENDING,
            serde_json::to_value(entries).map_err(|e| e.to_string())?,
        )
    }
}

#[cfg(not(test))]
fn sync_message() -> Result<Option<String>, String> {
    Ok(queue::parse_sync_message(&storage_get(STORAGE_SYNC_STATE)?))
}

#[cfg(not(test))]
fn set_sync_message(message: Option<&str>) -> Result<(), String> {
    match message.map(str::trim).filter(|value| !value.is_empty()) {
        Some(message) => storage_set(
            STORAGE_SYNC_STATE,
            json!({"message": message.chars().take(256).collect::<String>()}),
        ),
        None => storage_delete(STORAGE_SYNC_STATE),
    }
}

#[cfg(not(test))]
fn clear_session(clear_pending: bool) -> Result<(), String> {
    let mut result = Ok(());
    if let Err(error) = secret_delete(SECRET_SESSION_KEY) {
        result = Err(error);
    }
    if let Err(error) = storage_delete(STORAGE_PROFILE) {
        result = Err(error);
    }
    if clear_pending {
        if let Err(error) = storage_delete(STORAGE_PENDING) {
            result = Err(error);
        }
    }
    result
}

#[cfg(not(test))]
fn status() -> Result<Status, String> {
    let credentials = load_credentials()?;
    let credential_source = credentials
        .as_ref()
        .map(|value| value.source)
        .unwrap_or("none");
    let mut connected = false;
    let mut username = None;

    if let Some(credentials) = credentials.as_ref() {
        let fingerprint = credentials.fingerprint();
        match load_profile()? {
            Some(profile) if profile.fingerprint == fingerprint => {
                if secret_get(SECRET_SESSION_KEY)?.is_some() {
                    connected = true;
                    username = Some(profile.username);
                } else {
                    let _ = storage_delete(STORAGE_PROFILE);
                }
            }
            Some(_) => {
                let _ = clear_session(true);
            }
            None => {
                let _ = secret_delete(SECRET_SESSION_KEY);
            }
        }
    } else {
        let _ = secret_delete(SECRET_SESSION_KEY);
        let _ = storage_delete(STORAGE_PROFILE);
    }

    Ok(Status {
        connected,
        username,
        credentials: credential_source,
        pending_scrobbles: pending_queue()?.len(),
        message: sync_message()?,
    })
}

#[cfg(not(test))]
fn active_session(credentials: &Credentials) -> Result<Option<String>, String> {
    let Some(profile) = load_profile()? else {
        let _ = secret_delete(SECRET_SESSION_KEY);
        return Ok(None);
    };
    if profile.fingerprint != credentials.fingerprint() {
        let _ = clear_session(true);
        let _ = set_sync_message(Some("Last.fm 应用凭据已更改，请重新登录"));
        return Ok(None);
    }
    let Some(session_key) = secret_get(SECRET_SESSION_KEY)? else {
        let _ = storage_delete(STORAGE_PROFILE);
        return Ok(None);
    };
    Ok(Some(session_key))
}

#[cfg(not(test))]
fn http_json(method: &str, url: String, body: Option<String>) -> Result<Value, ApiFailure> {
    let mut headers: BTreeMap<&str, &str> = BTreeMap::new();
    headers.insert("Accept".into(), "application/json".into());
    if body.is_some() {
        headers.insert(
            "Content-Type".into(),
            "application/x-www-form-urlencoded; charset=UTF-8".into(),
        );
    }
    let mut request = json!({
        "url": url,
        "method": method,
        "headers": headers,
        "timeoutMs": if method == "GET" { AUTH_TIMEOUT_MS } else { HTTP_TIMEOUT_MS },
        "followRedirects": false,
        "responseType": "text",
    });
    if let Some(body) = body {
        request["body"] = Value::String(body);
    }
    let raw =
        host::call("http.request", &request.to_string()).map_err(|_| ApiFailure::network())?;
    let response = serde_json::from_str::<Value>(&raw).map_err(|_| ApiFailure {
        code: None,
        http_status: 0,
        kind: FailureKind::Permanent,
        message: "宿主返回了无效的 HTTP 响应".into(),
    })?;
    let status = response
        .get("status")
        .and_then(Value::as_u64)
        .and_then(|value| u16::try_from(value).ok())
        .unwrap_or(0);
    let body = response.get("body").and_then(Value::as_str).unwrap_or("");
    protocol::parse_api_response(status, body)
}

#[cfg(not(test))]
fn api_post(
    method: &str,
    credentials: &Credentials,
    params: &BTreeMap<String, String>,
) -> Result<Value, ApiFailure> {
    let body = protocol::signed_form(
        method,
        &credentials.api_key,
        params,
        &credentials.shared_secret,
    );
    http_json("POST", API_URL.to_owned(), Some(body))
}

#[cfg(not(test))]
fn api_get(
    method: &str,
    credentials: &Credentials,
    params: &BTreeMap<String, String>,
) -> Result<Value, ApiFailure> {
    let query = protocol::signed_form(
        method,
        &credentials.api_key,
        params,
        &credentials.shared_secret,
    );
    http_json("GET", format!("{API_URL}?{query}"), None)
}

#[cfg(not(test))]
fn config() -> ConfigValues {
    match host_json("config.get", json!({})) {
        Ok(snapshot) => {
            serde_json::from_value(snapshot.get("values").cloned().unwrap_or(Value::Null))
                .unwrap_or_default()
        }
        Err(error) => {
            report("lastfm.config.read", &error);
            ConfigValues::default()
        }
    }
}

#[cfg(not(test))]
fn failure_reason(failure: &ApiFailure) -> String {
    match failure.code {
        Some(code) => format!("Last.fm 错误 {code}: {}", failure.message),
        None if failure.http_status > 0 => {
            format!("Last.fm HTTP {}: {}", failure.http_status, failure.message)
        }
        None => failure.message.clone(),
    }
}

#[cfg(not(test))]
fn handle_request_failure(
    operation: &str,
    failure: &ApiFailure,
    drop_pending_on_permanent: bool,
) -> Result<(), String> {
    let reason = failure_reason(failure);
    report(operation, &reason);
    match failure.kind {
        FailureKind::Retryable => {
            let _ = set_sync_message(Some("Last.fm 暂时不可用，稍后可重试"));
        }
        FailureKind::SessionInvalid => {
            let _ = clear_session(true);
            let _ = set_sync_message(Some("Last.fm 登录已失效，请重新登录"));
        }
        FailureKind::CredentialsInvalid => {
            let _ = clear_session(true);
            let _ = set_sync_message(Some(
                "Last.fm 应用凭据无效，请检查 API key 和 shared secret",
            ));
        }
        FailureKind::PendingAuthorization | FailureKind::Permanent => {
            if drop_pending_on_permanent {
                let _ = storage_delete(STORAGE_PENDING);
            }
            let _ = set_sync_message(Some(&reason));
        }
    }
    Ok(())
}

#[cfg(not(test))]
fn submit_scrobbles(
    entries: &[protocol::ScrobbleEntry],
    credentials: &Credentials,
    session_key: &str,
) -> Result<Value, ApiFailure> {
    let mut params = protocol::scrobble_params(entries);
    params.insert("sk".into(), session_key.to_owned());
    api_post("track.scrobble", credentials, &params)
}

#[cfg(not(test))]
fn flush_pending(credentials: &Credentials, session_key: &str) -> Result<usize, ApiFailure> {
    let entries = pending_queue().map_err(|_| ApiFailure {
        code: None,
        http_status: 0,
        kind: FailureKind::Permanent,
        message: "无法读取待补交记录".into(),
    })?;
    if entries.is_empty() {
        return Ok(0);
    }
    submit_scrobbles(&entries, credentials, session_key)?;
    let _ = save_pending(&[]);
    let _ = set_sync_message(None);
    Ok(entries.len())
}

#[cfg(not(test))]
fn send_now_playing(
    credentials: &Credentials,
    session_key: &str,
    track: &PublicTrack,
) -> Result<bool, String> {
    if !config().now_playing {
        return Ok(false);
    }
    let Ok(mut params) = protocol::now_playing_params(track) else {
        report(
            "lastfm.now_playing.metadata",
            "track is missing title or artist",
        );
        return Ok(false);
    };
    params.insert("sk".into(), session_key.to_owned());
    match api_post("track.updateNowPlaying", credentials, &params) {
        Ok(_) => {
            if pending_queue()?.is_empty() {
                set_sync_message(None)?;
            }
            Ok(true)
        }
        Err(failure) => {
            handle_request_failure("lastfm.now_playing", &failure, false)?;
            Ok(false)
        }
    }
}

#[cfg(not(test))]
fn on_now_playing(args: &str) -> Result<(), String> {
    let payload: NowPlayingPayload =
        serde_json::from_str(args).map_err(|_| "正在播放事件格式无效".to_string())?;
    let Some(credentials) = load_credentials()? else {
        return Ok(());
    };
    let Some(session_key) = active_session(&credentials)? else {
        return Ok(());
    };
    let _ = send_now_playing(&credentials, &session_key, &payload.track)?;
    Ok(())
}

#[cfg(not(test))]
fn report_current_now_playing(
    credentials: &Credentials,
    session_key: &str,
) -> Result<bool, String> {
    if !config().now_playing {
        return Ok(false);
    }
    let snapshot = host_json("player.read", json!({}))?;
    let playing = snapshot
        .get("status")
        .and_then(Value::as_str)
        .map(|status| status.eq_ignore_ascii_case("playing"))
        .unwrap_or(false);
    if !playing {
        return Ok(false);
    }
    let Some(track) = snapshot.get("track").cloned() else {
        return Ok(false);
    };
    let Ok(track) = serde_json::from_value::<PublicTrack>(track) else {
        report(
            "lastfm.now_playing.current",
            "player track metadata is invalid",
        );
        return Ok(false);
    };
    send_now_playing(credentials, session_key, &track)
}

#[cfg(not(test))]
fn on_scrobble(args: &str) -> Result<(), String> {
    let payload: ListeningPayload =
        serde_json::from_str(args).map_err(|_| "听歌记录事件格式无效".to_string())?;
    if !config().scrobble {
        return Ok(());
    }
    let Some(entry) = protocol::scrobble_from_payload(&payload)? else {
        return Ok(());
    };
    let Some(credentials) = load_credentials()? else {
        return Ok(());
    };
    let Some(session_key) = active_session(&credentials)? else {
        return Ok(());
    };
    let mut entries = pending_queue()?;
    queue::push_pending(&mut entries, entry);
    save_pending(&entries)?;
    match submit_scrobbles(&entries, &credentials, &session_key) {
        Ok(_) => {
            save_pending(&[])?;
            set_sync_message(None)?;
        }
        Err(failure) => handle_request_failure("lastfm.scrobble", &failure, true)?,
    }
    Ok(())
}

#[cfg(not(test))]
fn command(method: &str, args: &str) -> Result<String, String> {
    let args = if args.trim().is_empty() {
        Value::Null
    } else {
        parse_json("lastfm.args", "插件参数无效", args)?
    };
    match method {
        "auth.status" => Ok(serde_json::to_string(&status()?).map_err(|e| e.to_string())?),
        "credentials.save" => {
            let api_key = args
                .get("apiKey")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .ok_or("请填写 Last.fm API key")?;
            let shared_secret = args
                .get("sharedSecret")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .ok_or("请填写 Last.fm shared secret")?;
            if api_key.len() > 512 || shared_secret.len() > 512 {
                return Err("Last.fm 应用凭据过长".into());
            }
            if api_key.contains(['\r', '\n']) || shared_secret.contains(['\r', '\n']) {
                return Err("Last.fm 应用凭据格式无效".into());
            }
            let next = Credentials {
                api_key: api_key.to_owned(),
                shared_secret: shared_secret.to_owned(),
                source: "custom",
            };
            let previous_fingerprint = load_credentials()?.map(|value| value.fingerprint());
            secret_set(SECRET_API_KEY, api_key)?;
            secret_set(SECRET_SHARED_SECRET, shared_secret)?;
            if previous_fingerprint.as_deref() != Some(next.fingerprint().as_str()) {
                clear_session(true)?;
                set_sync_message(None)?;
            }
            Ok(serde_json::to_string(&status()?).map_err(|e| e.to_string())?)
        }
        "credentials.clear" => {
            secret_delete(SECRET_API_KEY)?;
            secret_delete(SECRET_SHARED_SECRET)?;
            clear_session(true)?;
            set_sync_message(None)?;
            Ok(serde_json::to_string(&status()?).map_err(|e| e.to_string())?)
        }
        "auth.begin" => {
            let credentials = load_credentials()?.ok_or("请先配置 Last.fm 应用凭据")?;
            let token = api_get("auth.getToken", &credentials, &BTreeMap::new())
                .map_err(|failure| failure_reason(&failure))?
                .get("token")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .ok_or("Last.fm 没有返回授权令牌")?
                .to_owned();
            let mut query = url::form_urlencoded::Serializer::new(String::new());
            query.append_pair("api_key", &credentials.api_key);
            query.append_pair("token", &token);
            Ok(
                json!({"url": format!("{AUTH_PAGE_URL}?{}", query.finish()), "token": token})
                    .to_string(),
            )
        }
        "auth.poll" => {
            let token = args
                .get("token")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .ok_or("缺少 Last.fm 授权令牌")?;
            let credentials = load_credentials()?.ok_or("请先配置 Last.fm 应用凭据")?;
            let params = BTreeMap::from([("token".to_owned(), token.to_owned())]);
            match api_get("auth.getSession", &credentials, &params) {
                Ok(response) => {
                    let session = response
                        .get("session")
                        .and_then(Value::as_object)
                        .ok_or("Last.fm 没有返回登录会话")?;
                    let username = session
                        .get("name")
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .filter(|value| !value.is_empty())
                        .ok_or("Last.fm 没有返回用户名")?;
                    let session_key = session
                        .get("key")
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .filter(|value| !value.is_empty())
                        .ok_or("Last.fm 没有返回会话密钥")?;
                    secret_set(SECRET_SESSION_KEY, session_key)?;
                    save_profile(&Profile {
                        username: username.to_owned(),
                        fingerprint: credentials.fingerprint(),
                    })?;
                    set_sync_message(None)?;
                    let mut response =
                        serde_json::to_value(status()?).map_err(|error| error.to_string())?;
                    response["pending"] = Value::Bool(false);
                    Ok(response.to_string())
                }
                Err(failure) if failure.kind == FailureKind::PendingAuthorization => {
                    Ok(json!({"connected": false, "pending": true}).to_string())
                }
                Err(failure) => Err(failure_reason(&failure)),
            }
        }
        "auth.disconnect" => {
            clear_session(true)?;
            set_sync_message(None)?;
            Ok(serde_json::to_string(&status()?).map_err(|e| e.to_string())?)
        }
        "now-playing.report-current" => {
            let credentials = load_credentials()?.ok_or("请先配置 Last.fm 应用凭据")?;
            let session_key = active_session(&credentials)?.ok_or("请先登录 Last.fm")?;
            let reported = report_current_now_playing(&credentials, &session_key)?;
            Ok(json!({"reported": reported}).to_string())
        }
        "queue.retry" => {
            let credentials = load_credentials()?.ok_or("请先配置 Last.fm 应用凭据")?;
            let session_key = active_session(&credentials)?.ok_or("请先登录 Last.fm")?;
            let sent = match flush_pending(&credentials, &session_key) {
                Ok(sent) => sent,
                Err(failure) => {
                    handle_request_failure("lastfm.queue.retry", &failure, true)?;
                    0
                }
            };
            let mut response = serde_json::to_value(status()?).map_err(|e| e.to_string())?;
            response["sent"] = json!(sent);
            Ok(response.to_string())
        }
        "ui.open-url" => {
            let url = args
                .get("url")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| value.starts_with("https://") || value.starts_with("http://"))
                .ok_or("只能打开 HTTP 或 HTTPS 链接")?;
            host_json("ui.open-url", json!({"url": url}))?;
            Ok("null".into())
        }
        "ui.toast" => {
            let text = args
                .get("text")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .ok_or("提示文本不能为空")?;
            host_json("ui.toast", json!({"text": text}))?;
            Ok("null".into())
        }
        "ui.dialog" => {
            let title = args
                .get("title")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .ok_or("弹窗标题不能为空")?;
            let message = args.get("message").and_then(Value::as_str);
            let confirm_text = args.get("confirmText").and_then(Value::as_str);
            let cancel_text = args.get("cancelText").and_then(Value::as_str);
            let danger = args.get("danger").and_then(Value::as_bool).unwrap_or(false);
            Ok(host_json(
                "ui.dialog",
                json!({
                    "title": title,
                    "message": message,
                    "confirmText": confirm_text,
                    "cancelText": cancel_text,
                    "danger": danger,
                }),
            )?
            .to_string())
        }
        _ => Err("未知插件方法".into()),
    }
}

#[cfg(not(test))]
impl Guest for Lastfm {
    fn initialize() -> Result<(), String> {
        Ok(())
    }

    fn shutdown() -> Result<(), String> {
        Ok(())
    }

    fn call(method: String, args: String) -> Result<String, String> {
        match method.as_str() {
            "event:config-changed" => Ok("null".into()),
            "event:now-playing" => {
                if let Err(error) = on_now_playing(&args) {
                    report("lastfm.now_playing.event", &error);
                }
                Ok("null".into())
            }
            "event:scrobble" => {
                if let Err(error) = on_scrobble(&args) {
                    report("lastfm.scrobble.event", &error);
                }
                Ok("null".into())
            }
            "event:player-changed" | "event:play-ended" => Ok("null".into()),
            _ => command(&method, &args),
        }
    }
}

#[cfg(not(test))]
bindings::export!(Lastfm with_types_in bindings);
