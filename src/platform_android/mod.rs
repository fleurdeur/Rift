//! Software-rendered Slint platform for Android.
//!
//! The stock `i-slint-backend-android-activity` backend only draws with the Skia
//! renderer, which ships no 32-bit Android binaries and needs a full C++ build.
//! This platform keeps the android-activity event loop and paints with Slint's
//! software renderer straight into a `ANativeWindow` buffer, so the same Rust
//! code runs on every Android ABI (arm64, armv7, x86, x86_64) without a GPU
//! backend.

mod anative;
mod display;
mod platform;

pub use platform::{AndroidSoftwarePlatform, run};
