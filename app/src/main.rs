//! TelASR — hold-to-talk offline dictation (Persian/English) using Telegram TinyASR.
//! Hold the big button, or hold F9 anywhere in Windows. Release: text is copied,
//! and (F9 mode) pasted into the app you were using.
#![windows_subsystem = "windows"]

use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

type Hwnd = *mut c_void;
type Hinstance = *mut c_void;
type WndProc = Option<unsafe extern "system" fn(Hwnd, u32, usize, isize) -> isize>;

const WM_DESTROY: u32 = 0x0002;
const WM_SIZE: u32 = 0x0005;
const WM_PAINT: u32 = 0x000F;
const WM_CLOSE: u32 = 0x0010;
const WM_TIMER: u32 = 0x0113;
const WM_COMMAND: u32 = 0x0111;
const WM_KEYDOWN: u32 = 0x0100;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_APP: u32 = 0x8000;
const WM_APP_STATUS: u32 = WM_APP + 1;
const WM_APP_RESULT: u32 = WM_APP + 2; // lParam: Box<String>, wParam: 1 = paste
const WM_APP_READY: u32 = WM_APP + 3;
const WM_APP_SETTINGS: u32 = WM_APP + 4;
const WM_PAINT_MSG: u32 = 0x000F;
const WM_ERASEBKGND: u32 = 0x0014;
const WM_DRAWITEM: u32 = 0x002B;
const WM_CTLCOLORSTATIC: u32 = 0x0138;
const WM_VSCROLL: u32 = 0x0115;
const WM_MOUSEWHEEL: u32 = 0x020A;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_CHAR: u32 = 0x0102;
const VK_F9: u32 = 0x78;
const VK_ESCAPE: u32 = 0x1B;
const VK_CONTROL: u32 = 0x11;
const VK_V: u32 = 0x56;

const ID_HOLD: usize = 101;
const ID_LANG: usize = 102;
const ID_COPY: usize = 103;
const ID_CLEAR: usize = 104;
const ID_HOTKEY: usize = 105;
const ID_MODE: usize = 106;

#[repr(C)]
struct Point { x: i32, y: i32 }
#[repr(C)]
#[derive(Clone, Copy)]
struct Rect { left: i32, top: i32, right: i32, bottom: i32 }
#[repr(C)]
struct Msg { hwnd: Hwnd, message: u32, w_param: usize, l_param: isize, time: u32, pt: Point }
#[repr(C)]
struct WndClassExW {
    cb_size: u32, style: u32, wnd_proc: WndProc, cls_extra: i32, wnd_extra: i32,
    instance: Hinstance, icon: *mut c_void, cursor: *mut c_void, background: *mut c_void,
    menu_name: *const u16, class_name: *const u16, icon_sm: *mut c_void,
}
#[repr(C)]
struct PaintStruct { hdc: *mut c_void, erase: i32, paint: Rect, restore: i32, inc_update: i32, reserved: [u8; 32] }
#[repr(C)]
struct WaveFormatEx {
    format_tag: u16, channels: u16, samples_per_sec: u32, avg_bytes_per_sec: u32,
    block_align: u16, bits_per_sample: u16, cb_size: u16,
}
#[repr(C)]
struct WaveHdr {
    data: *mut u8, buffer_length: u32, bytes_recorded: u32, user: usize,
    flags: u32, loops: u32, next: *mut WaveHdr, reserved: usize,
}
#[repr(C)]
struct WaveInCaps {
    manufacturer_id: u16, product_id: u16, driver_version: u32,
    product_name: [u16; 32], formats: u32, channels: u16, reserved: u16,
}
#[repr(C)]
struct BitmapInfoHeader { size: u32, width: i32, height: i32, planes: u16, bit_count: u16,
    compression: u32, size_image: u32, x_pels: i32, y_pels: i32, clr_used: u32, clr_important: u32 }
#[repr(C)]
struct BitmapInfo { header: BitmapInfoHeader, colors: [u32; 3] }
#[repr(C)]
struct OpenFileName {
    struct_size: u32, owner: Hwnd, instance: *mut c_void, filter: *const u16,
    custom_filter: *mut u16, max_custom_filter: u32, filter_index: u32,
    file: *mut u16, max_file: u32, file_title: *mut u16, max_file_title: u32,
    initial_dir: *const u16, title: *const u16, flags: u32,
    file_offset: u16, file_extension: u16, def_ext: *const u16, cust_data: isize,
    hook: *mut c_void, template_name: *const u16, reserved: *mut c_void,
    reserved2: u32, flags_ex: u32,
}
#[repr(C)]
struct ScrollInfo { cb_size: u32, mask: u32, min: i32, max: i32, page: u32, pos: i32, track_pos: i32 }
#[repr(C)]
struct DrawItem {
    ctl_type: u32, ctl_id: u32, item_id: u32, item_action: u32, item_state: u32,
    hwnd_item: Hwnd, hdc: *mut c_void, rc: Rect, item_data: usize,
}
#[repr(C)]
struct KbdLlHook { vk_code: u32, scan_code: u32, flags: u32, time: u32, extra: usize }
#[repr(C)]
struct KeybdInput { vk: u16, scan: u16, flags: u32, time: u32, extra: usize }
#[repr(C)]
struct Input { kind: u32, ki: KeybdInput, _pad: [u8; 8] }

#[link(name = "user32")]
extern "system" {
    fn RegisterClassExW(c: *const WndClassExW) -> u16;
    fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32,
        x: i32, y: i32, w: i32, h: i32, parent: Hwnd, menu: *mut c_void,
        inst: Hinstance, param: *mut c_void) -> Hwnd;
    fn DefWindowProcW(h: Hwnd, m: u32, w: usize, l: isize) -> isize;
    fn GetMessageW(m: *mut Msg, h: Hwnd, min: u32, max: u32) -> i32;
    fn TranslateMessage(m: *const Msg) -> i32;
    fn DispatchMessageW(m: *const Msg) -> isize;
    fn PostQuitMessage(code: i32);
    fn PostMessageW(h: Hwnd, m: u32, w: usize, l: isize) -> i32;
    fn ShowWindow(h: Hwnd, cmd: i32) -> i32;
    fn UpdateWindow(h: Hwnd) -> i32;
    fn SetWindowTextW(h: Hwnd, t: *const u16) -> i32;
    fn GetWindowTextLengthW(h: Hwnd) -> i32;
    fn GetWindowTextW(h: Hwnd, buf: *mut u16, max: i32) -> i32;
    fn SendMessageW(h: Hwnd, m: u32, w: usize, l: isize) -> isize;
    fn MoveWindow(h: Hwnd, x: i32, y: i32, w: i32, hgt: i32, repaint: i32) -> i32;
    fn GetClientRect(h: Hwnd, r: *mut Rect) -> i32;
    fn LoadCursorW(inst: Hinstance, name: *const u16) -> *mut c_void;
    fn SetCapture(h: Hwnd) -> Hwnd;
    fn ReleaseCapture() -> i32;
    fn SetWindowLongPtrW(h: Hwnd, idx: i32, v: isize) -> isize;
    fn CallWindowProcW(prev: WndProc, h: Hwnd, m: u32, w: usize, l: isize) -> isize;
    fn SetWindowsHookExW(id: i32, proc: unsafe extern "system" fn(i32, usize, isize) -> isize,
        inst: Hinstance, thread: u32) -> *mut c_void;
    fn CallNextHookEx(hook: *mut c_void, code: i32, w: usize, l: isize) -> isize;
    fn SetTimer(h: Hwnd, id: usize, ms: u32, proc: *mut c_void) -> usize;
    fn MessageBoxW(h: Hwnd, text: *const u16, caption: *const u16, kind: u32) -> i32;
    fn OpenClipboard(h: Hwnd) -> i32;
    fn EmptyClipboard() -> i32;
    fn SetClipboardData(fmt: u32, mem: *mut c_void) -> *mut c_void;
    fn CloseClipboard() -> i32;
    fn SendInput(n: u32, inputs: *const Input, size: i32) -> u32;
    fn GetSystemMetrics(idx: i32) -> i32;
    fn BeginPaint(h: Hwnd, ps: *mut PaintStruct) -> *mut c_void;
    fn EndPaint(h: Hwnd, ps: *const PaintStruct) -> i32;
    fn DrawTextW(hdc: *mut c_void, text: *const u16, len: i32, r: *mut Rect, fmt: u32) -> i32;
    fn SetForegroundWindow(h: Hwnd) -> i32;
    fn DestroyWindow(h: Hwnd) -> i32;
    fn GetDC(h: Hwnd) -> *mut c_void;
    fn ReleaseDC(h: Hwnd, hdc: *mut c_void) -> i32;
    fn FillRect(hdc: *mut c_void, r: *const Rect, brush: *mut c_void) -> i32;
    fn SetScrollInfo(h: Hwnd, bar: i32, info: *const ScrollInfo, redraw: i32) -> i32;
    fn InvalidateRect(h: Hwnd, r: *const Rect, erase: i32) -> i32;
    fn GetWindowLongPtrW(h: Hwnd, idx: i32) -> isize;
    fn CreateCompatibleDC(hdc: *mut c_void) -> *mut c_void;
    fn LoadIconW(inst: *mut c_void, name: *const u16) -> *mut c_void;
    fn CreateCompatibleBitmap(hdc: *mut c_void, w: i32, h: i32) -> *mut c_void;
    fn BitBlt(dst: *mut c_void, x: i32, y: i32, w: i32, h: i32, src: *mut c_void, sx: i32, sy: i32, rop: u32) -> i32;
    fn DeleteDC(hdc: *mut c_void) -> i32;
    fn Ellipse(hdc: *mut c_void, l: i32, t: i32, r: i32, b: i32) -> i32;
    fn SaveDC(hdc: *mut c_void) -> i32;
    fn RestoreDC(hdc: *mut c_void, saved: i32) -> i32;
    fn IntersectClipRect(hdc: *mut c_void, l: i32, t: i32, r: i32, b: i32) -> i32;
    fn CreateRoundRectRgn(l: i32, t: i32, r: i32, b: i32, w: i32, h: i32) -> *mut c_void;
    fn SelectClipRgn(hdc: *mut c_void, rgn: *mut c_void) -> i32;
    fn MoveToEx(hdc: *mut c_void, x: i32, y: i32, pt: *mut Point) -> i32;
    fn LineTo(hdc: *mut c_void, x: i32, y: i32) -> i32;
    fn CreateDIBSection(hdc: *mut c_void, info: *const BitmapInfo, usage: u32,
                        bits: *mut *mut c_void, section: *mut c_void, offset: u32) -> *mut c_void;
}
#[link(name = "kernel32")]
extern "system" { fn GetTickCount64() -> u64; }
#[link(name = "msimg32")]
extern "system" {
    fn AlphaBlend(dst: *mut c_void, x: i32, y: i32, w: i32, h: i32,
                  src: *mut c_void, sx: i32, sy: i32, sw: i32, sh: i32, blend: u32) -> i32;
}
#[link(name = "comdlg32")]
extern "system" {
    fn GetSaveFileNameW(ofn: *mut OpenFileName) -> i32;
}
#[link(name = "shell32")]
extern "system" {
    fn ShellExecuteW(hwnd: Hwnd, op: *const u16, file: *const u16, params: *const u16, dir: *const u16, show: i32) -> *mut c_void;
}
#[link(name = "gdi32")]
extern "system" {
    fn CreateSolidBrush(color: u32) -> *mut c_void;
    fn CreateFontW(h: i32, w: i32, esc: i32, orient: i32, weight: i32, italic: u32,
        underline: u32, strike: u32, charset: u32, out_prec: u32, clip_prec: u32,
        quality: u32, pitch_family: u32, face: *const u16) -> *mut c_void;
    fn SetTextColor(hdc: *mut c_void, color: u32) -> u32;
    fn SetBkMode(hdc: *mut c_void, mode: i32) -> i32;
    fn SelectObject(hdc: *mut c_void, obj: *mut c_void) -> *mut c_void;
    fn CreatePen(style: i32, width: i32, color: u32) -> *mut c_void;
    fn RoundRect(hdc: *mut c_void, l: i32, t: i32, r: i32, b: i32, w: i32, h: i32) -> i32;
    fn DeleteObject(obj: *mut c_void) -> i32;
    fn GetStockObject(idx: i32) -> *mut c_void;
}
#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(name: *const u16) -> Hinstance;
    fn GetProcAddress(module: Hinstance, name: *const u8) -> *mut c_void;
    fn GlobalAlloc(flags: u32, bytes: usize) -> *mut c_void;
    fn GlobalLock(mem: *mut c_void) -> *mut c_void;
    fn GlobalUnlock(mem: *mut c_void) -> i32;
    fn GlobalFree(mem: *mut c_void) -> *mut c_void;
    fn CreateMutexW(attrs: *mut c_void, owner: i32, name: *const u16) -> *mut c_void;
    fn GetLastError() -> u32;
}
#[link(name = "winmm")]
extern "system" {
    fn waveInOpen(handle: *mut *mut c_void, device: u32, fmt: *const WaveFormatEx,
        callback: usize, instance: usize, flags: u32) -> u32;
    fn waveInPrepareHeader(h: *mut c_void, hdr: *mut WaveHdr, size: u32) -> u32;
    fn waveInUnprepareHeader(h: *mut c_void, hdr: *mut WaveHdr, size: u32) -> u32;
    fn waveInAddBuffer(h: *mut c_void, hdr: *mut WaveHdr, size: u32) -> u32;
    fn waveInStart(h: *mut c_void) -> u32;
    fn waveInStop(h: *mut c_void) -> u32;
    fn waveInReset(h: *mut c_void) -> u32;
    fn waveInGetDevCapsW(id: usize, caps: *mut WaveInCaps, size: u32) -> u32;
    fn waveInClose(h: *mut c_void) -> u32;
}

fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }

#[derive(Default)]
struct Ui { main: usize, overlay: usize }
static UI: Mutex<Ui> = Mutex::new(Ui { main: 0, overlay: 0 });
static MODELS: OnceLock<Arc<tinyasr::Models>> = OnceLock::new();
static READY: AtomicBool = AtomicBool::new(false);
static RECORDING: AtomicBool = AtomicBool::new(false);
static BUSY: AtomicBool = AtomicBool::new(false);
static CANCEL: AtomicBool = AtomicBool::new(false);
static HOTKEY_MODE: AtomicBool = AtomicBool::new(false);
static ENGLISH: AtomicBool = AtomicBool::new(false);
static LATCHED: AtomicBool = AtomicBool::new(false);
static PRESS_START: Mutex<Option<Instant>> = Mutex::new(None);
static HOTKEY_VK: AtomicU32 = AtomicU32::new(VK_F9);
static MODE_TOGGLE: AtomicBool = AtomicBool::new(true);
static CAPTURING: AtomicBool = AtomicBool::new(false);
static HOTKEY_DOWN: AtomicBool = AtomicBool::new(false);
static LANG_MODE: AtomicU32 = AtomicU32::new(0); // 0 auto, 1 fa, 2 en
#[derive(Clone)]
struct Entry { date: String, dur_ms: u32, text: String }
static MESSAGES: Mutex<Vec<Entry>> = Mutex::new(Vec::new());
static UI_LANG: AtomicU32 = AtomicU32::new(0); // 0 fa, 1 en
static PAGE: AtomicU32 = AtomicU32::new(0); // 0 home, 1 history, 2 settings, 3 about
static SCROLL: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
static CONTENT_H: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
static MOUSE_X: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
static MOUSE_Y: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
static STATUS: Mutex<String> = Mutex::new(String::new());
static OVERLAY_MODE: AtomicU32 = AtomicU32::new(0); // 0 hidden, 1 recording, 2 transcribing
static LEVELS: Mutex<Vec<f32>> = Mutex::new(Vec::new());
static MIC_NAME: Mutex<String> = Mutex::new(String::new());
static SEARCH: Mutex<String> = Mutex::new(String::new());
static INPUT_MODE: AtomicU32 = AtomicU32::new(0); // 0 none, 1 search, 2 edit
static EDIT_IDX: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
static EDIT_TEXT: Mutex<String> = Mutex::new(String::new());
static PARTIAL: Mutex<String> = Mutex::new(String::new());
static PARTIAL_BUSY: AtomicBool = AtomicBool::new(false);
static REC_SHARED: Mutex<(Vec<i16>, u32, u16)> = Mutex::new((Vec::new(), 16000, 1));
fn tr<'a>(fa: &'a str, en: &'a str) -> &'a str {
    if UI_LANG.load(Ordering::SeqCst) == 1 { en } else { fa }
}
fn invalidate_main() {
    let main = UI.lock().unwrap().main;
    if main != 0 { unsafe { InvalidateRect(hwnd(main), std::ptr::null(), 0) }; }
}
static LEVEL: AtomicU32 = AtomicU32::new(0); // f32 bits, recent peak
static REC_START: Mutex<Option<Instant>> = Mutex::new(None);
static OVERLAY_TEXT: Mutex<String> = Mutex::new(String::new());
static OLD_HOLD_PROC: AtomicU32 = AtomicU32::new(0); // unused placeholder (proc kept below)
static mut OLD_HOLD: WndProc = None;

fn hwnd(v: usize) -> Hwnd { v as Hwnd }

fn post_status(text: String) {
    *STATUS.lock().unwrap() = text;
    invalidate_main();
}
fn set_overlay_mode(mode: u32) {
    OVERLAY_MODE.store(mode, Ordering::SeqCst);
    if mode == 1 { LEVELS.lock().unwrap().clear(); }
    let ov = UI.lock().unwrap().overlay;
    if ov != 0 {
        unsafe {
            if mode == 0 {
                ShowWindow(hwnd(ov), 0);
            } else {
                let sw = GetSystemMetrics(0);
                MoveWindow(hwnd(ov), (sw - 360) / 2, GetSystemMetrics(1) - 150, 360, 68, 0);
                ShowWindow(hwnd(ov), 4); // SW_SHOWNOACTIVATE
                InvalidateRect(hwnd(ov), std::ptr::null(), 0);
                UpdateWindow(hwnd(ov));
            }
        }
    }
    invalidate_main();
}

static MODEL_ASR: &[u8] = include_bytes!("../models/en-fa.tzf");
static MODEL_VAD: &[u8] = include_bytes!("../models/silero_vad.onnx");
static MODEL_LID: &[u8] = include_bytes!("../models/tinylid.bin");

fn model_paths() -> Option<(PathBuf, PathBuf)> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(d) = exe.parent() { dirs.push(d.to_path_buf()); }
    }
    if let Ok(cwd) = std::env::current_dir() { dirs.push(cwd); }
    for d in dirs {
        for name in ["en-fa.tzf", "fa.tzf", "model.tzf"] {
            let asr = d.join(name);
            let vad = d.join("silero_vad.onnx");
            if asr.exists() && vad.exists() { return Some((asr, vad)); }
        }
    }
    None
}

fn config_path() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    let dir = PathBuf::from(appdata).join("AhuraASR");
    let _ = std::fs::create_dir_all(&dir);
    Some(dir.join("config.txt"))
}
fn save_config() {
    if let Some(p) = config_path() {
        let txt = format!("vk={}\nmode={}\nlang={}\nui={}\n",
            HOTKEY_VK.load(Ordering::SeqCst),
            if MODE_TOGGLE.load(Ordering::SeqCst) { "toggle" } else { "hold" },
            LANG_MODE.load(Ordering::SeqCst), UI_LANG.load(Ordering::SeqCst));
        let _ = std::fs::write(p, txt);
    }
}
fn load_config() {
    if let Some(p) = config_path() {
        let txt = std::fs::read_to_string(&p).or_else(|_| {
            // migrate settings from the old TelASR folder
            let old = p.parent().and_then(|d| d.parent()).map(|d| d.join("TelASR").join("config.txt"));
            match old { Some(o) => std::fs::read_to_string(o), None => Err(std::io::Error::new(std::io::ErrorKind::NotFound, "none")) }
        });
        if let Ok(txt) = txt {
            for line in txt.lines() {
                let mut it = line.splitn(2, '=');
                match (it.next(), it.next()) {
                    (Some("vk"), Some(v)) => if let Ok(n) = v.trim().parse::<u32>() {
                        if n > 0 { HOTKEY_VK.store(n, Ordering::SeqCst); }
                    },
                    (Some("mode"), Some(v)) => MODE_TOGGLE.store(v.trim() != "hold", Ordering::SeqCst),
                    (Some("lang"), Some(v)) => if let Ok(n) = v.trim().parse::<u32>() {
                        LANG_MODE.store(n.min(2), Ordering::SeqCst);
                    },
                    (Some("ui"), Some(v)) => if let Ok(n) = v.trim().parse::<u32>() {
                        UI_LANG.store(n.min(1), Ordering::SeqCst);
                    },
                    _ => {}
                }
            }
        }
    }
}
fn key_name(vk: u32) -> String {
    match vk {
        0x70..=0x7B => format!("F{}", vk - 0x6F),
        0x41..=0x5A => ((vk as u8) as char).to_string(),
        0x30..=0x39 => ((vk as u8) as char).to_string(),
        0x20 => "Space".into(),
        0xA3 => "Ctrl راست".into(),
        0xA2 => "Ctrl چپ".into(),
        0xA5 => "Alt راست".into(),
        0xA4 => "Alt چپ".into(),
        0xA1 => "Shift راست".into(),
        0xA0 => "Shift چپ".into(),
        0x14 => "Caps Lock".into(),
        0x09 => "Tab".into(),
        0xC0 => "`".into(),
        _ => format!("کلید {vk}"),
    }
}
fn hold_default() -> &'static str {
    if MODE_TOGGLE.load(Ordering::SeqCst) {
        tr("کلیک کن و حرف بزن", "Click and speak")
    } else {
        tr("نگه دار و حرف بزن", "Hold and speak")
    }
}
fn refresh_labels() { invalidate_main(); }

fn load_models() {
    // model is embedded in the exe: one complete file, nothing beside it needed.
    // (external files, if present, are only a fallback)
    let embedded = tinyasr::Models::load(tinyasr::Files { asr: MODEL_ASR, vad: MODEL_VAD });
    match embedded.map_err(|e| e.to_string()).or_else(|_| {
        model_paths().ok_or_else(|| "embedded model failed".to_string())
            .and_then(|(a, v)| tinyasr::Models::load_file(&a, &v).map_err(|e| e.to_string()))
    }) {
        Ok(m) => {
            let mut m = m;
            {
                let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(4);
                m.set_threads(threads);
                let _ = MODELS.set(Arc::new(m));
                READY.store(true, Ordering::SeqCst);
                let main = UI.lock().unwrap().main;
                if main != 0 { unsafe { PostMessageW(hwnd(main), WM_APP_READY, 0, 0) }; }
            }
        }
        Err(e) => post_status(format!("خطا در بارگذاری مدل: {e}")),
    }
}
#[allow(dead_code)]
fn load_models_old() {
    match model_paths() {
        Some((asr, vad)) => match tinyasr::Models::load_file(&asr, &vad) {
            Ok(mut m) => {
                let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(4);
                m.set_threads(threads);
                let _ = MODELS.set(Arc::new(m));
                READY.store(true, Ordering::SeqCst);
                let main = UI.lock().unwrap().main;
                if main != 0 { unsafe { PostMessageW(hwnd(main), WM_APP_READY, 0, 0) }; }
            }
            Err(e) => post_status(format!("خطا در بارگذاری مدل: {e}")),
        },
        None => post_status("فایل مدل پیدا نشد: en-fa.tzf و silero_vad.onnx باید کنار برنامه باشند.".into()),
    }
}

// ---------- recording (winmm waveIn) ----------
struct Capture { samples: Vec<i16>, rate: u32, channels: u16 }

fn record_loop() -> Result<Capture, String> {
    let formats: [(u32, u16); 6] = [(16000, 1), (48000, 1), (44100, 1), (48000, 2), (44100, 2), (22050, 1)];
    let mut handle: *mut c_void = std::ptr::null_mut();
    let mut chosen = None;
    for (rate, ch) in formats {
        let fmt = WaveFormatEx {
            format_tag: 1, channels: ch, samples_per_sec: rate,
            avg_bytes_per_sec: rate * ch as u32 * 2, block_align: ch * 2,
            bits_per_sample: 16, cb_size: 0,
        };
        let r = unsafe { waveInOpen(&mut handle, u32::MAX, &fmt, 0, 0, 0) };
        if r == 0 { chosen = Some((rate, ch)); break; }
    }
    let (rate, channels) = chosen.ok_or("میکروفون باز نشد. دسترسی میکروفون ویندوز را بررسی کن.")?;
    { let mut sh = REC_SHARED.lock().unwrap(); sh.0.clear(); sh.1 = rate; sh.2 = channels; }

    const NBUF: usize = 8;
    let buf_bytes = (rate as usize / 4) * channels as usize * 2; // 0.25 s
    let mut buffers: Vec<Vec<u8>> = (0..NBUF).map(|_| vec![0u8; buf_bytes]).collect();
    let mut hdrs: Vec<WaveHdr> = Vec::new();
    for b in buffers.iter_mut() {
        hdrs.push(WaveHdr {
            data: b.as_mut_ptr(), buffer_length: buf_bytes as u32, bytes_recorded: 0,
            user: 0, flags: 0, loops: 0, next: std::ptr::null_mut(), reserved: 0,
        });
    }
    unsafe {
        for h in hdrs.iter_mut() {
            waveInPrepareHeader(handle, h, std::mem::size_of::<WaveHdr>() as u32);
            waveInAddBuffer(handle, h, std::mem::size_of::<WaveHdr>() as u32);
        }
        waveInStart(handle);
    }
    let mut samples: Vec<i16> = Vec::new();
    let mut collect = |hdrs: &mut Vec<WaveHdr>, samples: &mut Vec<i16>, readd: bool| {
        for h in hdrs.iter_mut() {
            if h.flags & 0x1 != 0 { // WHDR_DONE
                let n = (h.bytes_recorded as usize / 2).min(h.buffer_length as usize / 2);
                let src = unsafe { std::slice::from_raw_parts(h.data as *const i16, n) };
                let mut peak = 0f32;
                for &s in src { peak = peak.max((s as f32 / 32768.0).abs()); }
                LEVEL.store(peak.to_bits(), Ordering::Relaxed);
                samples.extend_from_slice(src);
                REC_SHARED.lock().unwrap().0.extend_from_slice(src);
                h.bytes_recorded = 0;
                if readd {
                    unsafe { waveInAddBuffer(handle, h, std::mem::size_of::<WaveHdr>() as u32) };
                }
            }
        }
    };
    while RECORDING.load(Ordering::SeqCst) {
        collect(&mut hdrs, &mut samples, true);
        std::thread::sleep(Duration::from_millis(10));
    }
    unsafe {
        waveInStop(handle);
        waveInReset(handle);
    }
    std::thread::sleep(Duration::from_millis(30));
    collect(&mut hdrs, &mut samples, false);
    unsafe {
        for h in hdrs.iter_mut() { waveInUnprepareHeader(handle, h, std::mem::size_of::<WaveHdr>() as u32); }
        waveInClose(handle);
    }
    Ok(Capture { samples, rate, channels })
}

fn to_16k_mono(cap: &Capture) -> Vec<f32> {
    let ch = cap.channels.max(1) as usize;
    let frames = cap.samples.len() / ch;
    let mut mono = Vec::with_capacity(frames);
    for i in 0..frames {
        let mut sum = 0f32;
        for c in 0..ch { sum += cap.samples[i * ch + c] as f32 / 32768.0; }
        mono.push(sum / ch as f32);
    }
    let mut out: Vec<f32> = if cap.rate == 16000 {
        mono
    } else {
        let ratio = cap.rate as f64 / 16000.0;
        let n = (mono.len() as f64 / ratio) as usize;
        (0..n).map(|i| {
            let pos = i as f64 * ratio;
            let j = pos.floor() as usize;
            let frac = (pos - j as f64) as f32;
            let a = mono.get(j).copied().unwrap_or(0.0);
            let b = mono.get(j + 1).copied().unwrap_or(a);
            a + (b - a) * frac
        }).collect()
    };
    // gentle gain for quiet mics
    let peak = out.iter().fold(0f32, |m, s| m.max(s.abs()));
    if peak > 0.02 && peak < 0.7 {
        let g = (0.85 / peak).min(3.0);
        for s in out.iter_mut() { *s = (*s * g).clamp(-1.0, 1.0); }
    }
    // silence padding helps VAD find sentence edges
    let mut padded = vec![0f32; 4800];
    padded.extend_from_slice(&out);
    padded.extend(std::iter::repeat(0f32).take(4800));
    padded
}

fn detect_lang(pcm: &[f32]) -> &'static str {
    // tinylid: hears only the speech, picks fa/en before recognition
    let Ok(mut lid) = tinyasr::lid::Model::from_bytes(MODEL_LID) else { return "fa" };
    if lid.set_vad(MODEL_VAD).is_err() { return "fa"; }
    match lid.detect(pcm, &["en", "fa"]) {
        Some((lang, _p)) if lang == "en" => "en",
        _ => "fa",
    }
}

fn transcribe(pcm: &[f32], lang: &str) -> Result<String, String> {
    let models = MODELS.get().ok_or("مدل هنوز آماده نیست.")?;
    let mut t = tinyasr::Transcription::new(models, lang, tinyasr::DEFAULT_BEAM)
        .map_err(|e| e.to_string())?;
    for chunk in pcm.chunks(16000) { t.push(chunk); }
    t.finish();
    let mut text = String::new();
    for piece in t.by_ref() {
        for w in piece {
            if !text.is_empty() && !w.join { text.push(' '); }
            text.push_str(&w.text);
        }
    }
    Ok(text.trim().to_string())
}

fn partial_loop() {
    // live partial transcription while recording
    while RECORDING.load(Ordering::SeqCst) {
        std::thread::sleep(Duration::from_millis(1100));
        if !RECORDING.load(Ordering::SeqCst) { break; }
        if PARTIAL_BUSY.swap(true, Ordering::SeqCst) { continue; }
        let cap = {
            let sh = REC_SHARED.lock().unwrap();
            let max_len = sh.1 as usize * sh.2 as usize * 25; // last 25 s
            let start = sh.0.len().saturating_sub(max_len);
            Capture { samples: sh.0[start..].to_vec(), rate: sh.1, channels: sh.2 }
        };
        if cap.samples.len() > cap.rate as usize {
            let pcm = to_16k_mono(&cap);
            let lang = match LANG_MODE.load(Ordering::SeqCst) {
                1 => "fa", 2 => "en", _ => detect_lang(&pcm),
            };
            if let Ok(text) = transcribe(&pcm, lang) {
                if RECORDING.load(Ordering::SeqCst) && !text.is_empty() {
                    *PARTIAL.lock().unwrap() = text;
                    let ov = UI.lock().unwrap().overlay;
                    if ov != 0 { unsafe { InvalidateRect(hwnd(ov), std::ptr::null(), 0) }; }
                }
            }
        }
        PARTIAL_BUSY.store(false, Ordering::SeqCst);
    }
}

fn start_recording(hotkey: bool) {
    if !READY.load(Ordering::SeqCst) {
        post_status("مدل در حال بارگذاری است، چند لحظه صبر کن…".into());
        return;
    }
    if RECORDING.load(Ordering::SeqCst) || BUSY.load(Ordering::SeqCst) { return; }
    CANCEL.store(false, Ordering::SeqCst);
    HOTKEY_MODE.store(hotkey, Ordering::SeqCst);
    RECORDING.store(true, Ordering::SeqCst);
    *REC_START.lock().unwrap() = Some(Instant::now());
    post_status("🎙 در حال ضبط… رها کن تا متن ساخته شود (Esc = لغو)".into());
    set_overlay_mode(1);
    *PARTIAL.lock().unwrap() = String::new();
    std::thread::spawn(partial_loop);
    std::thread::spawn(|| {
        let cap = record_loop();
        let cancelled = CANCEL.load(Ordering::SeqCst);
        if cancelled {
            post_status("ضبط لغو شد.".into());
            set_overlay_mode(0);
            return;
        }
        match cap {
            Ok(cap) if cap.samples.len() > cap.rate as usize / 5 => {
                BUSY.store(true, Ordering::SeqCst);
                post_status("⏳ در حال تبدیل صدا به متن…".into());
                set_overlay_mode(2);
                let pcm = to_16k_mono(&cap);
                let lang = match LANG_MODE.load(Ordering::SeqCst) {
                    1 => "fa",
                    2 => "en",
                    _ => detect_lang(&pcm),
                };
                let result = transcribe(&pcm, lang);
                BUSY.store(false, Ordering::SeqCst);
                let main = UI.lock().unwrap().main;
                match result {
                    Ok(text) if !text.is_empty() => {
                        let paste = if HOTKEY_MODE.load(Ordering::SeqCst) { 1 } else { 0 };
                        unsafe {
                            PostMessageW(hwnd(main), WM_APP_RESULT, paste,
                                Box::into_raw(Box::new((text, (pcm.len() / 16) as u32))) as isize)
                        };
                    }
                    Ok(_) => { post_status("صدایی تشخیص داده نشد؛ نزدیک‌تر به میکروفون حرف بزن.".into()); set_overlay_mode(0); }
                    Err(e) => { post_status(format!("خطا: {e}")); set_overlay_mode(0); }
                }
            }
            Ok(_) => { post_status("ضبط خیلی کوتاه بود.".into()); set_overlay_mode(0); }
            Err(e) => { post_status(e); set_overlay_mode(0); }
        }
    });
}

fn set_hold_text(t: &str) { post_status(t.to_string()); }

/// Press (button or hotkey). Toggle mode: press starts, next press stops.
/// Hold mode: press starts, release stops.
fn press(hotkey: bool) {
    if CAPTURING.load(Ordering::SeqCst) { return; }
    if RECORDING.load(Ordering::SeqCst) {
        if MODE_TOGGLE.load(Ordering::SeqCst) { stop_recording(); }
        return;
    }
    start_recording(hotkey);
}
fn release() {
    if RECORDING.load(Ordering::SeqCst) && !MODE_TOGGLE.load(Ordering::SeqCst) {
        stop_recording();
    }
}

fn stop_recording() {
    if RECORDING.swap(false, Ordering::SeqCst) {
        *REC_START.lock().unwrap() = None;
    }
}

fn set_clipboard(text: &str) {
    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 { return; }
        EmptyClipboard();
        let w = wide(text);
        let bytes = w.len() * 2;
        let mem = GlobalAlloc(0x0002, bytes); // GMEM_MOVEABLE
        if !mem.is_null() {
            let dst = GlobalLock(mem) as *mut u16;
            if !dst.is_null() {
                std::ptr::copy_nonoverlapping(w.as_ptr(), dst, w.len());
                GlobalUnlock(mem);
                if SetClipboardData(13, mem).is_null() { GlobalFree(mem); } // CF_UNICODETEXT
            } else { GlobalFree(mem); }
        }
        CloseClipboard();
    }
}

fn paste_ctrl_v() {
    let mk = |vk: u16, up: bool| Input {
        kind: 1,
        ki: KeybdInput { vk, scan: 0, flags: if up { 0x0002 } else { 0 }, time: 0, extra: 0 },
        _pad: [0; 8],
    };
    let inputs = [mk(VK_CONTROL as u16, false), mk(VK_V as u16, false),
                  mk(VK_V as u16, true), mk(VK_CONTROL as u16, true)];
    unsafe { SendInput(4, inputs.as_ptr(), std::mem::size_of::<Input>() as i32) };
}

fn get_text(h: usize) -> String {
    unsafe {
        let len = GetWindowTextLengthW(hwnd(h));
        if len <= 0 { return String::new(); }
        let mut buf = vec![0u16; len as usize + 1];
        let n = GetWindowTextW(hwnd(h), buf.as_mut_ptr(), len + 1);
        String::from_utf16_lossy(&buf[..n.max(0) as usize])
    }
}
fn set_text(h: usize, s: &str) { unsafe { SetWindowTextW(hwnd(h), wide(s).as_ptr()) }; }

unsafe extern "system" fn hold_proc(h: Hwnd, m: u32, w: usize, l: isize) -> isize {
    match m {
        WM_LBUTTONDOWN => { SetCapture(h); press(false); 0 }
        WM_LBUTTONUP => { ReleaseCapture(); release(); 0 }
        _ => CallWindowProcW(OLD_HOLD, h, m, w, l),
    }
}

unsafe extern "system" fn hook_proc(code: i32, w: usize, l: isize) -> isize {
    if code >= 0 {
        let kb = &*(l as *const KbdLlHook);
        let down = w == 0x0100 || w == 0x0104; // WM_KEYDOWN / WM_SYSKEYDOWN
        let up = w == 0x0101 || w == 0x0105;
        // capturing a new hotkey from settings
        if CAPTURING.load(Ordering::SeqCst) {
            if down {
                if kb.vk_code != VK_ESCAPE {
                    HOTKEY_VK.store(kb.vk_code, Ordering::SeqCst);
                    save_config();
                }
                CAPTURING.store(false, Ordering::SeqCst);
                let main = UI.lock().unwrap().main;
                if main != 0 { PostMessageW(hwnd(main), WM_APP_SETTINGS, 0, 0); }
            }
            return 1;
        }
        if kb.vk_code == HOTKEY_VK.load(Ordering::SeqCst) {
            if down && !HOTKEY_DOWN.swap(true, Ordering::SeqCst) { press(true); }
            if up { HOTKEY_DOWN.store(false, Ordering::SeqCst); release(); }
            return 1; // swallow the hotkey
        }
        if kb.vk_code == VK_ESCAPE && down && RECORDING.load(Ordering::SeqCst) {
            CANCEL.store(true, Ordering::SeqCst);
            stop_recording();
            return 1;
        }
    }
    CallNextHookEx(std::ptr::null_mut(), code, w, l)
}

// ---------- dashboard UI ----------
const fn rgb(r: u32, g: u32, b: u32) -> u32 { (b << 16) | (g << 8) | r }
const C_BG: u32 = rgb(0x04, 0x10, 0x1F);
const C_SIDEBAR: u32 = rgb(0x03, 0x20, 0x3D); // Egyptian Blue
const C_CARD: u32 = rgb(0x0A, 0x27, 0x48);
const C_CARD2: u32 = rgb(0x0E, 0x32, 0x57);
const C_BORDER: u32 = rgb(0x1D, 0x4A, 0x73);
const C_ACCENT: u32 = rgb(0x63, 0x9C, 0xC5); // Stone Blue
const C_ACCENT_DIM: u32 = rgb(0x2E, 0x5F, 0x86);
const C_TEXT: u32 = rgb(0xEA, 0xF2, 0xF8);
const C_MUTED: u32 = rgb(0x9F, 0xB8, 0xCC);
const C_RED: u32 = rgb(0xE5, 0x48, 0x4D);
const C_GOLD: u32 = rgb(0xD9, 0xA8, 0x41);
const C_GLOW: u32 = rgb(0x8F, 0xC8, 0xE8);
fn shade(c: u32, f: f32) -> u32 {
    let r = ((c & 0xFF) as f32 * f).min(255.0) as u32;
    let g = (((c >> 8) & 0xFF) as f32 * f).min(255.0) as u32;
    let b = (((c >> 16) & 0xFF) as f32 * f).min(255.0) as u32;
    (b << 16) | (g << 8) | r
}
fn mix(a: u32, b: u32, t: f32) -> u32 {
    let ch = |sh: u32| {
        let x = ((a >> sh) & 0xFF) as f32;
        let y = ((b >> sh) & 0xFF) as f32;
        (x + (y - x) * t) as u32
    };
    (ch(16) << 16) | (ch(8) << 8) | ch(0)
}
fn phase() -> f32 { (unsafe { GetTickCount64() }) as f32 / 1000.0 }

static F_TITLE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static F_BIG: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static F_MED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static F_NORMAL: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static F_SMALL: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static F_TINY: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static F_HERO: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static REC_PRESSED: AtomicBool = AtomicBool::new(false);

fn fa_ui() -> bool { UI_LANG.load(Ordering::SeqCst) == 0 }

#[derive(Clone, Copy, PartialEq)]
enum Act { Nav(u32), Record, LangCycle, ModeToggle, HotkeyCap, UiLang,
           CopyEntry(usize), DelEntry(usize), EditEntry(usize), ClearHistory,
           OpenTelegram, CopySolana, ViewAll, SearchBox, ExportHistory, EditSave, EditCancel }
#[derive(Clone, Copy)]
struct Hit { r: Rect, act: Act }
fn hit_at(hits: &[Hit], x: i32, y: i32) -> Option<Act> {
    hits.iter().rev().find(|h| x >= h.r.left && x < h.r.right && y >= h.r.top && y < h.r.bottom)
        .map(|h| h.act)
}
fn hovered(r: &Rect) -> bool {
    let (x, y) = (MOUSE_X.load(Ordering::Relaxed), MOUSE_Y.load(Ordering::Relaxed));
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

unsafe fn rr(hdc: *mut c_void, r: &Rect, radius: i32, fill: u32, border: Option<u32>) {
    // soft shadow for larger cards
    if radius >= 14 && r.bottom - r.top > 44 {
        let sh = Rect { left: r.left + 2, top: r.top + 5, right: r.right + 2, bottom: r.bottom + 5 };
        let brush = CreateSolidBrush(rgb(0x01, 0x05, 0x0C));
        let pen = CreatePen(0, 1, rgb(0x01, 0x05, 0x0C));
        SelectObject(hdc, brush);
        SelectObject(hdc, pen);
        RoundRect(hdc, sh.left, sh.top, sh.right, sh.bottom, radius, radius);
        DeleteObject(brush);
        DeleteObject(pen);
    }
    // vertical gradient clipped to the rounded shape
    SaveDC(hdc);
    let rgn = CreateRoundRectRgn(r.left, r.top, r.right + 1, r.bottom + 1, radius, radius);
    SelectClipRgn(hdc, rgn);
    DeleteObject(rgn);
    let bands = 28;
    let top_c = shade(fill, 1.45);
    let bot_c = shade(fill, 0.72);
    for i in 0..bands {
        let t = i as f32 / bands as f32;
        let band = Rect {
            left: r.left - 1, right: r.right + 1,
            top: r.top + (r.bottom - r.top) * i / bands,
            bottom: r.top + (r.bottom - r.top) * (i + 1) / bands + 1,
        };
        fill_rect(hdc, &band, mix(top_c, bot_c, t));
    }
    // glass highlight along the top
    fill_rect(hdc, &Rect { left: r.left + radius / 2, top: r.top + 1,
                           right: r.right - radius / 2, bottom: r.top + 2 },
              mix(fill, C_GLOW, 0.35));
    RestoreDC(hdc, -1);
    if let Some(bc) = border {
        let brush = GetStockObject(5); // HOLLOW_BRUSH
        let pen = CreatePen(0, 1, bc);
        SelectObject(hdc, brush);
        SelectObject(hdc, pen);
        RoundRect(hdc, r.left, r.top, r.right, r.bottom, radius, radius);
        DeleteObject(pen);
    }
}
unsafe fn wave_lines(hdc: *mut c_void, r: &Rect, base_y: i32, amp: f32, color: u32, t: f32) {
    for k in 0..3 {
        let pen = CreatePen(0, 1, shade(color, 0.55 + k as f32 * 0.3));
        SelectObject(hdc, pen);
        let mut first = true;
        let mut x = r.left;
        while x <= r.right {
            let p = (x - r.left) as f32 / (r.right - r.left).max(1) as f32;
            let y = base_y + k * 9
                + ((p * 9.0 + t * 1.4 + k as f32 * 1.3).sin() * amp
                   + (p * 23.0 - t * 0.9).sin() * amp * 0.35) as i32;
            if first { MoveToEx(hdc, x, y, std::ptr::null_mut()); first = false; }
            else { LineTo(hdc, x, y); }
            x += 7;
        }
        DeleteObject(pen);
    }
}
unsafe fn fill_rect(hdc: *mut c_void, r: &Rect, color: u32) {
    let brush = CreateSolidBrush(color);
    FillRect(hdc, r, brush);
    DeleteObject(brush);
}
// flags: DT_LEFT 0, DT_CENTER 1, DT_RIGHT 2, DT_VCENTER 4, DT_WORDBREAK 0x10,
// DT_SINGLELINE 0x20, DT_RTLREADING 0x20000, DT_END_ELLIPSIS 0x8000
unsafe fn txt(hdc: *mut c_void, s: &str, r: &Rect, font: usize, color: u32, flags: u32) {
    if font != 0 { SelectObject(hdc, font as *mut c_void); }
    SetBkMode(hdc, 1);
    SetTextColor(hdc, color);
    let mut rr2 = *r;
    DrawTextW(hdc, wide(s).as_ptr(), -1, &mut rr2, flags);
}
unsafe fn measure_h(hdc: *mut c_void, s: &str, width: i32, font: usize) -> i32 {
    if font != 0 { SelectObject(hdc, font as *mut c_void); }
    let mut r = Rect { left: 0, top: 0, right: width, bottom: 0 };
    DrawTextW(hdc, wide(s).as_ptr(), -1, &mut r, 0x400 | 0x10 | 0x20000);
    (r.bottom - r.top).max(24)
}
fn align_start() -> u32 { if fa_ui() { 0x2 | 0x20000 } else { 0x0 } }
fn align_end() -> u32 { if fa_ui() { 0x0 } else { 0x2 } }

static LOGO_BGRA: &[u8] = include_bytes!("../logo.bgra"); // 192x192 premultiplied BGRA
unsafe fn draw_logo(hdc: *mut c_void, x: i32, y: i32, size: i32) {
    let info = BitmapInfo {
        header: BitmapInfoHeader { size: 40, width: 192, height: -192, planes: 1,
            bit_count: 32, compression: 0, size_image: 0, x_pels: 0, y_pels: 0,
            clr_used: 0, clr_important: 0 },
        colors: [0; 3],
    };
    let mut bits: *mut c_void = std::ptr::null_mut();
    let bmp = CreateDIBSection(hdc, &info, 0, &mut bits, std::ptr::null_mut(), 0);
    if bmp.is_null() || bits.is_null() { return; }
    std::ptr::copy_nonoverlapping(LOGO_BGRA.as_ptr(), bits as *mut u8, LOGO_BGRA.len());
    let mem = CreateCompatibleDC(hdc);
    SelectObject(mem, bmp);
    // BLENDFUNCTION: AC_SRC_OVER, 0, 255, AC_SRC_ALPHA
    AlphaBlend(hdc, x, y, size, size, mem, 0, 0, 192, 192, 0x01FF0000);
    DeleteObject(bmp);
    DeleteDC(mem);
}

// ---------- history persistence ----------
fn history_path() -> Option<PathBuf> {
    config_path().and_then(|p| p.parent().map(|d| d.join("history.txt")))
}
fn save_history() {
    if let Some(p) = history_path() {
        let msgs = MESSAGES.lock().unwrap();
        let mut out = String::new();
        for e in msgs.iter() {
            out.push_str(&format!("{}\t{}\t{}\n", e.date, e.dur_ms,
                e.text.replace('\\', "\\\\").replace('\n', "\\n").replace('\t', " ")));
        }
        let _ = std::fs::write(p, out);
    }
}
fn load_history() {
    if let Some(p) = history_path() {
        if let Ok(content) = std::fs::read_to_string(p) {
            let mut msgs = MESSAGES.lock().unwrap();
            for line in content.lines() {
                let mut it = line.splitn(3, '\t');
                if let (Some(date), Some(dur), Some(text)) = (it.next(), it.next(), it.next()) {
                    msgs.push(Entry {
                        date: date.to_string(),
                        dur_ms: dur.parse().unwrap_or(0),
                        text: text.replace("\\n", "\n").replace("\\\\", "\\"),
                    });
                }
            }
        }
    }
}
fn now_stamp() -> String {
    #[repr(C)]
    struct SysTime { year: u16, month: u16, dow: u16, day: u16, hour: u16, min: u16, sec: u16, ms: u16 }
    extern "system" { fn GetLocalTime(t: *mut SysTime); }
    let mut t = SysTime { year: 0, month: 0, dow: 0, day: 0, hour: 0, min: 0, sec: 0, ms: 0 };
    unsafe { GetLocalTime(&mut t) };
    format!("{:04}-{:02}-{:02} {:02}:{:02}", t.year, t.month, t.day, t.hour, t.min)
}
fn mic_name() -> String {
    unsafe {
        let mut caps: WaveInCaps = std::mem::zeroed();
        if waveInGetDevCapsW(usize::MAX, &mut caps, std::mem::size_of::<WaveInCaps>() as u32) == 0 {
            let name: Vec<u16> = caps.product_name.iter().take_while(|&&c| c != 0).copied().collect();
            let s = String::from_utf16_lossy(&name);
            if !s.trim().is_empty() { return s; }
        }
    }
    tr("میکروفون پیش‌فرض", "Default microphone").to_string()
}
fn fmt_num(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 { out.push(','); }
        out.push(c);
    }
    out
}

fn days_from_civil(y: i32, m: u32, d: u32) -> i32 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = ((m + 9) % 12) as i32;
    let doy = (153 * mp + 2) / 5 + d as i32 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe
}
fn streak_days(msgs: &[Entry]) -> i32 {
    let mut days: Vec<i32> = msgs.iter().filter_map(|e| {
        let d = e.date.get(..10)?;
        let y: i32 = d.get(..4)?.parse().ok()?;
        let m: u32 = d.get(5..7)?.parse().ok()?;
        let dd: u32 = d.get(8..10)?.parse().ok()?;
        Some(days_from_civil(y, m, dd))
    }).collect();
    days.sort_unstable();
    days.dedup();
    if days.is_empty() { return 0; }
    let today_s = now_stamp();
    let today = days_from_civil(
        today_s[..4].parse().unwrap_or(2026),
        today_s[5..7].parse().unwrap_or(1),
        today_s[8..10].parse().unwrap_or(1));
    let mut cur = *days.last().unwrap();
    if today - cur > 1 { return 0; }
    let mut streak = 0;
    for &d in days.iter().rev() {
        if d == cur { streak += 1; cur -= 1; } else { break; }
    }
    streak
}

unsafe fn render(hdc: *mut c_void, w: i32, h: i32, draw: bool) -> Vec<Hit> {
    let mut hits: Vec<Hit> = Vec::new();
    let fa = fa_ui();
    let page = PAGE.load(Ordering::SeqCst);
    let side_w = 232;
    let (side_x, cont_x, cont_w) = if fa { (w - side_w, 0, w - side_w) } else { (0, side_w, w - side_w) };
    if draw {
        // deep gradient background with a subtle starfield texture
        let bands = 40;
        for i in 0..bands {
            let t = i as f32 / bands as f32;
            let band = Rect { left: 0, right: w, top: h * i / bands, bottom: h * (i + 1) / bands + 1 };
            fill_rect(hdc, &band, mix(rgb(0x07, 0x1B, 0x33), rgb(0x02, 0x08, 0x14), t));
        }
        let t = phase();
        for i in 0..110 {
            let seed = (i as u32).wrapping_mul(2654435761);
            let dx = (seed % (w.max(1) as u32)) as i32;
            let dy = ((seed >> 11) % (h.max(1) as u32)) as i32;
            let tw = 0.5 + 0.5 * (t * 0.9 + i as f32 * 1.7).sin();
            let c = mix(C_BG, C_GLOW, 0.10 + tw * 0.22);
            fill_rect(hdc, &Rect { left: dx, top: dy, right: dx + 2, bottom: dy + 2 }, c);
        }
        // sidebar glass panel
        let side_r = Rect { left: side_x + 10, top: 10, right: side_x + side_w - 10, bottom: h - 10 };
        rr(hdc, &side_r, 24, C_SIDEBAR, Some(C_BORDER));
        wave_lines(hdc, &Rect { left: side_r.left + 8, top: 0, right: side_r.right - 8, bottom: 0 },
                   h - 150, 7.0, C_ACCENT_DIM, t);
    }
    // sidebar
    let sx = side_x + 28;
    let sw = side_w - 56;
    if draw {
        let logo_x = if fa { sx + sw - 52 } else { sx };
        let glow = 0.5 + 0.5 * (phase() * 2.0).sin();
        let pen = CreatePen(0, 2, mix(C_GOLD, C_GLOW, glow * 0.35));
        SelectObject(hdc, GetStockObject(5));
        SelectObject(hdc, pen);
        Ellipse(hdc, logo_x - 4, 12, logo_x + 56, 72);
        DeleteObject(pen);
        draw_logo(hdc, logo_x, 16, 52);
        let name_r = if fa {
            Rect { left: sx, top: 20, right: sx + sw - 62, bottom: 50 }
        } else {
            Rect { left: sx + 62, top: 20, right: sx + sw, bottom: 50 }
        };
        txt(hdc, "Ahura ASR", &name_r,
            F_MED.load(Ordering::Relaxed), C_TEXT, if fa { 0x2 | 0x20 } else { 0x20 });
        let sub_r = if fa {
            Rect { left: sx, top: 48, right: sx + sw - 62, bottom: 72 }
        } else {
            Rect { left: sx + 62, top: 48, right: sx + sw, bottom: 72 }
        };
        txt(hdc, tr("تبدیل صدا به متن آفلاین", "Offline voice to text"), &sub_r,
            F_TINY.load(Ordering::Relaxed), C_MUTED, if fa { 0x2 | 0x20000 | 0x20 } else { 0x20 });
    }
    let nav: [(&str, &str); 4] = [
        ("⌂  خانه", "⌂  Home"),
        ("🕘  تاریخچه", "🕘  History"),
        ("⚙  تنظیمات", "⚙  Settings"),
        ("ℹ  درباره", "ℹ  About"),
    ];
    for (i, (fa_l, en_l)) in nav.iter().enumerate() {
        let r = Rect { left: sx, top: 100 + i as i32 * 54, right: sx + sw, bottom: 100 + i as i32 * 54 + 46 };
        let active = page == i as u32;
        if draw {
            if active || hovered(&r) {
                rr(hdc, &r, 14, if active { C_ACCENT_DIM } else { C_CARD },
                   if active { Some(C_ACCENT) } else { None });
                let bar_x = if fa { r.right - 4 } else { r.left };
                fill_rect(hdc, &Rect { left: bar_x, top: r.top + 8, right: bar_x + 4, bottom: r.bottom - 8 }, C_ACCENT);
            }
            txt(hdc, if fa { fa_l } else { en_l },
                &Rect { left: r.left + 16, top: r.top, right: r.right - 16, bottom: r.bottom },
                F_NORMAL.load(Ordering::Relaxed),
                if active { C_TEXT } else { C_MUTED },
                (if fa { 0x2 | 0x20000 } else { 0 }) | 0x4 | 0x20);
        }
        hits.push(Hit { r, act: Act::Nav(i as u32) });
    }
    // sidebar bottom: hotkey hint + UI language toggle
    let hint = format!("{} {}", key_name(HOTKEY_VK.load(Ordering::SeqCst)),
        tr("را بزن و حرف بزن", "to dictate"));
    if draw {
        txt(hdc, &hint, &Rect { left: sx, top: h - 118, right: sx + sw, bottom: h - 92 },
            F_TINY.load(Ordering::Relaxed), C_MUTED, (if fa { 0x2 | 0x20000 } else { 0 }) | 0x20);
    }
    let lang_r = Rect { left: sx, top: h - 88, right: sx + sw, bottom: h - 44 };
    if draw {
        rr(hdc, &lang_r, 14, C_CARD, Some(C_BORDER));
        txt(hdc, if fa { "🌐  English" } else { "🌐  فارسی" }, &lang_r,
            F_NORMAL.load(Ordering::Relaxed), C_ACCENT, 0x1 | 0x4 | 0x20);
    }
    hits.push(Hit { r: lang_r, act: Act::UiLang });
    if draw {
        txt(hdc, "v3.0", &Rect { left: sx, top: h - 38, right: sx + sw, bottom: h - 14 },
            F_TINY.load(Ordering::Relaxed), C_MUTED, (if fa { 0x2 } else { 0 }) | 0x20);
    }

    // content (scrolled, clipped)
    let pad = 28;
    let cx = cont_x + pad;
    let cw = cont_w - pad * 2;
    let scroll = SCROLL.load(Ordering::SeqCst);
    if draw {
        SaveDC(hdc);
        IntersectClipRect(hdc, cont_x, 0, cont_x + cont_w, h);
    }
    let mut y = 26 - scroll;
    let msgs: Vec<Entry> = MESSAGES.lock().unwrap().clone();

    // title row + record button (home/history/settings) 
    let titles = [tr("داشبورد", "Dashboard"), tr("تاریخچه", "History"),
                  tr("تنظیمات", "Settings"), "About"];
    if draw {
        txt(hdc, titles[page as usize],
            &Rect { left: cx, top: y, right: cx + cw, bottom: y + 44 },
            F_TITLE.load(Ordering::Relaxed), C_TEXT, align_start() | 0x20);
    }
    y += 58;
    let status = STATUS.lock().unwrap().clone();
    if draw && !status.is_empty() {
        txt(hdc, &status, &Rect { left: cx, top: y, right: cx + cw, bottom: y + 26 },
            F_SMALL.load(Ordering::Relaxed), C_MUTED, align_start() | 0x20 | 0x8000);
    }
    y += 34;

    match page {
        0 => { y = render_home(hdc, draw, cx, cw, y, &msgs, &mut hits); }
        1 => { y = render_history(hdc, draw, cx, cw, y, &msgs, &mut hits); }
        2 => { y = render_settings(hdc, draw, cx, cw, y, &mut hits); }
        _ => { y = render_about(hdc, draw, cx, cw, y, &mut hits); }
    }
    CONTENT_H.store(y + scroll + 30, Ordering::SeqCst);
    if draw {
        RestoreDC(hdc, -1);
        // scrollbar thumb
        let content_h = CONTENT_H.load(Ordering::SeqCst);
        if content_h > h {
            let thumb_h = (h * h / content_h).max(40);
            let thumb_y = (h - thumb_h) * scroll / (content_h - h).max(1);
            let bar_x = if fa { cont_x + 4 } else { cont_x + cont_w - 10 };
            rr(hdc, &Rect { left: bar_x, top: thumb_y, right: bar_x + 6, bottom: thumb_y + thumb_h },
               6, C_ACCENT_DIM, None);
        }
    }
    // edit modal
    if EDIT_IDX.load(Ordering::SeqCst) >= 0 {
        let mw = 640.min(w - 80);
        let mh = 320;
        let mx = (w - mw) / 2;
        let my = (h - mh) / 2;
        if draw {
            fill_rect(hdc, &Rect { left: 0, top: 0, right: w, bottom: h }, rgb(0x02, 0x08, 0x14));
            let card = Rect { left: mx, top: my, right: mx + mw, bottom: my + mh };
            rr(hdc, &card, 22, C_CARD, Some(C_ACCENT));
            txt(hdc, tr("ویرایش متن", "Edit text"),
                &Rect { left: mx + 24, top: my + 16, right: mx + mw - 24, bottom: my + 50 },
                F_MED.load(Ordering::Relaxed), C_TEXT, align_start() | 0x20);
            let box_r = Rect { left: mx + 24, top: my + 60, right: mx + mw - 24, bottom: my + mh - 84 };
            rr(hdc, &box_r, 14, C_BG, Some(C_BORDER));
            let edit_text = EDIT_TEXT.lock().unwrap().clone();
            txt(hdc, &format!("{edit_text}▌"),
                &Rect { left: box_r.left + 16, top: box_r.top + 12, right: box_r.right - 16, bottom: box_r.bottom - 12 },
                F_NORMAL.load(Ordering::Relaxed), C_TEXT,
                0x10 | if fa { 0x2 | 0x20000 } else { 0 });
            txt(hdc, tr("Enter = ذخیره   Esc = انصراف", "Enter = save   Esc = cancel"),
                &Rect { left: mx + 24, top: my + mh - 44, right: mx + mw - 24, bottom: my + mh - 16 },
                F_TINY.load(Ordering::Relaxed), C_MUTED, align_start() | 0x20);
        }
        let save_r = Rect { left: if fa { mx + 24 } else { mx + mw - 164 },
                            top: my + mh - 72, right: if fa { mx + 164 } else { mx + mw - 24 },
                            bottom: my + mh - 24 };
        let cancel_r = Rect { left: if fa { mx + 176 } else { mx + mw - 316 },
                              top: my + mh - 72, right: if fa { mx + 316 } else { mx + mw - 176 },
                              bottom: my + mh - 24 };
        if draw {
            rr(hdc, &save_r, 14, C_ACCENT_DIM, Some(C_ACCENT));
            txt(hdc, tr("ذخیره", "Save"), &save_r, F_NORMAL.load(Ordering::Relaxed), C_TEXT, 0x1 | 0x4 | 0x20);
            rr(hdc, &cancel_r, 14, C_CARD2, Some(C_BORDER));
            txt(hdc, tr("انصراف", "Cancel"), &cancel_r, F_NORMAL.load(Ordering::Relaxed), C_MUTED, 0x1 | 0x4 | 0x20);
        }
        hits.push(Hit { r: save_r, act: Act::EditSave });
        hits.push(Hit { r: cancel_r, act: Act::EditCancel });
    }
    hits
}

unsafe fn entry_row(hdc: *mut c_void, draw: bool, cx: i32, cw: i32, y: i32,
                    idx: usize, number: usize, e: &Entry, hits: &mut Vec<Hit>) -> i32 {
    let fa = fa_ui();
    let text_w = cw - 190;
    let th = measure_h(hdc, &e.text, text_w, F_NORMAL.load(Ordering::Relaxed));
    let row_h = th + 46;
    let r = Rect { left: cx, top: y, right: cx + cw, bottom: y + row_h };
    if draw {
        if hovered(&r) { rr(hdc, &r, 14, C_CARD, None); }
        // number badge at start side
        let badge_x = if fa { r.right - 52 } else { r.left + 14 };
        let badge = Rect { left: badge_x, top: y + 14, right: badge_x + 38, bottom: y + 44 };
        rr(hdc, &badge, 10, C_ACCENT_DIM, None);
        txt(hdc, &number.to_string(), &badge, F_SMALL.load(Ordering::Relaxed), C_TEXT, 0x1 | 0x4 | 0x20);
        // text + date
        let tx = if fa { r.left + 96 } else { r.left + 66 };
        let tr2 = Rect { left: tx, top: y + 12, right: tx + text_w, bottom: y + 12 + th };
        txt(hdc, &e.text, &tr2, F_NORMAL.load(Ordering::Relaxed), C_TEXT,
            0x10 | if fa { 0x2 | 0x20000 } else { 0 });
        txt(hdc, &e.date, &Rect { left: tx, top: y + row_h - 28, right: tx + text_w, bottom: y + row_h - 6 },
            F_TINY.load(Ordering::Relaxed), C_MUTED, if fa { 0x2 } else { 0 });
        // copy / delete icons at end side
        let icon_y = y + 14;
        let (copy_x, edit_x, del_x) = if fa {
            (r.left + 90, r.left + 52, r.left + 14)
        } else {
            (r.right - 128, r.right - 90, r.right - 52)
        };
        txt(hdc, "⧉", &Rect { left: copy_x, top: icon_y, right: copy_x + 34, bottom: icon_y + 34 },
            F_MED.load(Ordering::Relaxed), C_MUTED, 0x1 | 0x4 | 0x20);
        txt(hdc, "✎", &Rect { left: edit_x, top: icon_y, right: edit_x + 34, bottom: icon_y + 34 },
            F_MED.load(Ordering::Relaxed), C_MUTED, 0x1 | 0x4 | 0x20);
        txt(hdc, "🗑", &Rect { left: del_x, top: icon_y, right: del_x + 34, bottom: icon_y + 34 },
            F_NORMAL.load(Ordering::Relaxed), C_MUTED, 0x1 | 0x4 | 0x20);
    }
    let (copy_x, edit_x, del_x) = if fa {
        (r.left + 90, r.left + 52, r.left + 14)
    } else {
        (r.right - 128, r.right - 90, r.right - 52)
    };
    hits.push(Hit { r, act: Act::CopyEntry(idx) });
    hits.push(Hit { r: Rect { left: copy_x, top: y + 10, right: copy_x + 38, bottom: y + 52 }, act: Act::CopyEntry(idx) });
    hits.push(Hit { r: Rect { left: edit_x, top: y + 10, right: edit_x + 38, bottom: y + 52 }, act: Act::EditEntry(idx) });
    hits.push(Hit { r: Rect { left: del_x, top: y + 10, right: del_x + 38, bottom: y + 52 }, act: Act::DelEntry(idx) });
    y + row_h + 6
}

unsafe fn render_home(hdc: *mut c_void, draw: bool, cx: i32, cw: i32, mut y: i32,
                      msgs: &[Entry], hits: &mut Vec<Hit>) -> i32 {
    let fa = fa_ui();
    // hero card: animated record orb + waves + gradient button
    let hero_h = 224;
    let recording = RECORDING.load(Ordering::SeqCst);
    let busy = BUSY.load(Ordering::SeqCst);
    if draw {
        let r = Rect { left: cx, top: y, right: cx + cw, bottom: y + hero_h };
        rr(hdc, &r, 26, rgb(0x08, 0x2C, 0x50), Some(C_BORDER));
        SaveDC(hdc);
        let rgn = CreateRoundRectRgn(r.left, r.top, r.right + 1, r.bottom + 1, 26, 26);
        SelectClipRgn(hdc, rgn);
        DeleteObject(rgn);
        wave_lines(hdc, &r, y + hero_h - 42, 13.0, C_ACCENT, phase());
        RestoreDC(hdc, -1);
        // orb with pulsing rings
        let orb_cx = if fa { cx + 118 } else { cx + cw - 118 };
        let orb_cy = y + 104;
        let t = phase();
        let level = f32::from_bits(LEVEL.load(Ordering::Relaxed));
        for k in 0..3 {
            let base = 58 + k * 17;
            let pulse = if recording {
                (level.min(1.0) * 22.0) as i32 + ((t * 3.0 + k as f32).sin() * 4.0) as i32
            } else {
                ((t * 1.6 + k as f32 * 1.1).sin() * 3.0) as i32
            };
            let rad = base + pulse;
            let col = if recording { mix(C_RED, C_GLOW, k as f32 * 0.22) }
                      else { mix(C_ACCENT, C_GOLD, 0.18 + k as f32 * 0.16) };
            let pen = CreatePen(0, 2, shade(col, 0.95 - k as f32 * 0.22));
            SelectObject(hdc, GetStockObject(5));
            SelectObject(hdc, pen);
            Ellipse(hdc, orb_cx - rad, orb_cy - rad, orb_cx + rad, orb_cy + rad);
            DeleteObject(pen);
        }
        let core = Rect { left: orb_cx - 52, top: orb_cy - 52, right: orb_cx + 52, bottom: orb_cy + 52 };
        rr(hdc, &core, 104, if recording { C_RED } else { C_ACCENT_DIM },
           Some(if recording { C_RED } else { C_ACCENT }));
        txt(hdc, if recording { "●" } else { "🎙" }, &core,
            F_HERO.load(Ordering::Relaxed), C_TEXT, 0x1 | 0x4 | 0x20);
        // hero text
        let tx = if fa { cx + 236 } else { cx + 34 };
        let tw = cw - 270;
        let state = if recording {
            let secs = REC_START.lock().unwrap().map(|s| s.elapsed().as_secs()).unwrap_or(0);
            format!("{}  {}:{:02}", tr("در حال ضبط", "Recording"), secs / 60, secs % 60)
        } else if busy {
            tr("در حال تبدیل…", "Transcribing…").to_string()
        } else {
            tr("آمادهٔ دیکته", "Ready to dictate").to_string()
        };
        txt(hdc, &state, &Rect { left: tx, top: y + 30, right: tx + tw, bottom: y + 82 },
            F_HERO.load(Ordering::Relaxed), C_TEXT, align_start() | 0x20);
        let sub = if recording {
            let partial = PARTIAL.lock().unwrap().clone();
            if partial.is_empty() {
                tr("حرف بزن؛ متن زنده همین‌جا و روی پنجرهٔ ضبط می‌آید.",
                   "Speak — live text appears here and on the recording pill.").to_string()
            } else {
                partial.chars().rev().take(110).collect::<String>().chars().rev().collect()
            }
        } else {
            format!("{} {} — {}",
                tr("کلید", "Press"), key_name(HOTKEY_VK.load(Ordering::SeqCst)),
                tr("در هر برنامه‌ای حرف بزن تا متن همان‌جا پیست شود.",
                   "in any app and speak; text is pasted at your cursor."))
        };
        txt(hdc, &sub, &Rect { left: tx, top: y + 86, right: tx + tw, bottom: y + 140 },
            F_NORMAL.load(Ordering::Relaxed), C_MUTED, 0x10 | align_start());
    }
    // gradient record button inside hero
    let bw = 300;
    let bx = if fa { cx + cw - 34 - bw } else { cx + 34 };
    let rec_r = Rect { left: bx, top: y + hero_h - 76, right: bx + bw, bottom: y + hero_h - 22 };
    if draw {
        let fill = if recording { C_RED } else if hovered(&rec_r) { C_ACCENT } else { C_ACCENT_DIM };
        rr(hdc, &rec_r, 18, fill, Some(if recording { C_RED } else { C_GLOW }));
        let label = if recording {
            if MODE_TOGGLE.load(Ordering::SeqCst) {
                tr("■  پایان ضبط", "■  Stop").to_string()
            } else {
                tr("■  رها کن تا تمام شود", "■  Release to finish").to_string()
            }
        } else if busy {
            tr("⏳ در حال تبدیل…", "⏳ Transcribing…").to_string()
        } else {
            format!("🎙  {}", hold_default())
        };
        txt(hdc, &label, &rec_r, F_MED.load(Ordering::Relaxed),
            if recording { C_TEXT } else { rgb(0x04, 0x14, 0x24) }, 0x1 | 0x4 | 0x20);
    }
    hits.push(Hit { r: rec_r, act: Act::Record });
    y += hero_h + 22;

    let total_words: usize = msgs.iter().map(|e| e.text.split_whitespace().count()).sum();
    let total_ms: u64 = msgs.iter().map(|e| e.dur_ms as u64).sum();
    let wpm = if total_ms > 3000 { (total_words as f64 * 60000.0 / total_ms as f64) as usize } else { 0 };
    let mins = total_ms / 60000;
    let time_s = if mins >= 60 { format!("{}h {}m", mins / 60, mins % 60) } else { format!("{}m", mins) };

    let gap = 20;
    let stats_w = (cw - gap) * 58 / 100;
    let setup_w = cw - gap - stats_w;
    let (stats_x, setup_x) = if fa { (cx + setup_w + gap, cx) } else { (cx, cx + stats_w + gap) };
    let card_h = 252;
    if draw {
        // stats card
        let r = Rect { left: stats_x, top: y, right: stats_x + stats_w, bottom: y + card_h };
        rr(hdc, &r, 22, C_CARD, Some(C_BORDER));
        let pill_w = 230;
        let pill_x = if fa { r.right - 24 - pill_w } else { r.left + 24 };
        let pill = Rect { left: pill_x, top: y + 22, right: pill_x + pill_w, bottom: y + 54 };
        rr(hdc, &pill, 16, C_ACCENT_DIM, None);
        txt(hdc, tr("مجموع کلمات دیکته‌شده", "TOTAL WORDS DICTATED"), &pill,
            F_TINY.load(Ordering::Relaxed), C_TEXT, 0x1 | 0x4 | 0x20);
        let dict_r = Rect { left: r.left + 24, top: y + 18, right: r.right - 24, bottom: y + 74 };
        txt(hdc, &format!("{}\n{}", tr("دیکته‌ها", "DICTATIONS"), msgs.len()), &dict_r,
            F_SMALL.load(Ordering::Relaxed), C_MUTED, align_end() | 0x20000);
        txt(hdc, &fmt_num(total_words),
            &Rect { left: r.left + 24, top: y + 66, right: r.right - 24, bottom: y + 140 },
            F_BIG.load(Ordering::Relaxed), C_TEXT, align_start() | 0x20);
        txt(hdc, tr("کلمه", "words"),
            &Rect { left: r.left + 24, top: y + 128, right: r.right - 24, bottom: y + 156 },
            F_SMALL.load(Ordering::Relaxed), C_MUTED, align_start() | 0x20);
        // mini stats
        let mini = [
            (tr("روزهای پیاپی", "STREAK"), format!("{} {}", streak_days(msgs), tr("روز", "days"))),
            (tr("زمان", "TIME"), time_s.clone()),
            (tr("سرعت", "SPEED"), format!("{wpm} WPM")),
        ];
        let mw = (stats_w - 48 - 24) / 3;
        for (i, (label, val)) in mini.iter().enumerate() {
            let order = if fa { 2 - i } else { i };
            let mx = r.left + 24 + order as i32 * (mw + 12);
            let mr = Rect { left: mx, top: y + 172, right: mx + mw, bottom: y + 230 };
            rr(hdc, &mr, 14, C_CARD2, None);
            txt(hdc, label, &Rect { left: mx + 14, top: mr.top + 10, right: mx + mw - 14, bottom: mr.top + 32 },
                F_TINY.load(Ordering::Relaxed), C_MUTED, align_start() | 0x20);
            txt(hdc, val, &Rect { left: mx + 14, top: mr.top + 30, right: mx + mw - 14, bottom: mr.top + 56 },
                F_MED.load(Ordering::Relaxed), C_TEXT, align_start() | 0x20);
        }
        // setup card
        let r2 = Rect { left: setup_x, top: y, right: setup_x + setup_w, bottom: y + card_h };
        rr(hdc, &r2, 22, C_CARD, Some(C_BORDER));
        txt(hdc, tr("⚙  تنظیمات فعلی دیکته", "⚙  Current dictation setup"),
            &Rect { left: r2.left + 22, top: y + 18, right: r2.right - 22, bottom: y + 50 },
            F_MED.load(Ordering::Relaxed), C_TEXT, align_start() | 0x20);
        let lang_v = match LANG_MODE.load(Ordering::SeqCst) {
            1 => tr("فارسی", "Persian"), 2 => "English", _ => tr("خودکار ✨", "Auto-detect ✨"),
        };
        let rows: [(&str, String); 4] = [
            (tr("مدل", "MODEL"), "TinyASR en-fa".to_string()),
            (tr("موتور", "ENGINE"), if READY.load(Ordering::SeqCst) {
                tr("آفلاین، آماده", "Offline CPU, ready").to_string()
            } else { tr("در حال بارگذاری…", "Loading…").to_string() }),
            (tr("زبان", "LANGUAGE"), lang_v.to_string()),
            (tr("میکروفون", "MIC"), MIC_NAME.lock().unwrap().clone()),
        ];
        let mut ry = y + 62;
        for (label, val) in rows.iter() {
            txt(hdc, label, &Rect { left: r2.left + 22, top: ry, right: r2.right - 22, bottom: ry + 20 },
                F_TINY.load(Ordering::Relaxed), C_MUTED, align_start() | 0x20);
            txt(hdc, &format!("●  {val}"),
                &Rect { left: r2.left + 22, top: ry + 20, right: r2.right - 22, bottom: ry + 46 },
                F_NORMAL.load(Ordering::Relaxed), C_TEXT, align_start() | 0x20 | 0x8000);
            ry += 48;
        }
    }
    y += card_h + 22;

    // recent dictations
    let recent: Vec<(usize, &Entry)> = msgs.iter().enumerate().rev().take(6).collect();
    let mut rows_h = 0;
    for (_, e) in recent.iter() {
        rows_h += measure_h(hdc, &e.text, cw - 190, F_NORMAL.load(Ordering::Relaxed)) + 52;
    }
    let card_h2 = 74 + rows_h.max(60) + 14;
    if draw {
        let r = Rect { left: cx, top: y, right: cx + cw, bottom: y + card_h2 };
        rr(hdc, &r, 22, C_CARD, Some(C_BORDER));
        txt(hdc, &format!("{}   {}", tr("دیکته‌های اخیر", "Recent dictations"), msgs.len()),
            &Rect { left: cx + 24, top: y + 18, right: cx + cw - 24, bottom: y + 52 },
            F_MED.load(Ordering::Relaxed), C_TEXT, align_start() | 0x20);
        txt(hdc, tr("مشاهده همه ←", "View all →"),
            &Rect { left: cx + 24, top: y + 18, right: cx + cw - 24, bottom: y + 52 },
            F_SMALL.load(Ordering::Relaxed), C_ACCENT, align_end() | 0x20);
        if msgs.is_empty() {
            txt(hdc, tr("هنوز دیکته‌ای نیست؛ دکمهٔ ضبط را بزن و حرف بزن.",
                        "No dictations yet — press record and speak."),
                &Rect { left: cx + 24, top: y + 84, right: cx + cw - 24, bottom: y + 120 },
                F_NORMAL.load(Ordering::Relaxed), C_MUTED, align_start() | 0x20);
        }
    }
    let view_r = Rect { left: if fa { cx + 10 } else { cx + cw - 170 }, top: y + 12,
                        right: if fa { cx + 170 } else { cx + cw - 10 }, bottom: y + 56 };
    hits.push(Hit { r: view_r, act: Act::ViewAll });
    let mut ry = y + 68;
    for (idx, e) in recent.iter() {
        ry = entry_row(hdc, draw, cx + 10, cw - 20, ry, *idx, idx + 1, e, hits);
    }
    y + card_h2
}

unsafe fn render_history(hdc: *mut c_void, draw: bool, cx: i32, cw: i32, mut y: i32,
                         msgs: &[Entry], hits: &mut Vec<Hit>) -> i32 {
    let fa = fa_ui();
    // toolbar: search box + export + clear
    let btn_w = 150;
    let search_w = cw - btn_w * 2 - 24;
    let (search_x, export_x, clear_x) = if fa {
        (cx + btn_w * 2 + 24, cx + btn_w + 12, cx)
    } else {
        (cx, cx + search_w + 12, cx + search_w + btn_w + 24)
    };
    let search_r = Rect { left: search_x, top: y, right: search_x + search_w, bottom: y + 46 };
    let query = SEARCH.lock().unwrap().clone();
    if draw {
        let focused = INPUT_MODE.load(Ordering::SeqCst) == 1;
        rr(hdc, &search_r, 14, C_CARD, Some(if focused { C_ACCENT } else { C_BORDER }));
        let shown = if query.is_empty() {
            tr("🔍 جستجو در تاریخچه…", "🔍 Search history…").to_string()
        } else if focused {
            format!("{query}▌")
        } else { query.clone() };
        txt(hdc, &shown,
            &Rect { left: search_r.left + 16, top: y, right: search_r.right - 16, bottom: y + 46 },
            F_NORMAL.load(Ordering::Relaxed),
            if query.is_empty() { C_MUTED } else { C_TEXT },
            align_start() | 0x4 | 0x20 | 0x8000);
    }
    hits.push(Hit { r: search_r, act: Act::SearchBox });
    let export_r = Rect { left: export_x, top: y, right: export_x + btn_w, bottom: y + 46 };
    if draw {
        rr(hdc, &export_r, 14, C_CARD, Some(C_BORDER));
        txt(hdc, tr("⬇ خروجی متن", "⬇ Export"), &export_r,
            F_NORMAL.load(Ordering::Relaxed), C_ACCENT, 0x1 | 0x4 | 0x20);
    }
    hits.push(Hit { r: export_r, act: Act::ExportHistory });
    let clear_r = Rect { left: clear_x, top: y, right: clear_x + btn_w, bottom: y + 46 };
    if draw {
        rr(hdc, &clear_r, 14, C_CARD, Some(C_BORDER));
        txt(hdc, tr("🗑 پاک کردن همه", "🗑 Clear all"), &clear_r,
            F_NORMAL.load(Ordering::Relaxed), C_RED, 0x1 | 0x4 | 0x20);
    }
    hits.push(Hit { r: clear_r, act: Act::ClearHistory });
    y += 62;

    let q = query.to_lowercase();
    let filtered: Vec<(usize, &Entry)> = msgs.iter().enumerate().rev()
        .filter(|(_, e)| q.is_empty() || e.text.to_lowercase().contains(&q))
        .collect();
    if draw && filtered.is_empty() {
        txt(hdc, if msgs.is_empty() {
                tr("تاریخچه خالی است.", "History is empty.")
            } else {
                tr("چیزی پیدا نشد.", "Nothing found.")
            },
            &Rect { left: cx, top: y + 10, right: cx + cw, bottom: y + 44 },
            F_NORMAL.load(Ordering::Relaxed), C_MUTED, align_start() | 0x20);
        return y + 60;
    }
    for (idx, e) in filtered {
        y = entry_row(hdc, draw, cx, cw, y, idx, idx + 1, e, hits);
    }
    y
}

unsafe fn render_settings(hdc: *mut c_void, draw: bool, cx: i32, cw: i32, y: i32,
                          hits: &mut Vec<Hit>) -> i32 {
    let fa = fa_ui();
    let lang_v = match LANG_MODE.load(Ordering::SeqCst) {
        1 => tr("فارسی", "Persian").to_string(),
        2 => "English".to_string(),
        _ => tr("خودکار ✨", "Auto-detect ✨").to_string(),
    };
    let rows: [(&str, &str, String, Act); 4] = [
        (tr("زبان تشخیص", "Recognition language"),
         tr("خودکار، فارسی یا انگلیسی", "Auto, Persian or English"), lang_v, Act::LangCycle),
        (tr("حالت ضبط", "Recording mode"),
         tr("کلیک شروع/پایان یا نگه‌داشتن", "Click to start/stop, or hold"),
         if MODE_TOGGLE.load(Ordering::SeqCst) {
             tr("کلیک شروع/پایان", "Click start/stop").to_string()
         } else { tr("نگه‌داشتن", "Hold").to_string() }, Act::ModeToggle),
        (tr("کلید صدا", "Dictation hotkey"),
         tr("روی مقدار کلیک کن و کلید جدید را بزن", "Click the value, then press a key"),
         if CAPTURING.load(Ordering::SeqCst) {
             tr("⌨ کلید جدید را بزن…", "⌨ Press a key…").to_string()
         } else { key_name(HOTKEY_VK.load(Ordering::SeqCst)) }, Act::HotkeyCap),
        (tr("زبان رابط", "Interface language"),
         tr("فارسی راست‌چین یا English", "Persian RTL or English"),
         if fa { "فارسی".to_string() } else { "English".to_string() }, Act::UiLang),
    ];
    let card_h = rows.len() as i32 * 86 + 28;
    if draw {
        rr(hdc, &Rect { left: cx, top: y, right: cx + cw, bottom: y + card_h }, 22, C_CARD, Some(C_BORDER));
    }
    let mut ry = y + 14;
    for (label, desc, val, act) in rows.iter() {
        let btn_w = 250;
        let btn_x = if fa { cx + 24 } else { cx + cw - 24 - btn_w };
        let btn = Rect { left: btn_x, top: ry + 14, right: btn_x + btn_w, bottom: ry + 62 };
        if draw {
            txt(hdc, label, &Rect { left: cx + 24, top: ry + 12, right: cx + cw - 24, bottom: ry + 42 },
                F_MED.load(Ordering::Relaxed), C_TEXT, align_start() | 0x20);
            txt(hdc, desc, &Rect { left: cx + 24, top: ry + 42, right: cx + cw - 24, bottom: ry + 68 },
                F_SMALL.load(Ordering::Relaxed), C_MUTED, align_start() | 0x20);
            rr(hdc, &btn, 14, if hovered(&btn) { C_ACCENT_DIM } else { C_CARD2 }, Some(C_BORDER));
            txt(hdc, val, &btn, F_NORMAL.load(Ordering::Relaxed), C_ACCENT, 0x1 | 0x4 | 0x20);
        }
        hits.push(Hit { r: btn, act: *act });
        ry += 86;
    }
    y + card_h
}

unsafe fn render_about(hdc: *mut c_void, draw: bool, cx: i32, cw: i32, y: i32,
                       hits: &mut Vec<Hit>) -> i32 {
    let card_h = 470;
    if draw {
        rr(hdc, &Rect { left: cx, top: y, right: cx + cw, bottom: y + card_h }, 22, C_CARD, Some(C_BORDER));
        let x = cx + 30;
        let w2 = cw - 60;
        draw_logo(hdc, x, y + 22, 76);
        txt(hdc, "Ahura ASR", &Rect { left: x + 92, top: y + 34, right: x + w2, bottom: y + 78 },
            F_TITLE.load(Ordering::Relaxed), C_TEXT, 0x20);
        let body = "Ahura ASR is a fast, fully offline voice-to-text app for Persian and English, \
powered by Telegram's TinyASR engine. Your voice never leaves your computer: \
recognition, language detection and history all stay on your own device.\n\n\
Press your hotkey anywhere, speak, and the text is pasted right where you are typing.";
        txt(hdc, body, &Rect { left: x, top: y + 112, right: x + w2, bottom: y + 226 },
            F_NORMAL.load(Ordering::Relaxed), C_MUTED, 0x10);
        txt(hdc, "Created by  Ahura", &Rect { left: x, top: y + 228, right: x + w2, bottom: y + 262 },
            F_MED.load(Ordering::Relaxed), C_TEXT, 0x20);
        txt(hdc, "Contact", &Rect { left: x, top: y + 278, right: x + w2, bottom: y + 304 },
            F_TINY.load(Ordering::Relaxed), C_MUTED, 0x20);
    }
    let tg = Rect { left: cx + 30, top: y + 306, right: cx + 430, bottom: y + 354 };
    if draw {
        rr(hdc, &tg, 14, if hovered(&tg) { C_ACCENT_DIM } else { C_CARD2 }, Some(C_BORDER));
        txt(hdc, "✈  t.me/AhuraWork", &tg, F_NORMAL.load(Ordering::Relaxed), C_ACCENT, 0x1 | 0x4 | 0x20);
        txt(hdc, "Donate (Solana)", &Rect { left: cx + 30, top: y + 372, right: cx + cw - 30, bottom: y + 398 },
            F_TINY.load(Ordering::Relaxed), C_MUTED, 0x20);
        txt(hdc, "8Q27HUUFzQvcpLuYdssQYp594xsTTzr4u7qKFeUjeH5V",
            &Rect { left: cx + 30, top: y + 400, right: cx + cw - 190, bottom: y + 448 },
            F_SMALL.load(Ordering::Relaxed), C_TEXT, 0x4 | 0x20 | 0x8000);
    }
    hits.push(Hit { r: tg, act: Act::OpenTelegram });
    let copy_r = Rect { left: cx + cw - 180, top: y + 400, right: cx + cw - 30, bottom: y + 448 };
    if draw {
        rr(hdc, &copy_r, 14, if hovered(&copy_r) { C_ACCENT_DIM } else { C_CARD2 }, Some(C_BORDER));
        txt(hdc, "⧉  Copy address", &copy_r, F_NORMAL.load(Ordering::Relaxed), C_ACCENT, 0x1 | 0x4 | 0x20);
    }
    hits.push(Hit { r: copy_r, act: Act::CopySolana });
    y + card_h
}

fn export_history() {
    let msgs = MESSAGES.lock().unwrap().clone();
    if msgs.is_empty() {
        post_status(tr("تاریخچه خالی است.", "History is empty.").into());
        return;
    }
    let mut content = String::from("Ahura ASR — History\r\n\r\n");
    for e in msgs.iter() {
        content.push_str(&format!("[{}] {}\r\n\r\n", e.date, e.text));
    }
    unsafe {
        let main = UI.lock().unwrap().main;
        let mut file_buf: Vec<u16> = vec![0; 1024];
        let default_name = wide("AhuraASR-history.txt");
        file_buf[..default_name.len()].copy_from_slice(&default_name);
        let filter: Vec<u16> = "Text file (*.txt)\0*.txt\0All files (*.*)\0*.*\0\0"
            .encode_utf16().collect();
        let mut ofn: OpenFileName = std::mem::zeroed();
        ofn.struct_size = std::mem::size_of::<OpenFileName>() as u32;
        ofn.owner = hwnd(main);
        ofn.filter = filter.as_ptr();
        ofn.file = file_buf.as_mut_ptr();
        ofn.max_file = file_buf.len() as u32;
        ofn.def_ext = wide("txt").as_ptr();
        ofn.flags = 0x2 | 0x800 | 0x100000; // OVERWRITEPROMPT | PATHMUSTEXIST | FORCE_SHOW_HIDDEN off
        if GetSaveFileNameW(&mut ofn) != 0 {
            let path: Vec<u16> = file_buf.iter().take_while(|&&c| c != 0).copied().collect();
            let path = String::from_utf16_lossy(&path);
            // UTF-8 with BOM so Persian opens correctly everywhere
            let mut bytes = vec![0xEF, 0xBB, 0xBF];
            bytes.extend_from_slice(content.as_bytes());
            match std::fs::write(&path, bytes) {
                Ok(_) => post_status(tr("خروجی ذخیره شد ✓", "Exported ✓").into()),
                Err(e) => post_status(format!("{}: {e}", tr("خطا در ذخیره", "Save error"))),
            }
        }
    }
}

fn do_action(act: Act) {
    match act {
        Act::Nav(p) => { PAGE.store(p, Ordering::SeqCst); SCROLL.store(0, Ordering::SeqCst); }
        Act::ViewAll => { PAGE.store(1, Ordering::SeqCst); SCROLL.store(0, Ordering::SeqCst); }
        Act::Record => { REC_PRESSED.store(true, Ordering::SeqCst); press(false); }
        Act::LangCycle => {
            LANG_MODE.store((LANG_MODE.load(Ordering::SeqCst) + 1) % 3, Ordering::SeqCst);
            save_config();
        }
        Act::ModeToggle => {
            MODE_TOGGLE.store(!MODE_TOGGLE.load(Ordering::SeqCst), Ordering::SeqCst);
            save_config();
        }
        Act::HotkeyCap => {
            CAPTURING.store(true, Ordering::SeqCst);
            post_status(tr("⌨ کلید جدید صدا را بزن (Esc = انصراف)",
                           "⌨ Press the new hotkey (Esc to cancel)").into());
        }
        Act::UiLang => {
            UI_LANG.store(1 - UI_LANG.load(Ordering::SeqCst), Ordering::SeqCst);
            SCROLL.store(0, Ordering::SeqCst);
            save_config();
            post_status(String::new());
        }
        Act::CopyEntry(idx) => {
            if let Some(e) = MESSAGES.lock().unwrap().get(idx).cloned() {
                set_clipboard(&e.text);
                post_status(tr("متن کپی شد ✓", "Copied ✓").into());
            }
        }
        Act::DelEntry(idx) => {
            {
                let mut msgs = MESSAGES.lock().unwrap();
                if idx < msgs.len() { msgs.remove(idx); }
            }
            save_history();
        }
        Act::SearchBox => { INPUT_MODE.store(1, Ordering::SeqCst); }
        Act::EditEntry(idx) => {
            if let Some(e) = MESSAGES.lock().unwrap().get(idx).cloned() {
                *EDIT_TEXT.lock().unwrap() = e.text;
                EDIT_IDX.store(idx as i32, Ordering::SeqCst);
                INPUT_MODE.store(2, Ordering::SeqCst);
            }
        }
        Act::EditSave => {
            let idx = EDIT_IDX.load(Ordering::SeqCst);
            if idx >= 0 {
                let text = EDIT_TEXT.lock().unwrap().trim().to_string();
                {
                    let mut msgs = MESSAGES.lock().unwrap();
                    if (idx as usize) < msgs.len() && !text.is_empty() {
                        msgs[idx as usize].text = text;
                    }
                }
                save_history();
                post_status(tr("متن ویرایش شد ✓", "Edited ✓").into());
            }
            EDIT_IDX.store(-1, Ordering::SeqCst);
            INPUT_MODE.store(0, Ordering::SeqCst);
        }
        Act::EditCancel => {
            EDIT_IDX.store(-1, Ordering::SeqCst);
            INPUT_MODE.store(0, Ordering::SeqCst);
        }
        Act::ExportHistory => export_history(),
        Act::ClearHistory => {
            MESSAGES.lock().unwrap().clear();
            save_history();
            SCROLL.store(0, Ordering::SeqCst);
        }
        Act::OpenTelegram => unsafe {
            ShellExecuteW(std::ptr::null_mut(), wide("open").as_ptr(),
                wide("https://t.me/AhuraWork").as_ptr(),
                std::ptr::null(), std::ptr::null(), 5);
        },
        Act::CopySolana => {
            set_clipboard("8Q27HUUFzQvcpLuYdssQYp594xsTTzr4u7qKFeUjeH5V");
            post_status("Solana address copied ✓".into());
        }
    }
    invalidate_main();
}

unsafe extern "system" fn main_proc(h: Hwnd, m: u32, w: usize, l: isize) -> isize {
    match m {
        WM_DESTROY => { PostQuitMessage(0); 0 }
        WM_ERASEBKGND => 1,
        WM_SIZE => { InvalidateRect(h, std::ptr::null(), 0); 0 }
        WM_PAINT_MSG => {
            let mut ps: PaintStruct = std::mem::zeroed();
            let hdc = BeginPaint(h, &mut ps);
            let mut r = Rect { left: 0, top: 0, right: 0, bottom: 0 };
            GetClientRect(h, &mut r);
            let mem = CreateCompatibleDC(hdc);
            let bmp = CreateCompatibleBitmap(hdc, r.right.max(1), r.bottom.max(1));
            SelectObject(mem, bmp);
            render(mem, r.right, r.bottom, true);
            BitBlt(hdc, 0, 0, r.right, r.bottom, mem, 0, 0, 0x00CC0020);
            DeleteObject(bmp);
            DeleteDC(mem);
            EndPaint(h, &ps);
            0
        }
        WM_MOUSEMOVE => {
            MOUSE_X.store((l & 0xFFFF) as i16 as i32, Ordering::Relaxed);
            MOUSE_Y.store(((l >> 16) & 0xFFFF) as i16 as i32, Ordering::Relaxed);
            InvalidateRect(h, std::ptr::null(), 0);
            0
        }
        WM_LBUTTONDOWN => {
            let x = (l & 0xFFFF) as i16 as i32;
            let y = ((l >> 16) & 0xFFFF) as i16 as i32;
            let mut r = Rect { left: 0, top: 0, right: 0, bottom: 0 };
            GetClientRect(h, &mut r);
            let hdc = GetDC(h);
            let hits = render(hdc, r.right, r.bottom, false);
            ReleaseDC(h, hdc);
            match hit_at(&hits, x, y) {
                Some(act) => do_action(act),
                None => {
                    if INPUT_MODE.load(Ordering::SeqCst) == 1 {
                        INPUT_MODE.store(0, Ordering::SeqCst);
                        InvalidateRect(h, std::ptr::null(), 0);
                    }
                }
            }
            0
        }
        WM_LBUTTONUP => {
            if REC_PRESSED.swap(false, Ordering::SeqCst) { release(); }
            0
        }
        WM_MOUSEWHEEL => {
            let delta = ((w >> 16) & 0xFFFF) as i16 as i32;
            let mut r = Rect { left: 0, top: 0, right: 0, bottom: 0 };
            GetClientRect(h, &mut r);
            let max_scroll = (CONTENT_H.load(Ordering::SeqCst) - r.bottom).max(0);
            let next = (SCROLL.load(Ordering::SeqCst) - delta / 2).clamp(0, max_scroll);
            SCROLL.store(next, Ordering::SeqCst);
            InvalidateRect(h, std::ptr::null(), 0);
            0
        }
        WM_CHAR => {
            let mode = INPUT_MODE.load(Ordering::SeqCst);
            if mode != 0 {
                let ch = w as u32;
                if ch == 0x1B { // Esc
                    if mode == 2 {
                        EDIT_IDX.store(-1, Ordering::SeqCst);
                    } else {
                        SEARCH.lock().unwrap().clear();
                    }
                    INPUT_MODE.store(0, Ordering::SeqCst);
                } else if ch == 0x0D { // Enter
                    if mode == 2 { do_action(Act::EditSave); }
                    else { INPUT_MODE.store(0, Ordering::SeqCst); }
                } else if ch == 0x08 { // Backspace
                    if mode == 2 { EDIT_TEXT.lock().unwrap().pop(); }
                    else { SEARCH.lock().unwrap().pop(); }
                } else if let Some(c) = char::from_u32(ch) {
                    if !c.is_control() {
                        if mode == 2 { EDIT_TEXT.lock().unwrap().push(c); }
                        else { SEARCH.lock().unwrap().push(c); }
                    }
                }
                SCROLL.store(0, Ordering::SeqCst);
                InvalidateRect(h, std::ptr::null(), 0);
            }
            0
        }
        WM_KEYDOWN if w as u32 == VK_ESCAPE && RECORDING.load(Ordering::SeqCst) => {
            CANCEL.store(true, Ordering::SeqCst);
            stop_recording();
            0
        }
        WM_TIMER => {
            InvalidateRect(h, std::ptr::null(), 0);
            if RECORDING.load(Ordering::SeqCst) {
                let level = f32::from_bits(LEVEL.load(Ordering::Relaxed));
                {
                    let mut lv = LEVELS.lock().unwrap();
                    lv.push(level);
                    if lv.len() > 28 { lv.remove(0); }
                }
                let ov = UI.lock().unwrap().overlay;
                if ov != 0 {
                    let has_partial = !PARTIAL.lock().unwrap().is_empty();
                    let (ow, oh) = if has_partial { (560, 118) } else { (360, 68) };
                    let sw = GetSystemMetrics(0);
                    MoveWindow(hwnd(ov), (sw - ow) / 2, GetSystemMetrics(1) - 170, ow, oh, 0);
                    InvalidateRect(hwnd(ov), std::ptr::null(), 0);
                }
                InvalidateRect(h, std::ptr::null(), 0);
            }
            0
        }
        WM_APP_STATUS => {
            let text = *Box::from_raw(l as *mut String);
            post_status(text);
            0
        }
        WM_APP_READY => {
            let k = key_name(HOTKEY_VK.load(Ordering::SeqCst));
            post_status(if fa_ui() {
                format!("آماده است ✓ با دکمهٔ ضبط یا کلید {k} حرف بزن.")
            } else {
                format!("Ready ✓ Press record or {k} and speak.")
            });
            0
        }
        WM_APP_SETTINGS => { invalidate_main(); 0 }
        WM_APP_RESULT => {
            let (text, dur_ms) = *Box::from_raw(l as *mut (String, u32));
            let paste = w == 1;
            set_clipboard(&text);
            MESSAGES.lock().unwrap().push(Entry { date: now_stamp(), dur_ms, text });
            save_history();
            set_overlay_mode(0);
            post_status(if paste {
                tr("متن پیست شد ✓", "Pasted ✓").into()
            } else {
                tr("متن آماده و کپی شد ✓", "Ready and copied ✓").into()
            });
            if paste {
                std::thread::spawn(|| {
                    std::thread::sleep(Duration::from_millis(120));
                    paste_ctrl_v();
                });
            }
            0
        }
        _ => DefWindowProcW(h, m, w, l),
    }
}

// minimal recording pill: pulsing record dot + live waveform + timer
unsafe extern "system" fn overlay_proc(h: Hwnd, m: u32, w: usize, l: isize) -> isize {
    match m {
        WM_ERASEBKGND => 1,
        WM_PAINT_MSG => {
            let mut ps: PaintStruct = std::mem::zeroed();
            let hdc = BeginPaint(h, &mut ps);
            let mut r = Rect { left: 0, top: 0, right: 0, bottom: 0 };
            GetClientRect(h, &mut r);
            let mem = CreateCompatibleDC(hdc);
            let bmp = CreateCompatibleBitmap(hdc, r.right.max(1), r.bottom.max(1));
            SelectObject(mem, bmp);
            fill_rect(mem, &r, C_BG);
            rr(mem, &Rect { left: 1, top: 1, right: r.right - 1, bottom: r.bottom - 1 },
               34, C_SIDEBAR, Some(C_BORDER));
            let mode = OVERLAY_MODE.load(Ordering::SeqCst);
            let fa = fa_ui();
            if mode == 1 {
                // pulsing red record dot
                let t = REC_START.lock().unwrap()
                    .map(|s| s.elapsed().as_millis() as f32 / 1000.0).unwrap_or(0.0);
                let pulse = 0.5 + 0.5 * (t * 4.0).sin();
                let rad = 8 + (pulse * 3.0) as i32;
                let cx0 = if fa { r.right - 36 } else { 36 };
                let brush = CreateSolidBrush(C_RED);
                let pen = CreatePen(0, 1, C_RED);
                SelectObject(mem, brush);
                SelectObject(mem, pen);
                Ellipse(mem, cx0 - rad, 34 - rad, cx0 + rad, 34 + rad);
                DeleteObject(brush);
                DeleteObject(pen);
                // waveform bars
                let levels = LEVELS.lock().unwrap().clone();
                let bars: i32 = 28;
                let area_w = 170;
                let area_x = if fa { r.right - 76 - area_w } else { 76 };
                for i in 0..bars {
                    let lv = levels.get(levels.len().saturating_sub((bars - i) as usize)).copied().unwrap_or(0.0);
                    let bh = 4 + (lv.min(1.0) * 34.0) as i32;
                    let bx = area_x + i as i32 * (area_w / bars);
                    rr(mem, &Rect { left: bx, top: 34 - bh / 2, right: bx + 3, bottom: 34 + bh / 2 },
                       3, C_ACCENT, None);
                }
                let secs = t as u64;
                let time_s = format!("{}:{:02}", secs / 60, secs % 60);
                let tx = if fa { 16 } else { r.right - 116 };
                txt(mem, &time_s, &Rect { left: tx, top: 12, right: tx + 100, bottom: 40 },
                    F_MED.load(Ordering::Relaxed), C_TEXT, if fa { 0 } else { 0x2 });
                txt(mem, "Esc = لغو / cancel",
                    &Rect { left: tx, top: 40, right: tx + 100, bottom: 60 },
                    F_TINY.load(Ordering::Relaxed), C_MUTED, if fa { 0 } else { 0x2 });
                let partial = PARTIAL.lock().unwrap().clone();
                if !partial.is_empty() {
                    let tail: String = partial.chars().rev().take(170).collect::<String>()
                        .chars().rev().collect();
                    txt(mem, &tail,
                        &Rect { left: 24, top: 64, right: r.right - 24, bottom: r.bottom - 10 },
                        F_NORMAL.load(Ordering::Relaxed), C_TEXT,
                        0x10 | if fa { 0x2 | 0x20000 } else { 0 });
                }
            } else {
                let cx0 = if fa { r.right - 36 } else { 36 };
                let brush = CreateSolidBrush(C_ACCENT);
                let pen = CreatePen(0, 1, C_ACCENT);
                SelectObject(mem, brush);
                SelectObject(mem, pen);
                Ellipse(mem, cx0 - 9, 25, cx0 + 9, 43);
                DeleteObject(brush);
                DeleteObject(pen);
                txt(mem, tr("در حال تبدیل…", "Transcribing…"),
                    &Rect { left: 60, top: 0, right: r.right - 60, bottom: r.bottom },
                    F_MED.load(Ordering::Relaxed), C_TEXT, 0x1 | 0x4 | 0x20);
            }
            BitBlt(hdc, 0, 0, r.right, r.bottom, mem, 0, 0, 0x00CC0020);
            DeleteObject(bmp);
            DeleteDC(mem);
            EndPaint(h, &ps);
            0
        }
        _ => DefWindowProcW(h, m, w, l),
    }
}

fn main() {
    unsafe {
        let user32 = GetModuleHandleW(wide("user32.dll").as_ptr());
        let f = GetProcAddress(user32, b"SetProcessDpiAwarenessContext\0".as_ptr());
        if !f.is_null() {
            let f: unsafe extern "system" fn(isize) -> i32 = std::mem::transmute(f);
            f(-4); // PER_MONITOR_AWARE_V2
        }
        let mutex = CreateMutexW(std::ptr::null_mut(), 0, wide("AhuraASR_SingleInstance").as_ptr());
        if !mutex.is_null() && GetLastError() == 183 {
            MessageBoxW(std::ptr::null_mut(),
                wide("Ahura ASR is already running.").as_ptr(), wide("Ahura ASR").as_ptr(), 0x40);
            return;
        }
        load_config();
        load_history();
        *MIC_NAME.lock().unwrap() = mic_name();
        let inst = GetModuleHandleW(std::ptr::null());
        let cursor = LoadCursorW(std::ptr::null_mut(), 32512 as *const u16);

        let mk_font = |size: i32, weight: i32| -> usize {
            CreateFontW(-size, 0, 0, 0, weight, 0, 0, 0, 0, 0, 0, 5, 0,
                        wide("Segoe UI").as_ptr()) as usize
        };
        F_TITLE.store(mk_font(34, 700), Ordering::Relaxed);
        F_BIG.store(mk_font(58, 700), Ordering::Relaxed);
        F_MED.store(mk_font(21, 600), Ordering::Relaxed);
        F_NORMAL.store(mk_font(19, 400), Ordering::Relaxed);
        F_SMALL.store(mk_font(16, 400), Ordering::Relaxed);
        F_TINY.store(mk_font(14, 400), Ordering::Relaxed);
        F_HERO.store(mk_font(42, 700), Ordering::Relaxed);

        let class = wide("AhuraASRMain");
        let wc = WndClassExW {
            cb_size: std::mem::size_of::<WndClassExW>() as u32, style: 0,
            wnd_proc: Some(main_proc), cls_extra: 0, wnd_extra: 0, instance: inst,
            icon: LoadIconW(inst, 1 as *const u16), cursor,
            background: CreateSolidBrush(C_BG) as *mut c_void,
            menu_name: std::ptr::null(), class_name: class.as_ptr(),
            icon_sm: LoadIconW(inst, 1 as *const u16),
        };
        RegisterClassExW(&wc);
        let sw = GetSystemMetrics(0);
        let sh = GetSystemMetrics(1);
        let (ww, wh) = (1180.min(sw - 40), 800.min(sh - 60));
        let main = CreateWindowExW(0, class.as_ptr(), wide("Ahura ASR").as_ptr(),
            0x00CF0000, // WS_OVERLAPPEDWINDOW
            (sw - ww) / 2, (sh - wh) / 2, ww, wh,
            std::ptr::null_mut(), std::ptr::null_mut(), inst, std::ptr::null_mut());

        let oclass = wide("AhuraASROverlay");
        let owc = WndClassExW {
            cb_size: std::mem::size_of::<WndClassExW>() as u32, style: 0,
            wnd_proc: Some(overlay_proc), cls_extra: 0, wnd_extra: 0, instance: inst,
            icon: std::ptr::null_mut(), cursor,
            background: CreateSolidBrush(C_BG) as *mut c_void,
            menu_name: std::ptr::null(), class_name: oclass.as_ptr(), icon_sm: std::ptr::null_mut(),
        };
        RegisterClassExW(&owc);
        let overlay = CreateWindowExW(
            0x00000008 | 0x08000000 | 0x00000080, // TOPMOST | NOACTIVATE | TOOLWINDOW
            oclass.as_ptr(), wide("").as_ptr(), 0x80000000,
            0, 0, 360, 68, std::ptr::null_mut(), std::ptr::null_mut(), inst, std::ptr::null_mut());

        {
            let mut ui = UI.lock().unwrap();
            ui.main = main as usize;
            ui.overlay = overlay as usize;
        }
        post_status(tr("مدل در حال بارگذاری است…", "Loading model…").into());
        SetWindowsHookExW(13, hook_proc, inst, 0); // WH_KEYBOARD_LL
        SetTimer(main, 1, 90, std::ptr::null_mut());
        ShowWindow(main, 5);
        SetForegroundWindow(main);
        UpdateWindow(main);

        std::thread::spawn(load_models);

        let mut msg: Msg = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
