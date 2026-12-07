use std::path::PathBuf;
use std::sync::OnceLock;

static CRASH_LOG: OnceLock<PathBuf> = OnceLock::new();

fn crash_log_path() -> Option<PathBuf> {
    Some(
        CRASH_LOG
            .get_or_init(|| crate::paths::paths().root.join("crash.log"))
            .clone(),
    )
}

/// Install a panic hook that records the message and location to crash.log so
/// the next launch can surface what happened instead of dying silently.
pub fn install() {
    let path = crash_log_path();
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let msg = format!(
            "{}\n--- location: {}\n--- backtrace disabled in release\n",
            info,
            info.location()
                .map(|l| format!("{}:{}", l.file(), l.line()))
                .unwrap_or_else(|| "unknown".into()),
        );
        if let Some(path) = path.as_ref() {
            use std::io::Write;
            if let Ok(mut f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)
            {
                let _ = writeln!(f, "[{}] {msg}", chrono_timestamp());
            }
        }
        log::error!("panic: {msg}");
        previous(info);
    }));
}

/// Returns the last recorded crash, then archives it so it is shown only once.
pub fn take_last_crash() -> Option<String> {
    let path = crash_log_path()?;
    let text = std::fs::read_to_string(&path).ok()?;
    if text.trim().is_empty() {
        return None;
    }
    let collect = |n: usize| {
        text.lines()
            .rev()
            .take(n)
            .map(|l| l.to_string())
            .collect::<Vec<_>>()
            .iter()
            .rev()
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    };
    let last = collect(8);
    let _ = std::fs::write(path, "");
    Some(last)
}

fn chrono_timestamp() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("{secs}")
}
