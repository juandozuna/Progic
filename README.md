# Progic

[Download for macOS and Windows](https://juandozuna.github.io/Progic/) · [Prereleases](https://github.com/juandozuna/Progic/releases) · [Comparison and limitations](docs/analysis.md)

Progic is a desktop audio workstation with a Rust audio engine and a Tauri webview editor. It runs locally. **v0.1.0-alpha.1 is an early prerelease.** Save frequently and keep copies of important takes. This build has no crash recovery.

![Progic showing seven instrument tracks and the piano roll](site/studio.png)

## Try a session

1. Press Space to play the built-in pentatonic exercise. Drag the upper ruler to change the yellow cycle range. Press C to disable cycle playback.
2. Choose **File → New project** for a blank session. Add a track or import audio or MIDI. Double-click an instrument lane to create a region. Click in the piano roll to add notes and right-click to erase. Drag note edges to resize.
3. Select an instrument and press R. Play the computer keys A W S E D F T G Y H U J K. On an audio track, R records the default microphone instead. An armed track takes priority. Space ends the take. Recordings are single-pass, including when cycle is enabled.
4. Press X for the mixer. Use the inspector to change an instrument, transpose a region, or adjust delay and reverb. Use Q to quantize the selected MIDI region.
5. Save a **.progic** file to keep the score and embedded audio together. Reopen it with **File → Open**. Bounce exports the complete stereo arrangement to a 24-bit, 48 kHz WAV with the current mute and solo settings. File → Export MIDI writes notes with the project tempo.

## Builds

- **macOS 12+** — Extract the universal ZIP and open Progic.app. Apple silicon and Intel slices are included. The app has a local ad hoc signature and is not notarized. Gatekeeper may block it.
- **Windows 10/11 x64** — Extract the ZIP and run Progic.exe. Requires Microsoft Edge WebView2 Runtime. The executable is unsigned and Windows may show a warning.

Use the SHA256SUMS.txt file from the same prerelease to check downloads. The application does not include Apple code or content. Logic Pro session files and third-party plug-ins are unsupported.

## Development

Install stable Rust and platform tools (Xcode command-line tools on macOS, MSVC build tools, Windows SDK and WebView2 on Windows). No JavaScript build step is required.

```sh
cargo run --locked
cargo test --release --locked
cargo clippy --release --all-targets --locked -- -D warnings
cargo run --release --locked -- --self-test
cargo run --release --locked -- --check-studio
```

The first self-test renders an isolated note, creates an audio project, deletes the original, and renders from the reopened archive. The second launches the real webview, checks the editor, and renders the score through native IPC. Neither requires an audio device. On a system with audio output, opt in to a muted playback test with `cargo test --release native_playback_keeps_time_while_muted -- --ignored`.

For UI regression tests, install Playwright locally with `npm install --no-save --package-lock=false playwright`, then run `npx playwright install chromium webkit` and `node tests/ui.cjs`. These tests use a simulated bridge for deterministic editor checks.

Build the universal Mac package with `rustup target add aarch64-apple-darwin x86_64-apple-darwin` and `scripts/mac.sh` on a Mac. The Windows workflow builds, exercises and packages the x64 executable. The Pages workflow deploys only the site directory.

## Limits in this alpha

- One tempo, 4/4, up to 256 tracks and four hours per project. Very large projects can exhaust memory. Bounces must fit a standard WAV under 4 GiB.
- Mono and stereo WAV, AIFF, FLAC, MP3, Vorbis Ogg and compatible M4A files. Each clip or take is limited to 512 MiB of decoded stereo float audio. Compressed formats can include encoder padding. Changing tempo preserves audio duration without time stretching.
- MIDI types 0 and 1 import note events at the project tempo. Controller data, program changes, imported tempo maps, external hardware MIDI and sustain are unsupported. Computer-keyboard recording is approximate and uses short note previews.
- Single default input and output. No latency calibration, punch recording, monitoring or device selector. Save before quitting. Recorded takes are temporary until saved.
