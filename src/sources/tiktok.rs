use crate::model::{Source, Track};

/// Resolve a shared TikTok / Douyin / short-video URL to a downloadable audio
/// clip. The public tikwm resolver returns the original sound track (not a
/// re-encoded recording of the whole video), which keeps the creator's effects
/// and avoids the "wrong remix" problem.
pub fn resolve(url: &str) -> anyhow::Result<Vec<Track>> {
    let url = extract_url(url).ok_or_else(|| anyhow::anyhow!("No link found"))?;
    if !is_short_video(&url) {
        anyhow::bail!("That link is not a supported short-video URL");
    }
    let api = format!(
        "https://tikwm.com/api/?url={}",
        urlencoding::encode(&url)
    );
    let client = crate::images::http_client();
    let data: serde_json::Value = client
        .get(&api)
        .header("User-Agent", "Mozilla/5.0 (Linux; Android 13) Rift/1.0")
        .send()?
        .error_for_status()?
        .json()?;
    let Some(d) = data.get("data") else {
        anyhow::bail!("TikTok resolver returned no data");
    };
    let music = d.get("music");
    let id = d
        .get("id")
        .and_then(|v| v.as_str())
        .or_else(|| d.get("aweme_id").and_then(|v| v.as_str()))
        .unwrap_or("shared");
    let title = music
        .and_then(|m| m.get("title"))
        .and_then(|v| v.as_str())
        .or_else(|| d.get("title").and_then(|v| v.as_str()))
        .unwrap_or("Shared clip")
        .to_string();
    let artist = music
        .and_then(|m| m.get("author"))
        .and_then(|v| v.as_str())
        .or_else(|| d.pointer("/author/nickname").and_then(|v| v.as_str()))
        .unwrap_or("TikTok")
        .to_string();
    let art = music
        .and_then(|m| m.get("cover"))
        .and_then(|v| v.as_str())
        .or_else(|| d.get("cover").and_then(|v| v.as_str()))
        .map(|s| s.to_string());
    let audio = music
        .and_then(|m| m.get("play"))
        .and_then(|v| v.as_str())
        .or_else(|| d.get("music").and_then(|m| m.get("play")).and_then(|v| v.as_str()))
        .or_else(|| d.get("play").and_then(|v| v.as_str()))
        .map(|s| s.to_string())
        .ok_or_else(|| anyhow::anyhow!("No audio stream in this post"))?;
    let duration = d
        .get("duration")
        .and_then(|v| v.as_u64())
        .or_else(|| music.and_then(|m| m.get("duration")).and_then(|v| v.as_u64()))
        .unwrap_or(0);

    let tid = format!("tt:{id}");
    let mut t = Track::new(tid.clone(), title, artist, Source::Clip);
    t.duration = duration;
    t.artwork = art;
    t.stream_url = Some(audio);
    t.is_clip = true;
    // Short-video posts often carry a quarter-second of silence at the tail.
    if t.duration > 2 {
        t.clip_end = t.duration.saturating_sub(250);
    }
    t.accent = crate::model::accent_for(&tid);
    Ok(vec![t])
}

pub fn extract_url(text: &str) -> Option<String> {
    for token in text.split_whitespace() {
        let token = token.trim_matches(|c: char| c == '"' || c == '\'' || c == ')' || c == ']');
        if token.starts_with("http://") || token.starts_with("https://") {
            return Some(token.to_string());
        }
    }
    if text.starts_with("http://") || text.starts_with("https://") {
        return Some(text.trim().to_string());
    }
    None
}

pub fn is_short_video(url: &str) -> bool {
    let u = url.to_ascii_lowercase();
    u.contains("tiktok.com")
        || u.contains("douyin.com")
        || u.contains("iesdouyin.com")
        || u.contains("triller.co")
        || u.contains("clapper.app")
}
