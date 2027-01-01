# Ahura ASR — source code

Offline Persian/English dictation for Windows, built with Rust.
Speech engine: TinyASR (Telegram) in `upstream/` (Apache-2.0).
App UI + recording + hotkey: `app/src/main.rs` (native Win32, no GUI framework).
Models are embedded into the exe from `app/models/`:
- `en-fa.tzf` — Persian+English ASR model
- `silero_vad.onnx` — voice activity detection
- `tinylid.bin` — spoken language identification (auto fa/en)

## Build on Windows
Install Rust (MSVC toolchain) and Visual Studio Build Tools, then:

```
set RUSTFLAGS=-C target-feature=+crt-static -L native=%CD%\implibs-msvc -l static=synchronization
cargo build --release --manifest-path app\Cargo.toml
```

Result: `app\target\release\AhuraASR.exe` — a single self-contained file
(static CRT, models embedded; only system DLLs are used).
`implibs-msvc\synchronization.lib` is a static WaitOnAddress implementation
for Windows installs that lack that entry point.

## Cross-compile from Linux
`cargo install cargo-xwin`, then:

```
RUSTFLAGS="-C target-feature=+crt-static -L native=$PWD/implibs-msvc -l static=synchronization" \
  cargo-xwin build --release --target x86_64-pc-windows-msvc --manifest-path app/Cargo.toml
```
