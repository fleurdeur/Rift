#![allow(clippy::too_many_arguments)]
#![allow(clippy::type_complexity)]

pub mod android;
pub mod app;
pub mod audio_presets;
pub mod autoeq;
pub mod crash;
pub mod images;
pub mod library;
pub mod lyrics;
pub mod model;
pub mod paths;
#[cfg(target_os = "android")]
pub mod platform_android;
pub mod player;
pub mod sources;
pub mod theme_bundle;
pub mod theme_manager;
pub mod themes;

slint::include_modules!();

pub fn run() -> anyhow::Result<()> {
    app::run()
}

#[cfg(target_os = "android")]
#[no_mangle]
pub extern "C" fn android_main(app: android_activity::AndroidApp) {
    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("Rift"),
    );
    // `internal_data_path` is the app's private directory
    // (/data/data/<package>/files), where the library JSON lives.
    if let Some(path) = app.internal_data_path() {
        paths::set_root(path);
    }
    // Software-rendered platform: works on every ABI without a GPU backend.
    if let Err(e) = platform_android::run(app) {
        log::error!("Slint init failed: {e}");
    }
}
