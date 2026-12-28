use crate::protocol::ScrobbleEntry;
use serde_json::Value;

pub const MAX_PENDING: usize = 50;
const MAX_STORAGE_BYTES: usize = 60 * 1024;

fn normalize_entry(mut entry: ScrobbleEntry) -> Option<ScrobbleEntry> {
    entry.artist = entry.artist.trim().to_owned();
    entry.track = entry.track.trim().to_owned();
    entry.album = entry
        .album
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty());
    entry.album_artist = entry
        .album_artist
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty());
    entry.duration = entry.duration.filter(|value| *value > 0);
    entry.is_valid().then_some(entry)
}

pub fn parse_queue(value: &Value) -> Vec<ScrobbleEntry> {
    let Some(items) = value.as_array() else {
        return Vec::new();
    };
    let mut queue = items
        .iter()
        .filter_map(|item| serde_json::from_value::<ScrobbleEntry>(item.clone()).ok())
        .filter_map(normalize_entry)
        .collect::<Vec<_>>();
    if queue.len() > MAX_PENDING {
        queue.drain(..queue.len() - MAX_PENDING);
    }
    queue
}

pub fn push_pending(queue: &mut Vec<ScrobbleEntry>, entry: ScrobbleEntry) {
    let Some(entry) = normalize_entry(entry) else {
        return;
    };
    queue.retain(|existing| {
        !(existing.artist == entry.artist
            && existing.track == entry.track
            && existing.timestamp == entry.timestamp)
    });
    queue.push(entry);
    if queue.len() > MAX_PENDING {
        queue.drain(..queue.len() - MAX_PENDING);
    }
    while queue.len() > 1
        && serde_json::to_vec(queue)
            .map(|bytes| bytes.len() > MAX_STORAGE_BYTES)
            .unwrap_or(true)
    {
        queue.remove(0);
    }
}

pub fn parse_sync_message(value: &Value) -> Option<String> {
    value
        .as_object()?
        .get("message")?
        .as_str()
        .map(str::trim)
        .filter(|message| !message.is_empty())
        .map(|message| message.chars().take(256).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn entry(index: i64) -> ScrobbleEntry {
        ScrobbleEntry {
            artist: format!("Artist {index}"),
            track: format!("Track {index}"),
            timestamp: 1_700_000_000 + index,
            album: Some("Album".into()),
            album_artist: None,
            duration: Some(180),
        }
    }

    #[test]
    fn queue_is_bounded_to_lastfm_batch_size_and_drops_oldest() {
        let mut queue = Vec::new();
        for index in 0..55 {
            push_pending(&mut queue, entry(index));
        }
        assert_eq!(queue.len(), MAX_PENDING);
        assert_eq!(queue.first().unwrap().timestamp, 1_700_000_005);
        assert_eq!(queue.last().unwrap().timestamp, 1_700_000_054);
    }

    #[test]
    fn duplicate_track_and_timestamp_replaces_existing_queue_item() {
        let mut queue = vec![entry(1)];
        let replacement = ScrobbleEntry {
            album: Some("Corrected Album".into()),
            ..entry(1)
        };
        push_pending(&mut queue, replacement);
        assert_eq!(queue.len(), 1);
        assert_eq!(queue[0].album.as_deref(), Some("Corrected Album"));
    }

    #[test]
    fn stored_queue_rejects_malformed_entries() {
        let parsed = parse_queue(&json!([
            entry(1),
            {"artist": "", "track": "No artist", "timestamp": 1},
            {"artist": "A", "track": "B", "timestamp": 0},
            "bad"
        ]));
        assert_eq!(parsed, vec![entry(1)]);
    }

    #[test]
    fn sync_message_is_plain_bounded_text() {
        assert_eq!(
            parse_sync_message(&json!({"message": "  Last.fm 暂不可用  "})),
            Some("Last.fm 暂不可用".into())
        );
        assert_eq!(parse_sync_message(&json!({})), None);
    }
}
