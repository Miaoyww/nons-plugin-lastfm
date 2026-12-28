use md5::{Digest, Md5};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use time::{format_description::well_known::Rfc3339, OffsetDateTime};
use url::form_urlencoded::Serializer;

pub const MIN_SCROBBLE_DURATION_MS: u64 = 30_000;
pub const MAX_SCROBBLE_THRESHOLD_MS: u64 = 240_000;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicTrack {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub artists: Vec<String>,
    #[serde(default)]
    pub album: String,
    #[serde(default)]
    pub duration_ms: u64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NowPlayingPayload {
    pub track: PublicTrack,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListeningPayload {
    pub track: PublicTrack,
    pub started_at: String,
    #[serde(default)]
    pub played_ms: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct ScrobbleEntry {
    pub artist: String,
    pub track: String,
    pub timestamp: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub album: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub album_artist: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration: Option<u64>,
}

impl ScrobbleEntry {
    pub fn is_valid(&self) -> bool {
        !self.artist.trim().is_empty() && !self.track.trim().is_empty() && self.timestamp > 0
    }
}

fn clean(value: &str) -> String {
    value.trim().to_owned()
}

fn artist_name(track: &PublicTrack) -> String {
    let artists = track
        .artists
        .iter()
        .map(|name| clean(name))
        .filter(|name| !name.is_empty())
        .collect::<Vec<_>>();
    if artists.is_empty() {
        clean(&track.artist)
    } else {
        artists.join(", ")
    }
}

fn duration_seconds(milliseconds: u64) -> Option<u64> {
    (milliseconds > 0).then_some(((milliseconds + 500) / 1000).max(1))
}

fn base_track_params(track: &PublicTrack) -> Result<BTreeMap<String, String>, String> {
    let artist = artist_name(track);
    let title = clean(&track.title);
    if artist.is_empty() || title.is_empty() {
        return Err("歌曲缺少 Last.fm 所需的歌手或歌名".into());
    }
    let mut params = BTreeMap::new();
    params.insert("artist".into(), artist);
    params.insert("track".into(), title);
    let album = clean(&track.album);
    if !album.is_empty() {
        params.insert("album".into(), album);
    }
    if let Some(duration) = duration_seconds(track.duration_ms) {
        params.insert("duration".into(), duration.to_string());
    }
    Ok(params)
}

pub fn now_playing_params(track: &PublicTrack) -> Result<BTreeMap<String, String>, String> {
    base_track_params(track)
}

pub fn parse_started_at(value: &str) -> Result<i64, String> {
    let parsed =
        OffsetDateTime::parse(value, &Rfc3339).map_err(|_| "播放开始时间格式无效".to_string())?;
    let timestamp = parsed.unix_timestamp();
    if timestamp <= 0 {
        return Err("播放开始时间无效".into());
    }
    Ok(timestamp)
}

pub fn scrobble_from_payload(payload: &ListeningPayload) -> Result<Option<ScrobbleEntry>, String> {
    let duration_ms = payload.track.duration_ms;
    if duration_ms <= MIN_SCROBBLE_DURATION_MS {
        return Ok(None);
    }
    let threshold_ms = (duration_ms / 2).min(MAX_SCROBBLE_THRESHOLD_MS);
    if payload.played_ms < threshold_ms {
        return Ok(None);
    }
    let mut params = base_track_params(&payload.track)?;
    let artist = params
        .remove("artist")
        .ok_or_else(|| "歌曲缺少 Last.fm 所需的歌手".to_string())?;
    let track = params
        .remove("track")
        .ok_or_else(|| "歌曲缺少 Last.fm 所需的歌名".to_string())?;
    let album = params.remove("album");
    let duration = params
        .remove("duration")
        .and_then(|value| value.parse::<u64>().ok());
    Ok(Some(ScrobbleEntry {
        artist,
        track,
        timestamp: parse_started_at(&payload.started_at)?,
        album,
        album_artist: None,
        duration,
    }))
}

pub fn scrobble_params(entries: &[ScrobbleEntry]) -> BTreeMap<String, String> {
    let mut params = BTreeMap::new();
    let multiple = entries.len() > 1;
    for (index, entry) in entries.iter().enumerate() {
        let key = |field: &str| {
            if multiple {
                format!("{field}[{index}]")
            } else {
                field.to_owned()
            }
        };
        params.insert(key("artist"), entry.artist.clone());
        params.insert(key("track"), entry.track.clone());
        params.insert(key("timestamp"), entry.timestamp.to_string());
        if let Some(album) = entry.album.as_deref().filter(|value| !value.is_empty()) {
            params.insert(key("album"), album.to_owned());
        }
        if let Some(album_artist) = entry
            .album_artist
            .as_deref()
            .filter(|value| !value.is_empty())
        {
            params.insert(key("albumArtist"), album_artist.to_owned());
        }
        if let Some(duration) = entry.duration.filter(|value| *value > 0) {
            params.insert(key("duration"), duration.to_string());
        }
    }
    params
}

pub fn md5_hex(input: &str) -> String {
    let digest = Md5::digest(input.as_bytes());
    let mut output = String::with_capacity(32);
    for byte in digest {
        use std::fmt::Write;
        let _ = write!(output, "{byte:02x}");
    }
    output
}

pub fn api_signature(params: &BTreeMap<String, String>, shared_secret: &str) -> String {
    let mut source = String::new();
    for (key, value) in params {
        if matches!(key.as_str(), "api_sig" | "format" | "callback") {
            continue;
        }
        source.push_str(key);
        source.push_str(value);
    }
    source.push_str(shared_secret);
    md5_hex(&source)
}

pub fn signed_form(
    method: &str,
    api_key: &str,
    params: &BTreeMap<String, String>,
    shared_secret: &str,
) -> String {
    let mut signed = params.clone();
    signed.remove("api_sig");
    signed.remove("format");
    signed.remove("callback");
    signed.insert("api_key".into(), api_key.to_owned());
    signed.insert("method".into(), method.to_owned());
    let signature = api_signature(&signed, shared_secret);
    signed.insert("api_sig".into(), signature);
    signed.insert("format".into(), "json".into());
    let mut serializer = Serializer::new(String::new());
    for (key, value) in signed {
        serializer.append_pair(&key, &value);
    }
    serializer.finish()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FailureKind {
    PendingAuthorization,
    SessionInvalid,
    CredentialsInvalid,
    Retryable,
    Permanent,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApiFailure {
    pub code: Option<i64>,
    pub http_status: u16,
    pub kind: FailureKind,
    pub message: String,
}

impl ApiFailure {
    pub fn network() -> Self {
        Self {
            code: None,
            http_status: 0,
            kind: FailureKind::Retryable,
            message: "无法连接 Last.fm".into(),
        }
    }
}

fn classify_code(code: i64) -> FailureKind {
    match code {
        14 => FailureKind::PendingAuthorization,
        4 | 9 => FailureKind::SessionInvalid,
        10 | 13 | 26 => FailureKind::CredentialsInvalid,
        8 | 11 | 16 | 29 => FailureKind::Retryable,
        _ => FailureKind::Permanent,
    }
}

pub fn parse_api_response(http_status: u16, body: &str) -> Result<Value, ApiFailure> {
    let parsed = serde_json::from_str::<Value>(body).ok();
    if let Some(Value::Object(data)) = parsed.as_ref() {
        if let Some(code_value) = data.get("error") {
            let code = code_value
                .as_i64()
                .or_else(|| code_value.as_str().and_then(|value| value.parse().ok()));
            if let Some(code) = code {
                let message = data
                    .get("message")
                    .and_then(Value::as_str)
                    .filter(|value| !value.trim().is_empty())
                    .unwrap_or("Last.fm 拒绝了请求")
                    .to_owned();
                return Err(ApiFailure {
                    code: Some(code),
                    http_status,
                    kind: classify_code(code),
                    message,
                });
            }
        }
        if (200..300).contains(&http_status) {
            return Ok(parsed.unwrap_or(Value::Null));
        }
    }

    let retryable = http_status == 408
        || http_status == 425
        || http_status == 429
        || (500..600).contains(&http_status);
    Err(ApiFailure {
        code: None,
        http_status,
        kind: if retryable {
            FailureKind::Retryable
        } else {
            FailureKind::Permanent
        },
        message: if parsed.is_some() {
            format!("Last.fm HTTP {http_status}")
        } else {
            format!("Last.fm 返回了无法解析的响应（HTTP {http_status}）")
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn track() -> PublicTrack {
        PublicTrack {
            title: "Song".into(),
            artist: "Artist".into(),
            artists: vec!["Artist".into()],
            album: "Album".into(),
            duration_ms: 180_000,
        }
    }

    #[test]
    fn signatures_match_the_lastfm_desktop_auth_example() {
        let params = BTreeMap::from([
            ("api_key".into(), "xxxxxxxx".into()),
            ("method".into(), "auth.getSession".into()),
            ("token".into(), "xxxxxxx".into()),
        ]);
        assert_eq!(
            api_signature(&params, "mysecret"),
            "68afb32bee072407a63b6c41f3e1e2b4"
        );
    }

    #[test]
    fn signing_is_case_sensitive_and_ignores_format_callback_and_existing_signature() {
        let mut left = BTreeMap::from([
            ("zeta".into(), "last".into()),
            ("Alpha".into(), "upper".into()),
            ("alpha".into(), "lower".into()),
        ]);
        let mut right = left.clone();
        right.insert("format".into(), "xml".into());
        right.insert("callback".into(), "https://example.test".into());
        right.insert("api_sig".into(), "old".into());
        assert_eq!(
            api_signature(&left, "secret"),
            api_signature(&right, "secret")
        );
        left.insert("format".into(), "json".into());
        assert_eq!(
            api_signature(&left, "secret"),
            api_signature(&right, "secret")
        );
    }

    #[test]
    fn signed_form_accepts_unicode_and_omits_format_from_the_signature() {
        let params = BTreeMap::from([
            ("artist".into(), "歌手 A".into()),
            ("track".into(), "歌曲".into()),
        ]);
        let form = signed_form("track.updateNowPlaying", "key", &params, "secret");
        let decoded = url::form_urlencoded::parse(form.as_bytes())
            .into_owned()
            .collect::<BTreeMap<_, _>>();
        assert_eq!(decoded["artist"], "歌手 A");
        assert_eq!(decoded["track"], "歌曲");
        assert_eq!(decoded["format"], "json");
        let unsigned = params
            .into_iter()
            .chain([
                ("api_key".to_owned(), "key".to_owned()),
                ("method".to_owned(), "track.updateNowPlaying".to_owned()),
            ])
            .collect::<BTreeMap<_, _>>();
        assert_eq!(decoded["api_sig"], api_signature(&unsigned, "secret"));
    }

    #[test]
    fn scrobble_entry_obeys_lastfm_eligibility_and_uses_started_at() {
        let payload = ListeningPayload {
            track: track(),
            started_at: "2026-12-28T04:00:00Z".into(),
            played_ms: 90_000,
        };
        let entry = scrobble_from_payload(&payload).unwrap().unwrap();
        assert_eq!(entry.artist, "Artist");
        assert_eq!(entry.track, "Song");
        assert_eq!(entry.album.as_deref(), Some("Album"));
        assert_eq!(entry.timestamp, 1_798_430_400);
        assert_eq!(entry.duration, Some(180));
    }

    #[test]
    fn now_playing_payload_uses_structured_artists_and_optional_metadata() {
        let payload: NowPlayingPayload = serde_json::from_value(json!({
            "track": {
                "title": " Song ",
                "artist": "Fallback Artist",
                "artists": [" First ", "", "Second"],
                "album": " Album ",
                "durationMs": 180_000
            },
            "startedAt": "2026-12-28T04:00:00Z"
        }))
        .unwrap();
        let params = now_playing_params(&payload.track).unwrap();
        assert_eq!(params["artist"], "First, Second");
        assert_eq!(params["track"], "Song");
        assert_eq!(params["album"], "Album");
        assert_eq!(params["duration"], "180");
        assert_eq!(ApiFailure::network().kind, FailureKind::Retryable);
    }

    #[test]
    fn scrobble_requires_more_than_thirty_seconds_and_enough_actual_listening() {
        let mut exact = ListeningPayload {
            track: PublicTrack {
                duration_ms: 30_000,
                ..track()
            },
            started_at: "2026-12-28T04:00:00Z".into(),
            played_ms: 30_000,
        };
        assert_eq!(scrobble_from_payload(&exact).unwrap(), None);
        exact.track.duration_ms = 120_000;
        exact.played_ms = 59_999;
        assert_eq!(scrobble_from_payload(&exact).unwrap(), None);
        exact.played_ms = 60_000;
        assert!(scrobble_from_payload(&exact).unwrap().is_some());
    }

    #[test]
    fn scrobble_batches_use_array_notation_and_sign_based_on_sorted_param_names() {
        let entries = vec![
            ScrobbleEntry {
                artist: "A".into(),
                track: "One".into(),
                timestamp: 1_700_000_000,
                album: None,
                album_artist: None,
                duration: Some(60),
            },
            ScrobbleEntry {
                artist: "B".into(),
                track: "Two".into(),
                timestamp: 1_700_000_100,
                album: Some("Record".into()),
                album_artist: Some("Various Artists".into()),
                duration: Some(120),
            },
        ];
        let params = scrobble_params(&entries);
        assert_eq!(params["artist[0]"], "A");
        assert_eq!(params["artist[1]"], "B");
        assert_eq!(params["albumArtist[1]"], "Various Artists");
        assert!(!params.contains_key("artist"));
    }

    #[test]
    fn lastfm_error_codes_map_to_recovery_actions() {
        let pending = parse_api_response(400, r#"{"error":14,"message":"wait"}"#).unwrap_err();
        assert_eq!(pending.kind, FailureKind::PendingAuthorization);
        let session =
            parse_api_response(403, r#"{"error":"9","message":"bad session"}"#).unwrap_err();
        assert_eq!(session.kind, FailureKind::SessionInvalid);
        let rate = parse_api_response(429, r#"{"error":29,"message":"slow down"}"#).unwrap_err();
        assert_eq!(rate.kind, FailureKind::Retryable);
        let server = parse_api_response(503, "<html>offline</html>").unwrap_err();
        assert_eq!(server.kind, FailureKind::Retryable);
        assert_eq!(
            parse_api_response(200, r#"{"status":"ok"}"#).unwrap(),
            json!({"status":"ok"})
        );
    }
}
