use crate::model::{DEFAULT_EQ_FREQS, DEFAULT_EQ_QS};
use serde::Deserialize;
use std::sync::OnceLock;

#[derive(Debug, Clone, Deserialize)]
struct RawEntry {
    n: String,
    s: String,
    t: String,
    #[serde(default)]
    r: String,
    p: String,
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub index: usize,
    pub name: String,
    pub source: String,
    pub kind: String,
    pub rig: String,
    path: String,
}

impl Entry {
    pub fn label(&self) -> String {
        let detail = [self.source.as_str(), self.kind.as_str(), self.rig.as_str()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");
        if detail.is_empty() {
            self.name.clone()
        } else {
            format!("{}  ·  {}", self.name, detail)
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Profile {
    pub name: String,
    pub gains: [f32; 10],
    pub freqs: [f32; 10],
    pub qs: [f32; 10],
    pub types: [i32; 10],
    pub preamp: f32,
}

fn entries() -> &'static Vec<Entry> {
    static ENTRIES: OnceLock<Vec<Entry>> = OnceLock::new();
    ENTRIES.get_or_init(|| {
        let raw: Vec<RawEntry> =
            serde_json::from_str(include_str!("../assets/autoeq/index.json")).unwrap_or_default();
        raw.into_iter()
            .enumerate()
            .map(|(index, e)| Entry {
                index,
                name: e.n,
                source: e.s,
                kind: e.t,
                rig: e.r,
                path: e.p,
            })
            .collect()
    })
}

pub fn total() -> usize {
    entries().len()
}

pub fn search(query: &str, limit: usize) -> Vec<Entry> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        // A useful default: the most recognisable community reference rigs.
        let preferred = ["crinacle", "oratory1990", "referenceaudioanalyzer", "rtings"];
        let mut out: Vec<Entry> = entries()
            .iter()
            .filter(|e| preferred.iter().any(|p| e.source.to_lowercase().contains(p)))
            .take(limit)
            .cloned()
            .collect();
        if out.len() < limit {
            out.extend(entries().iter().take(limit - out.len()).cloned());
        }
        return out;
    }
    let words: Vec<&str> = q.split_whitespace().collect();
    let mut hits: Vec<Entry> = entries()
        .iter()
        .filter(|e| {
            let hay = format!("{} {} {} {}", e.name, e.source, e.kind, e.rig).to_lowercase();
            words.iter().all(|w| hay.contains(w))
        })
        .cloned()
        .collect();
    hits.sort_by_key(|e| {
        let n = e.name.to_lowercase();
        (
            !n.starts_with(&q),
            n.find(&q).unwrap_or(usize::MAX),
            n.len(),
            n,
        )
    });
    hits.truncate(limit);
    hits
}

pub fn entry(index: usize) -> Option<Entry> {
    // `index` is the logical index inside the last search result list, which
    // the UI stores as labels. Resolve by index into the full catalogue using
    // the stable synthetic index handed to the UI by `lookup`.
    SEARCH_CACHE
        .get_or_init(|| std::sync::Mutex::new(Vec::new()))
        .lock()
        .ok()
        .and_then(|c| c.get(index).cloned())
}

static SEARCH_CACHE: OnceLock<std::sync::Mutex<Vec<Entry>>> = OnceLock::new();

pub fn remember(results: &[Entry]) {
    if let Ok(mut c) = SEARCH_CACHE.get_or_init(|| std::sync::Mutex::new(Vec::new())).lock() {
        *c = results.to_vec();
    }
}

pub fn load(entry: &Entry) -> anyhow::Result<Profile> {
    let base = entry.path.trim_end_matches(".txt");
    let encoded = base
        .split('/')
        .map(|part| urlencoding::encode(part).to_string())
        .collect::<Vec<_>>()
        .join("/");
    let url = format!(
        "https://raw.githubusercontent.com/jaakkopasanen/AutoEq/master/results/{encoded}%20ParametricEQ.txt"
    );
    let text = crate::images::http_client()
        .get(&url)
        .header("User-Agent", "Rift/1.0 (AutoEQ importer)")
        .send()?
        .error_for_status()?
        .text()?;
    let mut profile = Profile {
        name: entry.name.clone(),
        freqs: DEFAULT_EQ_FREQS,
        qs: DEFAULT_EQ_QS,
        types: [5; 10],
        ..Default::default()
    };
    for line in text.lines() {
        let line = line.trim();
        if line.to_lowercase().starts_with("preamp:") {
            if let Some(v) = line.split_whitespace().nth(1) {
                profile.preamp = v.parse::<f32>().unwrap_or(0.0).clamp(-24.0, 24.0);
            }
            continue;
        }
        if !line.to_lowercase().starts_with("filter") {
            continue;
        }
        let Some(colon) = line.find(':') else { continue };
        let body = line[colon + 1..].trim();
        let tokens: Vec<&str> = body.split_whitespace().collect();
        // ON PK Fc 43 Hz Gain 0.4 dB Q 0.5
        let mut on = true;
        let mut ftype = "PK";
        let mut freq: f32 = 1000.0;
        let mut gain: f32 = 0.0;
        let mut q: f32 = 1.0;
        let mut i = 0;
        while i < tokens.len() {
            match tokens[i].to_ascii_lowercase().as_str() {
                "on" => on = true,
                "off" => on = false,
                "pk" | "peak" | "ls" | "lowshelf" | "hs" | "highshelf" | "lp" | "lowpass"
                | "hp" | "highpass" | "bp" | "bandpass" | "no" | "notch" => {
                    ftype = tokens[i]
                }
                "fc" => {
                    if let Some(v) = tokens.get(i + 1) {
                        freq = v.parse().unwrap_or(1000.0);
                    }
                }
                "gain" => {
                    if let Some(v) = tokens.get(i + 1) {
                        gain = v.parse().unwrap_or(0.0);
                    }
                }
                "q" => {
                    if let Some(v) = tokens.get(i + 1) {
                        q = v.parse().unwrap_or(1.0);
                    }
                }
                _ => {}
            }
            i += 1;
        }
        if !on {
            continue;
        }
        let slot = profile.types.iter().position(|t| *t == 5);
        let Some(slot) = slot else { break };
        profile.freqs[slot] = freq.clamp(20.0, 20000.0);
        profile.gains[slot] = gain.clamp(-24.0, 24.0);
        profile.qs[slot] = q.clamp(0.2, 8.0);
        profile.types[slot] = match ftype.to_ascii_lowercase().as_str() {
            "ls" | "lowshelf" => 1,
            "hs" | "highshelf" => 2,
            "lp" | "lowpass" => 3,
            "hp" | "highpass" => 4,
            "bp" | "bandpass" | "no" | "notch" => 5,
            _ => 0,
        };
    }
    if profile.types.iter().all(|t| *t == 5) {
        anyhow::bail!("That AutoEQ profile has no usable filters");
    }
    Ok(profile)
}
