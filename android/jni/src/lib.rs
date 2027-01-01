// JNI bridge: models are embedded in the .so, loaded lazily on first use.
use std::sync::{Mutex, OnceLock};

static MODEL_ASR: &[u8] = include_bytes!("../../../app/models/en-fa.tzf");
static MODEL_VAD: &[u8] = include_bytes!("../../../app/models/silero_vad.onnx");
static MODEL_LID: &[u8] = include_bytes!("../../../app/models/tinylid.bin");

static MODELS: OnceLock<Option<tinyasr::Models>> = OnceLock::new();

fn models() -> Option<&'static tinyasr::Models> {
    MODELS
        .get_or_init(|| {
            let mut m = tinyasr::Models::load(tinyasr::Files { asr: MODEL_ASR, vad: MODEL_VAD }).ok()?;
            m.set_threads(4);
            Some(m)
        })
        .as_ref()
}

fn detect_lang(pcm: &[f32]) -> &'static str {
    let Ok(mut lid) = tinyasr::lid::Model::from_bytes(MODEL_LID) else { return "fa" };
    if lid.set_vad(MODEL_VAD).is_err() {
        return "fa";
    }
    match lid.detect(pcm, &["en", "fa"]) {
        Some((lang, _)) if lang == "en" => "en",
        _ => "fa",
    }
}

static TRANSCRIBE_LOCK: Mutex<()> = Mutex::new(());

fn transcribe(pcm_in: &[f32], lang_mode: i32) -> String {
    // partial and final transcription must never run at the same time
    let _guard = TRANSCRIBE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    // gentle gain for quiet mics + silence padding, same as desktop
    let peak = pcm_in.iter().fold(0f32, |a, s| a.max(s.abs()));
    let mut pcm: Vec<f32> = Vec::with_capacity(pcm_in.len() + 9600);
    pcm.extend(std::iter::repeat(0f32).take(4800));
    if peak > 0.001 && peak < 0.5 {
        let g = (0.85 / peak).min(3.0);
        pcm.extend(pcm_in.iter().map(|s| (s * g).clamp(-1.0, 1.0)));
    } else {
        pcm.extend_from_slice(pcm_in);
    }
    pcm.extend(std::iter::repeat(0f32).take(4800));

    let lang = match lang_mode {
        1 => "fa",
        2 => "en",
        _ => detect_lang(&pcm),
    };
    let Some(models) = models() else { return String::new() };
    let Ok(mut t) = tinyasr::Transcription::new(models, lang, tinyasr::DEFAULT_BEAM) else {
        return String::new();
    };
    for chunk in pcm.chunks(16000) {
        t.push(chunk);
    }
    t.finish();
    let mut text = String::new();
    for piece in t.by_ref() {
        for w in piece {
            if !text.is_empty() && !w.join {
                text.push(' ');
            }
            text.push_str(&w.text);
        }
    }
    text.trim().to_string()
}


use jni::objects::{JByteArray, JClass, JFloatArray};
use jni::sys::jint;
use jni::JNIEnv;

#[no_mangle]
pub extern "system" fn Java_com_ahura_asr_Engine_nativeWarmup(_env: JNIEnv, _class: JClass) {
    let _ = models();
}

#[no_mangle]
pub extern "system" fn Java_com_ahura_asr_Engine_nativeTranscribeBytes<'a>(
    mut env: JNIEnv<'a>,
    _class: JClass<'a>,
    samples: JFloatArray<'a>,
    lang_mode: jint,
) -> JByteArray<'a> {
    let len = env.get_array_length(&samples).unwrap_or(0).max(0) as usize;
    let mut pcm = vec![0f32; len];
    let _ = env.get_float_array_region(&samples, 0, &mut pcm);
    let text = transcribe(&pcm, lang_mode);
    match env.byte_array_from_slice(text.as_bytes()) {
        Ok(arr) => arr,
        Err(_) => JByteArray::default(),
    }
}
