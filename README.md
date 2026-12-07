# Rift

**A native Android music player written in Rust + Slint.**

Rift is the Android-native continuation of the Riff music player. It plays local
lossless files, streams from YouTube and SoundCloud, imports public playlists,
and connects to Spotify through its official Web API. The whole UI is rendered
by Slint — no Electron, no WebView, no JavaScript runtime.

## Screens

- **Home** — daily mix, recent plays, recommendations, quick genres
- **Search** — Spotify, YouTube and SoundCloud search with a colour-coded browse grid
- **Library** — liked songs, local files, playlists, albums, artists, downloads
- **Player** — artwork, synced lyrics from several providers, queue, 32-bar
  visualizer and sleep timer
- **Audio editor** — 10-band graphic EQ, 25 headphone profiles, 3-band
  multiband compressor, noise gate, brickwall limiter, bass, reverb,
  speed/pitch, normalizer, scene presets and saved profiles
- **Visualizer** — bars, mirror and pulse modes, reachable from both Now
  Playing and the equalizer card in Settings
- **Themes** — 118 built-in palettes (including Spotify Dark/Light, AMOLED and
  every palette from `spicetify/spicetify-themes`), optional dynamic accent and
  text scaling
- **Settings** — themes, AMOLED, text size, playback quality, Spotify, local
  scanning, cache and import

## Audio

- Local FLAC, WAV, AIFF, ALAC, MP3, OGG, Opus, M4A and AAC via Rodio/Symphonia.
- 10-band peaking EQ, low-shelf bass, reverb, peak normalizer.
- Feed-forward compressor with threshold, ratio, attack, release and makeup gain.
- Three-band multiband compressor with independent thresholds and ratios.
- Noise gate with threshold and release, plus a transparent brickwall limiter.
- 25 selectable headphone profiles, from flat/reference to popular models.
- Saved profiles store the complete signal chain, not just EQ gains.
- Lyrics resolve from local `.lrc`, a JSON cache, LRCLIB, lyrics.ovh and NetEase,
  with automatic fallback.
- Lossless playback is available for local files. Spotify's official API does
  **not** expose full-length or lossless streams to third-party apps, so Spotify
  tracks play as 30-second previews unless Rift finds a matching FLAC/WAV in your
  local library. Rift does not bypass DRM or download from unauthorised sources.

## Spotify

Rift uses the supported Spotify Web API with a **Client Credentials** app:

1. Create an app at <https://developer.spotify.com/dashboard>.
2. Copy its Client ID and Client Secret into **Settings → Spotify**.
3. Tap **Connect**. Rift stores a short-lived token and refreshes it on demand.

This gives catalogue search and public-playlist import. No Spotify account
password or cookie is collected. Playback remains limited to previews and your
own local files, as required by Spotify's developer policy.

## Build

Requirements: Rust stable, Android SDK 35, Android NDK 26.1+, `cargo-ndk`,
JDK 17+.

```bash
export JAVA_HOME="${JAVA_HOME:-/usr/lib/jvm/java-21-openjdk}"
export ANDROID_HOME="$HOME/Android/Sdk"
export ANDROID_NDK_ROOT="$ANDROID_HOME/ndk/26.1.10909125"
export ANDROID_NDK="$ANDROID_NDK_ROOT"
export ANDROID_JAR="$ANDROID_HOME/platforms/android-35/android.jar"

# ARM64 (most phones)
cargo ndk -t arm64-v8a -P 26 -o jniLibs build --release
./scripts/package-android.sh

# Intel emulators
cargo ndk -t x86_64 -P 26 -o jniLibs build --release
cargo ndk -t x86 -P 26 -o jniLibs build --release
RIFT_ABIS="x86_64 x86" ./scripts/package-android.sh
```

`cargo ndk -t` takes Android ABI names (`arm64-v8a`, `armeabi-v7a`). The packaging script uses
`aapt2`, `zipalign` and `apksigner` from build-tools 35.0.0 and produces
`target/Rift.apk`, signed with the release keystore: set `RIFT_KEYSTORE`,
`RIFT_KEYSTORE_PASS` (or `RIFT_KEYSTORE_PASS_FILE`) and optionally
`RIFT_KEY_ALIAS` (default `rift`). There is deliberately no debug-key fallback,
so a misconfigured machine fails instead of shipping an unsigned-looking APK.
Set `RIFT_ABIS` to package a single ABI; multiple ABIs produce one universal APK.

> ARMv7 note: prebuilt Skia binaries are currently published only for 64-bit
> Android. Building ARMv7 compiles Skia from source, so it needs a full NDK
> toolchain, `libclang` discoverable by bindgen, and roughly 2 GB of free disk.
> Until those binaries are published, releases ship ARM64 and the x86 emulator
> ABIs.

## Release

`.github/workflows/android.yml` builds and signs APKs. It needs repository
secrets `RIFT_KEYSTORE_B64` (base64 of the `.jks`) and
`RIFT_KEYSTORE_PASS`. The workflow is started manually
(`gh workflow run android.yml`), so a tag push never publishes an unsigned or
failed build.

Desktop preview (development only):

```bash
cargo run --features desktop
```

## Privacy

No telemetry, no analytics, no accounts required. API credentials and session
tokens stay on the device. Build outputs are stripped and path-scrubbed before
packaging.

## Credits

Rift is a native reimplementation built on the MIT-licensed
[Riff](https://github.com/rootscripts/riff) project and inspired by the Spotify
experience of [Spotui](https://github.com/Spotui/Spotui). The audio feature set
is informed by [Equalizer314](https://github.com/bearinmindcat/Equalizer314)
(GPL-3.0); no Equalizer314 source code is included here.

Built with [Slint](https://slint.dev/), [Rodio](https://github.com/RustAudio/rodio),
[Symphonia](https://github.com/pdeljanov/Symphonia) and
[Lofty](https://github.com/Serial-ATA/lofty-rs).

## License

MIT. See [LICENSE](./LICENSE).
