#[cfg(target_os = "android")]
mod imp {
    use std::fs::{self, OpenOptions};
    use std::io::Write;
    use std::path::PathBuf;

    fn crash_log_path() -> PathBuf {
        crate::paths::root().join("last-crash.txt")
    }

    pub fn install() {
        let default_hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            // Panics inside the event loop may be caught by the platform; keep a
            // record on disk so the next launch can surface it.
            let path = crash_log_path();
            if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&path) {
                let _ = writeln!(file, "{info}");
            }
            log::error!("panic: {info}");
            default_hook(info);
        }));
    }

    pub fn take_last_crash() -> Option<String> {
        let path = crash_log_path();
        let text = fs::read_to_string(&path).ok();
        let _ = fs::remove_file(&path);
        text
    }
}

#[cfg(not(target_os = "android"))]
mod imp {
    pub fn install() {}

    pub fn take_last_crash() -> Option<String> {
        None
    }
}

pub use imp::*;
