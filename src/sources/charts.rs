//! Country-aware music charts for the home feed.
//!
//! The phone's public IP decides the storefront country. Apple's public
//! marketing RSS feed provides real chart songs; YouTube is then used only to
//! resolve a playable stream for each chart entry.

use serde_json::Value;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct ChartSong {
    pub title: String,
    pub artist: String,
    pub artwork: Option<String>,
    pub store_url: Option<String>,
}

fn client() -> reqwest::blocking::Client {
    reqwest::blocking::Client::builder()
        .user_agent("Mozilla/5.0 (Linux; Android 14) Rift/1.0")
        .timeout(Duration::from_secs(15))
        .connect_timeout(Duration::from_secs(8))
        .build()
        .unwrap_or_else(|_| reqwest::blocking::Client::new())
}

/// Returns `(country_code, country_name)`. Uses two independent public
/// endpoints so a blocked or rate-limited provider does not break the feed.
pub fn detect_region() -> Option<(String, String)> {
    if let Ok(resp) = client()
        .get("https://ipwho.is/")
        .header("Accept", "application/json")
        .send()
    {
        if let Ok(v) = resp.json::<Value>() {
            if v.get("success").and_then(|x| x.as_bool()).unwrap_or(true) {
                let code = v.get("country_code").and_then(|x| x.as_str()).unwrap_or("");
                let name = v.get("country").and_then(|x| x.as_str()).unwrap_or("");
                if valid_code(code) {
                    return Some((
                        code.to_ascii_lowercase(),
                        if name.is_empty() { code.to_string() } else { name.to_string() },
                    ));
                }
            }
        }
    }

    // Cloudflare's trace endpoint is tiny and reliable, but only returns a code.
    if let Ok(text) = client()
        .get("https://www.cloudflare.com/cdn-cgi/trace")
        .send()
        .and_then(|r| r.text())
    {
        for line in text.lines() {
            if let Some(code) = line.strip_prefix("loc=") {
                if valid_code(code) {
                    return Some((code.to_ascii_lowercase(), code.to_string()));
                }
            }
        }
    }
    None
}

fn valid_code(code: &str) -> bool {
    code.len() == 2 && code.chars().all(|c| c.is_ascii_alphabetic()) && code != "XX" && code != "T1"
}

/// Apple Music "most played" chart for a storefront. Falls back to the US
/// storefront if a country is not supported.
pub fn top(country: &str, limit: usize) -> anyhow::Result<Vec<ChartSong>> {
    let code = if valid_code(country) { country.to_ascii_lowercase() } else { "us".into() };
    let url = format!(
        "https://rss.applemarketingtools.com/api/v2/{code}/music/most-played/{limit}/songs.json"
    );
    let mut data: Value = client().get(&url).send()?.error_for_status()?.json()?;
    let mut results = data
        .pointer_mut("/feed/results")
        .and_then(|x| x.as_array_mut())
        .map(std::mem::take)
        .unwrap_or_default();

    // Some storefronts have no chart. US charts are a better fallback than an
    // empty home screen.
    if results.is_empty() && code != "us" {
        let fallback = format!(
            "https://rss.applemarketingtools.com/api/v2/us/music/most-played/{limit}/songs.json"
        );
        data = client().get(&fallback).send()?.error_for_status()?.json()?;
        results = data
            .pointer_mut("/feed/results")
            .and_then(|x| x.as_array_mut())
            .map(std::mem::take)
            .unwrap_or_default();
    }

    let mut out = Vec::new();
    for r in results {
        let title = r.get("name").and_then(|x| x.as_str()).unwrap_or("").trim();
        let artist = r.get("artistName").and_then(|x| x.as_str()).unwrap_or("").trim();
        if title.is_empty() || artist.is_empty() {
            continue;
        }
        let art = r
            .get("artworkUrl100")
            .and_then(|x| x.as_str())
            .map(|u| u.replace("100x100bb", "600x600bb").replace("100x100", "600x600"));
        out.push(ChartSong {
            title: title.to_string(),
            artist: artist.to_string(),
            artwork: art,
            store_url: r.get("url").and_then(|x| x.as_str()).map(|s| s.to_string()),
        });
    }
    if out.is_empty() {
        anyhow::bail!("chart returned no songs");
    }
    Ok(out)
}

/// Heuristic guard against local-language chart entries dominating a feed
/// built for listeners who want international/mainstream music. The list is
/// intentionally conservative and only matches whole words/phrases.
pub fn is_probably_tagalog(title: &str) -> bool {
    let t = format!(" {} ", title.to_lowercase().replace('-', " "));
    const WORDS: &[&str] = &[
        " pag ibig ", " pagibig ", " mahal ", " alabang ", " ako ", " ikaw ", " tayo ",
        " bakit ", " hindi ", " kung ", " salamat ", " puso ", " buhay ", " gabi ",
        " umaga ", " araw ", " bituin ", " langit ", " alaala ", " pagmamahal ",
        " damdamin ", " kilig ", " sana ", " muli ", " multo ", " kalapastangan ",
        " bagyo ", " shuloks ", " weng weng ", " para bang ", " na para ", " ang ",
        " mga ", " wala ", " dahil ", " habang ", " sandali ", " pangako ",
    ];
    WORDS.iter().any(|w| t.contains(w))
}
