# Ahura ASR

## فارسی

**اهورا ASR** یک برنامهٔ تبدیل صدا به متن فارسی و انگلیسی برای **ویندوز و
اندروید** است که کاملاً آفلاین کار می‌کند؛ نه اینترنت می‌خواهد، نه حساب
کاربری و صدای شما هیچ‌وقت از کامپیوتر یا گوشی‌تان بیرون نمی‌رود. در
ویندوز با کلید سراسری در هر برنامه‌ای دیکته می‌کنید و در اندروید به‌صورت
یک کیبورد صوتی سبک کار می‌کند که فقط وقتی رویش سوییچ می‌کنید فعال می‌شود.

- در هر برنامه‌ای که هستید کلید سراسری را بزنید (پیش‌فرض `F9` است و در
  تنظیمات می‌توانید آن را به هر کلیدی که دوست دارید تغییر دهید)، فارسی یا
  انگلیسی صحبت کنید و متن همان‌جا که تایپ می‌کنید نوشته می‌شود.
- زبان به‌صورت خودکار تشخیص داده می‌شود؛ فارسی حرف بزنید فارسی می‌نویسد و
  انگلیسی حرف بزنید انگلیسی. حالت ثابت فارسی یا انگلیسی هم دارد.
- هنگام صحبت‌کردن متن را زنده می‌بینید و با `Esc` می‌توانید ضبط را لغو کنید.
- دو حالت ضبط دارد: کلیک برای شروع و پایان، یا نگه‌داشتن کلید هنگام صحبت.
- داشبورد برنامه آمار دیکته‌هایتان را نشان می‌دهد و تاریخچهٔ متن‌ها روی
  سیستم خودتان ذخیره می‌شود؛ قابل جستجو، ویرایش و خروجی‌گرفتن است.
- رابط برنامه هم فارسی راست‌چین دارد و هم English چپ‌چین.
- کل برنامه یک فایل تکی `AhuraASR.exe` است (حدود ۴۲ مگابایت)؛ نصب و
  پیش‌نیاز ندارد.

- **سبک و سریع:** کل برنامه فقط حدود ۴۲ مگابایت است؛ مثل ابزارهای مبتنی بر
  Whisper لازم نیست مدل‌های چندگیگابایتی دانلود کنید و کارت گرافیک هم
  نمی‌خواهد. روی پردازندهٔ معمولی، جملهٔ ۱۵ ثانیه‌ای در کمتر از یک ثانیه
  به متن تبدیل می‌شود و هنگام صحبت هم متن را زنده می‌بینید.
- اولین برنامهٔ دسکتاپ دیکته با موتور TinyASR تلگرام برای فارسی و انگلیسی
  است؛ همان کیفیتی که در تبدیل صدا به متن تلگرام دیده‌اید، حالا در همهٔ
  برنامه‌های ویندوز و کاملاً آفلاین و رایگان.

- **نسخهٔ اندروید:** کیبورد صوتی مینیمال Ahura ASR برای گوشی هم هست؛ از
  بخش Releases فایل `AhuraASR-android-v1.1.0.apk` را نصب کنید، در تنظیمات
  کیبورد گوشی فعالش کنید و هرجا خواستید رویش سوییچ کنید. تا وقتی این
  کیبورد انتخاب نشده هیچ مصرف باتری ندارد؛ دکمهٔ میکروفون را نگه دارید،
  فارسی یا انگلیسی صحبت کنید و متن همان‌جا نوشته می‌شود.

### راهنمای دانلود و اجرا

1. به صفحهٔ [Releases](https://github.com/ahuraaD/Ahura-ASR/releases) بروید.
2. در آخرین نسخه، از بخش **Assets** فایل `AhuraASR-v1.0.0.zip` را دانلود کنید.
3. فایل زیپ را از حالت فشرده خارج کنید (راست‌کلیک و **Extract All**).
4. فایل `AhuraASR.exe` را اجرا کنید؛ نصب لازم نیست.
5. اگر ویندوز به‌خاطر امضا نداشتن فایل هشدار SmartScreen نشان داد، روی
   **More info** و بعد **Run anyway** بزنید.
6. در هر برنامه‌ای کلید سراسری را بزنید (پیش‌فرض `F9`، قابل تغییر در
   تنظیمات)، صحبت کنید و دوباره همان کلید را بزنید تا متن نوشته شود.

ساخته‌شده توسط **Ahura** — ارتباط: [t.me/AhuraWork](https://t.me/AhuraWork)

---

**Fast, fully offline voice-to-text for English and Persian — Windows app + Android voice keyboard.**

Press your hotkey anywhere, speak, and the text is pasted right where you are
typing. No account, no cloud, no internet — your voice never leaves your
computer.

![Platform](https://img.shields.io/badge/platform-Windows-blue)
![Offline](https://img.shields.io/badge/100%25-offline-green)
![Languages](https://img.shields.io/badge/Persian%20%2B%20English-auto--detect-orange)

---

## What is it?

Ahura ASR is a lightweight dictation app built on
[TinyASR](https://github.com/dkaraush/tinyasr), the speech recognition engine
behind Telegram's voice-to-text, using its Persian + English (`en-fa`) model.
The whole app — engine, models and interface — ships as **one single
`AhuraASR.exe` file** (~42 MB). Nothing to install, no runtime dependencies,
no DLLs to hunt down.

It was created because good offline dictation is hard to find: most tools
either don't support Persian well or send your voice to a server. Ahura ASR
does neither — it works just as well for **English** dictation, with the
same speed and the same privacy, whether English is your first language or
you switch between English and Persian all day.

## Why Ahura ASR? (vs Whisper and other dictation tools)

Ahura ASR is the first desktop dictation app built on Telegram's TinyASR
engine for **Persian and English** — the same recognition quality Telegram
users know from voice-to-text, now in every Windows app and as an Android voice keyboard, fully offline.

| | Ahura ASR | Whisper-based apps | Windows Voice Typing | Cloud dictation |
|---|---|---|---|---|
| Download size | **~35 MB total** | 0.5–3 GB model files | built in | — |
| Persian | ✅ native, fast | ⚠️ slow on CPU, heavy models | ❌ not supported | ⚠️ paid/limited |
| English | ✅ | ✅ | ✅ | ✅ |
| Works offline | ✅ 100% | ✅ | ⚠️ partial | ❌ |
| Speed on CPU | **sub-second** | seconds to minutes | fast | network-bound |
| GPU needed | ❌ no | often, for usable speed | ❌ | ❌ |
| Privacy | voice never leaves your PC | local | local/cloud mix | voice sent to servers |
| Price | free & open source | free | free | subscription |

**Lightweight:** the entire app — engine, Persian+English model, language
detection and interface — is one ~42 MB exe. No installer, no runtime, no
2 GB model download, no GPU. It runs comfortably on an ordinary laptop.

**Fast:** TinyASR was built for phones, so on a desktop CPU it transcribes
faster than you can speak — a 15-second sentence comes back in well under a
second, with live text while you talk.

**Private:** recognition happens on your machine. No account, no cloud, no
telemetry, no subscription — your voice is never uploaded anywhere.

**Bilingual by design:** speak Persian, get Persian; speak English, get
English. Automatic language detection switches for you, and the interface
itself is available in Persian (RTL) and English (LTR).

*Keywords: offline speech recognition, Persian speech-to-text, Farsi
dictation, English dictation, voice typing Windows, Android voice keyboard,
offline voice keyboard Android, speech-to-text Android, TinyASR, Telegram
voice-to-text, Whisper alternative, free dictation software, تبدیل صدا به
متن فارسی، تایپ صوتی آفلاین، کیبورد صوتی اندروید.*

## Features

- 🎙️ **Dictate anywhere** — global hotkey (default `F9`, fully customizable)
  starts/stops recording in any app; the result is pasted at your cursor.
- ✨ **Automatic language detection** — speak Persian and it writes Persian,
  speak English and it writes English. Manual Persian/English modes are also
  available.
- 🔴 **Live partial text** — while you speak, a minimal floating pill shows a
  pulsing record dot, a live waveform, a timer, and the text recognized so
  far, updated about every second.
- ⌨️ **Two recording modes** — click to start/stop, or hold-to-talk. Your
  choice is saved.
- 📊 **Dashboard** — real statistics from your own usage: total words,
  dictation count, streak days, total time and speaking speed (WPM), plus
  your current setup (model, engine, language, microphone).
- 🕘 **History** — every dictation is saved locally with its date and time.
  Search it, copy any entry with one click, edit it, delete it, or export
  the whole history to a `.txt` file.
- 🌐 **Bilingual interface** — Persian (right-to-left) and English
  (left-to-right), switchable in one click.
- 🔒 **Private by design** — recognition, language detection, history and
  settings all stay on your device. The app makes no network requests.
- ⚡ **Fast on CPU** — a 15-second Persian sentence transcribes in well under
  a second on a typical machine. No GPU required.

## Usage

1. Download `AhuraASR.exe` from Releases and run it. (Windows SmartScreen may
   warn because the file is not code-signed: choose **More info → Run
   anyway**.)
2. Put your cursor anywhere you can type.
3. Press your hotkey (default **F9** — change it to any key you like in
   Settings), speak, press it again — the text appears. Hold-to-talk mode
   is also available if you prefer holding the key while speaking.
4. Press **Esc** while recording to cancel.

Open the app window for the dashboard, history and settings: change the
hotkey, recording mode, recognition language and interface language there.
Settings and history are stored in `%APPDATA%\AhuraASR\`.

## Android

Ahura ASR is also a minimal offline voice keyboard for Android: install
`AhuraASR-android-v1.1.0.apk` from Releases, enable it in your keyboard
settings, switch to it anywhere, hold the mic button and speak Persian or
English — the text is typed where you are. It uses no battery at all while
another keyboard is selected, needs only the microphone permission, and
works fully offline. Source is in `android/`.

## Requirements

- Windows 10 or 11 (64-bit)
- A microphone
- ~42 MB of disk space. No internet connection needed, ever.

## How it works

| Part | Technology |
| --- | --- |
| Speech recognition | TinyASR engine (Rust) with the `en-fa` INT4 model |
| Language identification | Telegram's `tinylid` model (Persian vs. English) |
| Voice activity detection | Silero VAD |
| Interface | Native Win32, hand-drawn, no GUI framework, no WebView |
| Audio capture | Windows `waveIn`, resampled to 16 kHz mono |
| Language of the app | Rust, single static binary, models embedded |

The models are embedded into the executable at build time
(`include_bytes!`), which is why one file is all you need.

## Building from source

Install Rust (MSVC toolchain) and Visual Studio Build Tools, fetch the
models once with `scripts\download-models.ps1`, then:

```bat
set RUSTFLAGS=-C target-feature=+crt-static -L native=%CD%\implibs-msvc -l static=synchronization
cargo build --release --manifest-path app\Cargo.toml
```

The result is `app\target\release\AhuraASR.exe` — a single self-contained
file that only uses standard Windows system DLLs.
`implibs-msvc\synchronization.lib` is a small static implementation of
`WaitOnAddress` for Windows installs that lack that entry point.

Cross-compiling from Linux works too with
[`cargo-xwin`](https://github.com/rust-cross/cargo-xwin); see `BUILD.md`.

Repository layout:

```
app/            the application (UI, recording, hotkey, history)
app/models/     embedded models: en-fa.tzf, silero_vad.onnx, tinylid.bin
upstream/       the TinyASR engine
implibs-msvc/   static WaitOnAddress shim for older Windows installs
```

## Credits

- Speech engine and models: [TinyASR](https://github.com/dkaraush/tinyasr)
  by the Telegram team.
- Voice activity detection: [Silero VAD](https://github.com/snakers4/silero-vad).

## License

The Ahura ASR application code is open source. The bundled TinyASR engine is
licensed under Apache-2.0 (see `upstream/LICENSE`). Before redistributing
the model files commercially, please check the terms of the original model
release.

## Author & support

Created by **Ahura**.

- Telegram: https://t.me/AhuraWork
- Donate (Solana): `8Q27HUUFzQvcpLuYdssQYp594xsTTzr4u7qKFeUjeH5V`

If Ahura ASR saves you typing time, a star on GitHub and a share with
Persian-speaking friends mean a lot. ⭐
