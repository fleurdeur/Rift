//! Runtime theme catalogue.
//!
//! Built-in Rift palettes are always available. Spicetify `color.ini` files are
//! installed from the bundled theme assets into the app data directory on first
//! run, then parsed from disk. Users can drop additional `color.ini` or JSON
//! themes into the same directory and they appear automatically after a restart.

use crate::paths;
use crate::themes;
use serde::Deserialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct LoadedTheme {
    pub group: String,
    pub name: String,
    pub accent: String,
    pub bg: String,
    pub surface: String,
    pub text: String,
    pub sub: String,
    pub light: bool,
}

impl LoadedTheme {
    pub fn from_static(t: &themes::ThemePreset) -> Self {
        Self {
            group: t.group.to_string(),
            name: t.name.to_string(),
            accent: t.accent.to_string(),
            bg: t.bg.to_string(),
            surface: t.surface.to_string(),
            text: t.text.to_string(),
            sub: t.sub.to_string(),
            light: t.light,
        }
    }
}

#[derive(Debug, Deserialize)]
struct JsonTheme {
    #[serde(default)]
    group: String,
    #[serde(default)]
    name: String,
    accent: String,
    bg: String,
    #[serde(default)]
    surface: String,
    text: String,
    #[serde(default)]
    sub: String,
    #[serde(default)]
    light: Option<bool>,
}

fn normalized_hex(raw: &str) -> Option<String> {
    let v = raw.trim().trim_start_matches('#').trim();
    if v.len() == 3 && v.chars().all(|c| c.is_ascii_hexdigit()) {
        let mut out = String::from("#");
        for c in v.chars() {
            out.push(c);
            out.push(c);
        }
        return Some(out.to_ascii_lowercase());
    }
    if (v.len() == 6 || v.len() == 8) && v.chars().all(|c| c.is_ascii_hexdigit()) {
        return Some(format!("#{}", &v[..6]).to_ascii_lowercase());
    }
    None
}

fn luminance(hex: &str) -> f32 {
    let v = hex.trim_start_matches('#');
    if v.len() < 6 {
        return 0.0;
    }
    let r = u8::from_str_radix(&v[0..2], 16).unwrap_or(0) as f32 / 255.0;
    let g = u8::from_str_radix(&v[2..4], 16).unwrap_or(0) as f32 / 255.0;
    let b = u8::from_str_radix(&v[4..6], 16).unwrap_or(0) as f32 / 255.0;
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

fn is_light(bg: &str) -> bool {
    luminance(bg) > 0.56
}

fn group_for(root: &Path, file: &Path) -> String {
    let rel = file.strip_prefix(root).unwrap_or(file);
    let mut comps: Vec<_> = rel.components().map(|c| c.as_os_str().to_string_lossy().to_string()).collect();
    if comps.len() > 1 && comps[0] == "bundled" {
        comps.remove(0);
    }
    if comps.len() > 1 {
        comps[0].clone()
    } else {
        file.file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "Custom".into())
    }
}

fn parse_ini(root: &Path, file: &Path, text: &str, add: &mut Vec<LoadedTheme>) {
    let group = group_for(root, file);
    let mut section = String::new();
    let mut values: Vec<(String, String)> = Vec::new();
    let mut flush = |section: &str, values: &[(String, String)]| {
        if section.is_empty() || values.is_empty() {
            return;
        }
        let get = |key: &str| {
            values
                .iter()
                .find(|(k, _)| k == key)
                .map(|(_, v)| v.as_str())
        };
        let main = get("main").or_else(|| get("background")).or_else(|| get("sidebar"));
        let text_col = get("text").or_else(|| get("foreground"));
        let accent = get("button")
            .or_else(|| get("accent"))
            .or_else(|| get("banner"))
            .or_else(|| get("button-active"))
            .or_else(|| get("tab-active"))
            .or_else(|| get("notification"));
        // A few community themes omit text/subtext or are intentionally blank.
        // Fill sensible Spotify defaults instead of dropping those palettes.
        let bg = main.and_then(normalized_hex).unwrap_or_else(|| "#121212".into());
        let fg = text_col.and_then(normalized_hex).unwrap_or_else(|| "#ffffff".into());
        let ac = accent.and_then(normalized_hex).unwrap_or_else(|| "#1ed760".into());
        let surface = get("card")
            .or_else(|| get("player"))
            .or_else(|| get("sidebar"))
            .or_else(|| get("main"))
            .and_then(normalized_hex)
            .unwrap_or_else(|| bg.clone());
        let sub = get("subtext")
            .or_else(|| get("extratext"))
            .or_else(|| get("misc"))
            .and_then(normalized_hex)
            .unwrap_or_else(|| fg.clone());
        let name = if section.eq_ignore_ascii_case("base") {
            group.clone()
        } else {
            section.to_string()
        };
        add.push(LoadedTheme {
            group: group.clone(),
            name,
            accent: ac,
            light: is_light(&bg),
            bg,
            surface,
            text: fg,
            sub,
        });
    };

    for raw in text.lines() {
        let mut line = raw.trim();
        if let Some(pos) = line.find([';', '#']) {
            // Keep hex colours intact: only treat these as comments when they
            // start the line or follow whitespace (not immediately after '=').
            if pos == 0 || line.as_bytes().get(pos.wrapping_sub(1)) == Some(&b' ') {
                line = line[..pos].trim();
            }
        }
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            flush(&section, &values);
            section = line[1..line.len() - 1].trim().to_string();
            values.clear();
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            values.push((k.trim().to_ascii_lowercase(), v.trim().to_string()));
        }
    }
    flush(&section, &values);
}

fn parse_json(file: &Path, text: &str, add: &mut Vec<LoadedTheme>) {
    let Ok(mut t) = serde_json::from_str::<JsonTheme>(text) else {
        return;
    };
    if t.name.is_empty() {
        t.name = file
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "Custom theme".into());
    }
    if t.group.is_empty() {
        t.group = "Custom".into();
    }
    let (Some(bg), Some(fg), Some(ac)) = (
        normalized_hex(&t.bg),
        normalized_hex(&t.text),
        normalized_hex(&t.accent),
    ) else {
        return;
    };
    let surface = normalized_hex(&t.surface).unwrap_or_else(|| bg.clone());
    let sub = normalized_hex(&t.sub).unwrap_or_else(|| fg.clone());
    add.push(LoadedTheme {
        group: t.group,
        name: t.name,
        accent: ac,
        light: t.light.unwrap_or_else(|| is_light(&bg)),
        bg,
        surface,
        text: fg,
        sub,
    });
}

fn scan_dir(root: &Path, dir: &Path, add: &mut Vec<LoadedTheme>, depth: u8) {
    if depth > 4 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            scan_dir(root, &path, add, depth + 1);
            continue;
        }
        let Some(ext) = path.extension().and_then(|e| e.to_str()) else { continue };
        let Ok(text) = std::fs::read_to_string(&path) else { continue };
        match ext.to_ascii_lowercase().as_str() {
            "ini" => parse_ini(root, &path, &text, add),
            "json" => parse_json(&path, &text, add),
            _ => {}
        }
    }
}

fn install_bundled() {
    let root = paths::paths().themes.join("bundled");
    for (rel, contents) in crate::theme_bundle::BUNDLED {
        let path = root.join(rel);
        if path.exists() {
            continue;
        }
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(path, contents);
    }
}

/// Builds the runtime catalogue. If disk parsing fails entirely, the full
/// generated palette list is used so the picker is never empty.
pub fn load_catalog() -> Vec<LoadedTheme> {
    install_bundled();
    let mut all = Vec::new();
    for t in themes::THEMES.iter().take(3) {
        all.push(LoadedTheme::from_static(t));
    }
    let before = all.len();
    scan_dir(&paths::paths().themes, &paths::paths().themes, &mut all, 0);
    if all.len() == before {
        for t in themes::THEMES.iter().skip(3) {
            all.push(LoadedTheme::from_static(t));
        }
    }

    let mut seen = HashSet::new();
    all.retain(|t| seen.insert(format!("{}\u{1f}{}", t.group.to_lowercase(), t.name.to_lowercase())));
    all
}
