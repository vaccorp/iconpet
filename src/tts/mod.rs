//! 펫 목소리 — Supertonic 3(Supertone · 코드 MIT, 가중치 OpenRAIL-M) int8 을
//! 이 컴퓨터 안에서 ONNX Runtime 으로 돌린다. 인터넷으로 글을 보내지 않음.
//!
//! · 처음 쓸 때 모델 약 145MB + 실행기(맥 48MB · 윈도우 21MB)를 우리 공개 저장소(mypet-releases 의 voice-1)에서 받음.
//!   원본: 모델 csukuangfj2/sherpa-onnx-supertonic-3-tts-int8-2026-05-11 @cca5a0e6, 실행기 microsoft/onnxruntime 1.32.0.
//!   파일마다 크기·sha256 을 고정해 확인. 받는 동안·실패하면 컴퓨터 기본 목소리로 읽음.
//! · 따로 도는 일꾼 프로세스에서 만들고 틀며, 2분 쉬면 일꾼이 끝나 메모리를 다 돌려줌. CPU 는 코어 절반·많아야 4개.
//! · 차례: 글 다듬기(ko.rs) → 자모로 풀어 번호로 → 길이 예측 → 글 풀기 → 잡음에서 소리 뼈대 5번 다듬기 → 소리로(44.1kHz).
//!   문장마다 만들어 앞 문장이 나오는 동안 다음 문장을 만듦.

mod ko;

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use ort::session::Session;
use ort::value::Tensor;
use serde_json::{json, Value};

use crate::config::{self, log};
use crate::voice::{fetch, ModelFile};

// ================================================================ 목소리

/// (번호, 이름) — 모델 안 목소리 10개
pub const VOICES: [(&str, &str); 10] = [
    ("F1", "여자 1"),
    ("F2", "여자 2"),
    ("F3", "여자 3"),
    ("F4", "여자 4"),
    ("F5", "여자 5"),
    ("M1", "남자 1"),
    ("M2", "남자 2"),
    ("M3", "남자 3"),
    ("M4", "남자 4"),
    ("M5", "남자 5"),
];
/// 컴퓨터 기본 목소리(맥 say · 윈도우 System.Speech)
pub const SYSTEM: &str = "system";

/// 목소리를 고르지 않은 펫은 늘 여자 1(펫 설정에서 바꿈) — "소리는 항상 기본이 여자1번으로"
pub fn default_voice(_character: &str) -> &'static str {
    "F1"
}

pub fn valid_voice(v: &str) -> bool {
    v == SYSTEM || VOICES.iter().any(|(id, _)| *id == v) || system_name(v).is_some()
}

/// 새 목소리 모델(받아야 함)을 쓰는 목소리인가 — 컴퓨터 목소리는 아님
pub fn needs_model(v: &str) -> bool {
    v != SYSTEM && system_name(v).is_none()
}

/// "sys:이름" — 컴퓨터에 깔린 그 목소리(맥 say · 윈도우 System.Speech)
pub fn system_name(v: &str) -> Option<&str> {
    v.strip_prefix("sys:").map(str::trim).filter(|n| !n.is_empty() && n.len() < 200)
}

/// 고를 목소리 목록 [번호, 보일 이름, 묶음] — 새 목소리 10개 · 컴퓨터 기본 · 컴퓨터에 깔린 그 말(지금 앱 언어) 목소리
pub fn voice_list() -> Vec<Value> {
    let mut v: Vec<Value> = VOICES.iter().map(|(id, name)| json!([id, crate::lang::t(name), "ai"])).collect();
    v.push(json!([SYSTEM, crate::lang::t("컴퓨터 기본 목소리"), "sys"]));
    for (n, shown) in crate::voice::system_voices_ready(&crate::lang::voice()) {
        v.push(json!([format!("sys:{n}"), shown, "sys"]));
    }
    v
}

// ================================================================ 받을 파일

macro_rules! rel {
    ($f:literal) => {
        concat!("https://github.com/vaccorp/mypet-releases/releases/download/voice-1/", $f)
    };
}

const MODEL: [ModelFile; 7] = [
    ModelFile { name: "duration_predictor.int8.onnx", url: rel!("duration_predictor.int8.onnx"), size: 3_700_147, sha: "c3eb91414d5ff8a7a239b7fe9e34e7e2bf8a8140d8375ffb14718b1c639325db" },
    ModelFile { name: "text_encoder.int8.onnx", url: rel!("text_encoder.int8.onnx"), size: 36_416_150, sha: "c7befd5ea8c3119769e8a6c1486c4edc6a3bc8365c67621c881bbb774b9902ff" },
    ModelFile { name: "vector_estimator.int8.onnx", url: rel!("vector_estimator.int8.onnx"), size: 78_400_833, sha: "20cd86fa5c6effedfda0e7cffe5b0569ca401c440a0c3a1d72bf39286c0db3fd" },
    ModelFile { name: "vocoder.int8.onnx", url: rel!("vocoder.int8.onnx"), size: 25_991_073, sha: "e923d60f53f95eb1ce235f1dc33ec56d9c057823c96fa6f8acf98f32b0da6152" },
    ModelFile { name: "voice.bin", url: rel!("voice.bin"), size: 517_168, sha: "67d5209b0ee8ce6c74105ffbe12fe6a7628aea3b4ba2fcb308a4a67938a93ce8" },
    ModelFile { name: "unicode_indexer.bin", url: rel!("unicode_indexer.bin"), size: 262_144, sha: "8402ca48e5189a8950138580b0fff64db6f072f24ac07cd54ba8b2fbb9883b30" },
    ModelFile { name: "LICENSE-Supertonic3-OpenRAIL-M.txt", url: rel!("LICENSE-Supertonic3-OpenRAIL-M.txt"), size: 15_007, sha: LICENSE_SHA },
];
const LICENSE_SHA: &str = "0d944a9110fed9a9602d60e0423a272903e7bd21ab060490774efc77c2275e9f";

// 맥은 애플 칩(arm64) 판만 냄(실행기도 arm64)
#[cfg(target_os = "macos")]
const RUNTIME: ModelFile = ModelFile { name: "libonnxruntime.dylib", url: rel!("libonnxruntime.dylib"), size: 47_589_736, sha: "51c5a25a3dfafd74f62f403e6e0dc7881d97c0e627c703a4d9548c5677abc8fd" };
#[cfg(windows)]
const RUNTIME: ModelFile = ModelFile { name: "onnxruntime.dll", url: rel!("onnxruntime.dll"), size: 20_602_168, sha: "348c3d29d6995eee37e3451825eaddb7ea7400be3afda6ca2286b12bc775f042" };
#[cfg(not(any(target_os = "macos", windows)))]
const RUNTIME: ModelFile = ModelFile { name: "libonnxruntime.so", url: "", size: 0, sha: "" };

const RUNTIME_LICENSE: ModelFile =
    ModelFile { name: "LICENSE-onnxruntime.txt", url: rel!("LICENSE-onnxruntime.txt"), size: 1_073, sha: "2f07c72751aed99790b8a4869cf2311df85a860b22ded05fa22803587a48922c" };
#[cfg(target_os = "macos")]
const RUNTIME_NOTICE: ModelFile = ModelFile {
    name: "ThirdPartyNotices-onnxruntime-mac.txt",
    url: rel!("ThirdPartyNotices-onnxruntime-mac.txt"),
    size: 334_795,
    sha: "d8696258afcf9df7827a5e01d6b6d55ee9b461b4e82020f5f48242deb9cc2270",
};
#[cfg(not(target_os = "macos"))]
const RUNTIME_NOTICE: ModelFile = ModelFile {
    name: "ThirdPartyNotices-onnxruntime-win.txt",
    url: rel!("ThirdPartyNotices-onnxruntime-win.txt"),
    size: 341_120,
    sha: "bf8073fd6a112ac2a656bb60799652127e881689e51d37ad20df446cd5188b2d",
};

/// 윈도우: 실행기(onnxruntime.dll)가 쓰는 C++ 런타임(Microsoft 서명, conda-forge vc14_runtime 14.52.37029 에서 꺼냄).
/// 컴퓨터에 없거나 낡아도 되도록 함께 받아 실행기보다 먼저 올림(일꾼 프로세스 안에서만)
#[cfg(windows)]
const VCRT: [ModelFile; 5] = [
    ModelFile { name: "vcruntime140.dll", url: rel!("vcruntime140.dll"), size: 176_488, sha: "eb1ee979bf02324712346e5bdbfc59c785388bc50d18cc2688aae4b0734915a0" },
    ModelFile { name: "vcruntime140_1.dll", url: rel!("vcruntime140_1.dll"), size: 50_544, sha: "a14b4a42a2c6df04d6d53a8340816023d953406f7f3d94996c7cab30c414ff63" },
    ModelFile { name: "msvcp140.dll", url: rel!("msvcp140.dll"), size: 652_136, sha: "59d325227321d52b9a523ea401ce6787a5d59f78229a0ff3a6f124e5d3445685" },
    ModelFile { name: "msvcp140_1.dll", url: rel!("msvcp140_1.dll"), size: 35_696, sha: "1c6522f4d005539109aa040f063659704bfda94a224142f50942573cfbcf7ec9" },
    ModelFile { name: "LICENSE-vcruntime.txt", url: rel!("LICENSE-vcruntime.txt"), size: 7_590, sha: "cf89b37107c22cf8ce21043da1da143087b86ce7fd4556f91c25bc429533807e" },
];

fn dir() -> PathBuf {
    config::data_dir().join("models").join("voice")
}

fn all_files() -> Vec<&'static ModelFile> {
    let mut v: Vec<&ModelFile> = MODEL.iter().collect();
    v.push(&RUNTIME);
    v.push(&RUNTIME_LICENSE);
    v.push(&RUNTIME_NOTICE);
    #[cfg(windows)]
    v.extend(VCRT.iter());
    v
}

/// 앱 자료의 models/voice 폴더에 받아 두는 파일 이름
pub fn file_names() -> Vec<&'static str> {
    all_files().into_iter().map(|f| f.name).collect()
}

/// 다 받아 두었나(크기·확인 표시만 봄 — 빠름)
fn have_all(d: &Path) -> bool {
    all_files().iter().all(|f| {
        d.join(f.name).metadata().is_ok_and(|m| m.len() == f.size) && std::fs::read_to_string(d.join(format!("{}.ok", f.name))).is_ok_and(|s| s.trim() == f.sha)
    })
}

// ================================================================ 상태(받기)

#[derive(Clone, Debug, PartialEq)]
enum St {
    Missing,
    Fetching(u8),
    Ready,
    Failed(String),
}

static STATE: Mutex<Option<St>> = Mutex::new(None);

fn state() -> St {
    let mut g = STATE.lock().unwrap_or_else(|e| e.into_inner());
    g.get_or_insert_with(|| if have_all(&dir()) { St::Ready } else { St::Missing }).clone()
}

fn set_state(s: St) {
    *STATE.lock().unwrap_or_else(|e| e.into_inner()) = Some(s);
}

/// 화면에 보일 상태 { code: missing|download|ready|error, pct, text }
pub fn status() -> Value {
    match state() {
        St::Missing => json!({ "code": "missing", "text": crate::lang::tf("처음 쓸 때 목소리를 한 번 받아요(약 {a0}MB)", &[("a0", &(all_files().iter().map(|f| f.size).sum::<u64>() / 1_000_000))]) }),
        St::Fetching(p) => json!({ "code": "download", "pct": p, "text": crate::lang::tf("목소리 받는 중 {p}% · 다 받을 때까지는 컴퓨터 목소리로 읽어요", &[("p", &p)]) }),
        St::Ready => json!({ "code": "ready", "text": crate::lang::t("이 컴퓨터 안에서 목소리를 만들어요(Supertonic 3)") }),
        St::Failed(e) => json!({ "code": "error", "text": e }),
    }
}

pub fn ready() -> bool {
    state() == St::Ready
}

static FETCH_STOP: AtomicBool = AtomicBool::new(false);

/// 없으면 받기 시작(이미 받는 중이면 그대로). notify: 상태가 바뀔 때마다(퍼센트 포함)
pub fn ensure(notify: impl Fn() + Send + Sync + 'static) {
    {
        let mut g = STATE.lock().unwrap_or_else(|e| e.into_inner());
        let cur = g.get_or_insert_with(|| if have_all(&dir()) { St::Ready } else { St::Missing }).clone();
        if matches!(cur, St::Ready | St::Fetching(_)) {
            return;
        }
        *g = Some(St::Fetching(0));
    }
    notify();
    let r = std::thread::Builder::new().name("voice-fetch".into()).spawn(move || {
        let d = dir();
        let files = all_files();
        let total: u64 = files.iter().map(|f| f.size).sum();
        let mut done: u64 = 0;
        let mut last = 0u8;
        for f in files {
            let base = done;
            let prog = |p: u8| {
                let pct = ((base + f.size * u64::from(p) / 100) * 100 / total.max(1)).min(99) as u8;
                if pct != last {
                    set_state(St::Fetching(pct));
                    notify();
                }
            };
            if let Err(e) = fetch(&d, f, &prog, &FETCH_STOP) {
                log(format!("목소리 받기 실패 {}: {e}", f.name));
                set_state(St::Failed(crate::lang::tf("목소리를 받지 못했어요 · {e}", &[("e", &e)])));
                notify();
                return;
            }
            done += f.size;
            last = (done * 100 / total.max(1)).min(99) as u8;
        }
        log("목소리 다 받음");
        set_state(St::Ready);
        notify();
    });
    if let Err(e) = r {
        log(format!("목소리 받기 실을 못 띄움: {e}"));
        set_state(St::Failed(crate::lang::t("목소리 받기를 시작하지 못했어요").into()));
    }
}

// ================================================================ 만들기

struct Engine {
    dp: Session,
    enc: Session,
    est: Session,
    voc: Session,
    /// 글자 번호(65536칸, 모르는 글자 -1)
    index: Vec<i32>,
    /// 목소리 10개: style_ttl [10,50,256] 다음 style_dp [10,8,16]
    styles: Vec<f32>,
}

const TTL: usize = 50 * 256;
const DP: usize = 8 * 16;
const RATE: u32 = 44_100;
/// 소리 뼈대 한 칸 = 512 × 6 소리 표본, 칸마다 24 × 6 값
const CHUNK: usize = 512 * 6;
const LATENT: usize = 24 * 6;
/// 다듬기 횟수(많을수록 또렷하고 느림)
const STEPS: usize = 5;
const SPEED: f32 = 1.05;

static ENGINE: Mutex<Option<Engine>> = Mutex::new(None);
static ENV: OnceLock<Result<ort::environment::Environment, String>> = OnceLock::new();

fn er(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn threads() -> usize {
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    (cores / 2).clamp(1, 4)
}

fn session(env: &ort::environment::Environment, p: &Path) -> Result<Session, String> {
    // 일이 끝나면 실을 바로 쉬게(기다리며 CPU 를 돌리지 않음)
    let mut b = Session::builder(env)
        .map_err(er)?
        .with_intra_threads(threads())
        .map_err(er)?
        .with_inter_threads(1)
        .map_err(er)?
        .with_intra_op_spinning(false)
        .map_err(er)?
        .with_inter_op_spinning(false)
        .map_err(er)?;
    b.commit_from_file(p).map_err(|e| crate::lang::tf("{a0} 을 못 열었어요: {e}", &[("a0", &(p.file_name().map(|n| n.to_string_lossy()).unwrap_or_default())), ("e", &e)]))
}

fn read_bin(p: &Path, skip: usize) -> Result<Vec<u8>, String> {
    let b = std::fs::read(p).map_err(|e| crate::lang::tf("{a0} 을 못 읽었어요: {e}", &[("a0", &(p.display())), ("e", &e)]))?;
    Ok(b.get(skip..).unwrap_or_default().to_vec())
}

impl Engine {
    fn load(d: &Path) -> Result<Engine, String> {
        // 프로그램 파일이라 올리기 전에 받은 그대로인지 봄 — 다르면 버리고 다시 받게(ENV 밖에서: 거기 담긴 오류는 앱을 끌 때까지 남음)
        #[cfg(windows)]
        if ENV.get().is_none()
            && let Some(f) = VCRT[..4].iter().chain([&RUNTIME]).find(|f| crate::voice::sha256_file(&d.join(f.name)).as_deref() != Some(f.sha))
        {
            log(format!("{} 이 받은 것과 다름 — 다시 받게 지움", f.name));
            let _ = std::fs::remove_file(d.join(format!("{}.ok", f.name)));
            let _ = std::fs::remove_file(d.join(f.name));
            return Err(crate::lang::t("목소리 파일이 달라요 · 다시 받아 주세요").into());
        }
        let env = ENV
            .get_or_init(|| {
                #[cfg(windows)]
                for f in &VCRT[..4] {
                    // 이미 올라간 같은 이름 DLL 을 실행기가 그대로 씀(차례: vcruntime → msvcp)
                    use std::os::windows::ffi::OsStrExt;
                    let w: Vec<u16> = d.join(f.name).as_os_str().encode_wide().chain(std::iter::once(0)).collect();
                    if let Err(e) = unsafe { windows::Win32::System::LibraryLoader::LoadLibraryW(windows::core::PCWSTR(w.as_ptr())) } {
                        log(format!("{} 을 못 올림: {e}", f.name));
                    }
                }
                let lib = d.join(RUNTIME.name);
                ort::init_from(&lib).map_err(|e| crate::lang::tf("목소리 실행기를 못 불러왔어요: {e}", &[("e", &e)]))?.with_name("mypet-voice").build().map_err(er)
            })
            .as_ref()
            .map_err(Clone::clone)?;
        let t = Instant::now();
        let index: Vec<i32> = read_bin(&d.join("unicode_indexer.bin"), 0)?.chunks_exact(4).map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
        let styles: Vec<f32> = read_bin(&d.join("voice.bin"), 48)?.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
        if index.len() != 65_536 || styles.len() != VOICES.len() * (TTL + DP) {
            return Err(crate::lang::t("목소리 파일이 달라요 · 다시 받아 주세요").into());
        }
        let e = Engine {
            dp: session(env, &d.join(MODEL[0].name))?,
            enc: session(env, &d.join(MODEL[1].name))?,
            est: session(env, &d.join(MODEL[2].name))?,
            voc: session(env, &d.join(MODEL[3].name))?,
            index,
            styles,
        };
        log(format!("목소리 불러옴 {:.1}초 · 코어 {}", t.elapsed().as_secs_f32(), threads()));
        Ok(e)
    }

    /// 한 덩어리(문장) → 44.1kHz 소리
    fn infer(&mut self, text: &str, voice: usize, seed: &mut u64) -> Result<Vec<f32>, String> {
        let ids: Vec<i64> = text.chars().map(|c| self.index.get(c as usize).copied().unwrap_or(-1) as i64).filter(|&v| v >= 0).collect();
        let n = ids.len();
        if n < 12 {
            return Ok(Vec::new()); // <ko></ko> 와 마침표뿐
        }
        let ttl = self.styles[voice * TTL..(voice + 1) * TTL].to_vec();
        let dps = VOICES.len() * TTL + voice * DP;
        let dp = self.styles[dps..dps + DP].to_vec();
        let text_ids = Tensor::from_array(([1usize, n], ids)).map_err(er)?;
        let text_mask = Tensor::from_array(([1usize, 1, n], vec![1f32; n])).map_err(er)?;
        let style_dp = Tensor::from_array(([1usize, 8, 16], dp)).map_err(er)?;
        let style_ttl = Tensor::from_array(([1usize, 50, 256], ttl)).map_err(er)?;

        let dur = {
            let out = self.dp.run(ort::inputs! { "text_ids" => &text_ids, "style_dp" => &style_dp, "text_mask" => &text_mask }).map_err(er)?;
            let (_, d) = out["duration"].try_extract_tensor::<f32>().map_err(er)?;
            d.first().copied().unwrap_or(0.0) / SPEED
        };
        if !(0.05..=60.0).contains(&dur) {
            return Err(crate::lang::tf("길이 예측이 이상해요({dur}초)", &[("dur", &format!("{dur:.2}"))]));
        }
        let text_emb = {
            let out = self.enc.run(ort::inputs! { "text_ids" => &text_ids, "style_ttl" => &style_ttl, "text_mask" => &text_mask }).map_err(er)?;
            let (shape, d) = out["text_emb"].try_extract_tensor::<f32>().map_err(er)?;
            let dims: Vec<usize> = shape.iter().map(|&x| x.max(0) as usize).collect();
            Tensor::from_array((dims, d.to_vec())).map_err(er)?
        };
        let wav_len = (dur * RATE as f32) as usize;
        let lat_len = wav_len.div_ceil(CHUNK).max(1);
        let mut xt: Vec<f32> = (0..LATENT * lat_len).map(|_| gauss(seed)).collect();
        let latent_mask = Tensor::from_array(([1usize, 1, lat_len], vec![1f32; lat_len])).map_err(er)?;
        let total = Tensor::from_array(([1usize], vec![STEPS as f32])).map_err(er)?;
        for step in 0..STEPS {
            let cur = Tensor::from_array(([1usize], vec![step as f32])).map_err(er)?;
            let x = Tensor::from_array(([1usize, LATENT, lat_len], xt)).map_err(er)?;
            let out = self
                .est
                .run(ort::inputs! {
                    "noisy_latent" => &x,
                    "text_emb" => &text_emb,
                    "style_ttl" => &style_ttl,
                    "latent_mask" => &latent_mask,
                    "text_mask" => &text_mask,
                    "current_step" => &cur,
                    "total_step" => &total
                })
                .map_err(er)?;
            let (_, d) = out["denoised_latent"].try_extract_tensor::<f32>().map_err(er)?;
            xt = d.to_vec();
        }
        let x = Tensor::from_array(([1usize, LATENT, lat_len], xt)).map_err(er)?;
        let out = self.voc.run(ort::inputs! { "latent" => &x }).map_err(er)?;
        let (_, w) = out["wav_tts"].try_extract_tensor::<f32>().map_err(er)?;
        Ok(w[..wav_len.min(w.len())].to_vec())
    }
}

/// 표준 정규 잡음(xorshift + Box–Muller)
fn gauss(s: &mut u64) -> f32 {
    let mut u = || {
        *s ^= *s << 13;
        *s ^= *s >> 7;
        *s ^= *s << 17;
        ((*s >> 11) as f64 + 0.5) / (1u64 << 53) as f64
    };
    let (a, b) = (u(), u());
    ((-2.0 * a.ln()).sqrt() * (std::f64::consts::TAU * b).cos()) as f32
}

/// 읽을 글 → 모델 글: 한국어는 한글 음절 → 자모(NFKD 와 같음), 다른 말은 NFKD(é → e+´, が → か+゙ — 모델 글자표가 푼 글자만 앎).
/// 모델이 모르는 글자는 infer 가 빼고, `<말>…</말>` 로 감쌈(Supertonic 3 말 꼬리표)
fn prepare(text: &str, lang: &str) -> String {
    let mut s = String::with_capacity(text.len() * 3);
    if lang == "ko" {
        for c in text.chars() {
            let u = c as u32;
            if (0xAC00..=0xD7A3).contains(&u) {
                let i = u - 0xAC00;
                let (l, v, t) = (i / 588, (i % 588) / 28, i % 28);
                s.extend(char::from_u32(0x1100 + l));
                s.extend(char::from_u32(0x1161 + v));
                if t > 0 {
                    s.extend(char::from_u32(0x11A7 + t));
                }
            } else {
                s.push(c);
            }
        }
    } else {
        use unicode_normalization::UnicodeNormalization;
        s.extend(text.nfkd());
    }
    let mut s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    for (a, b) in [(" ,", ","), (" .", "."), (" !", "!"), (" ?", "?")] {
        s = s.replace(a, b);
    }
    if !s.ends_with(['.', '!', '?', ',', '"', '\'', '。', '！', '？', '、', '؟']) {
        s.push('.');
    }
    let lang = if crate::lang::tts_ok(lang) { lang } else { "en" };
    format!("<{lang}>{s}</{lang}>")
}

/// 모델에 넣기 전 글 다듬기 — 한국어만 숫자·영어를 한국어 읽기로(ko.rs). 다른 말은 모델이 숫자를 그 말로 읽음
fn readable(text: &str, lang: &str) -> String {
    if lang == "ko" { ko::read(text) } else { text.to_owned() }
}

/// 문장으로 자르기(한 덩어리 120자 안쪽)
fn sentences(text: &str) -> Vec<String> {
    const MAX: usize = 120;
    let mut out = Vec::new();
    let mut cur = String::new();
    let flush = |cur: &mut String, out: &mut Vec<String>| {
        let t = cur.trim();
        if t.chars().any(char::is_alphanumeric) {
            out.push(t.to_owned());
        }
        cur.clear();
    };
    let chars: Vec<char> = text.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        cur.push(c);
        let end = matches!(c, '.' | '!' | '?' | '。') && chars.get(i + 1).is_none_or(|n| n.is_whitespace());
        if end || (cur.chars().count() >= MAX && (c == ',' || c == ' ')) {
            flush(&mut cur, &mut out);
        }
    }
    flush(&mut cur, &mut out);
    out
}

fn voice_index(v: &str) -> usize {
    VOICES.iter().position(|(id, _)| *id == v).unwrap_or(0)
}

// ================================================================ 일꾼(따로 도는 목소리 프로세스)
//
// 목소리 모델(약 260MB)을 앱 안에 올리면 내려놓아도 맥 메모리 관리자가 자리를 쥐고 있어 앱이 계속 무거워 보임(잼).
// 그래서 같은 실행 파일을 `--voice-worker` 로 하나 더 띄워 거기서 만들고 틀고, 2분 쉬면 일꾼이 스스로 끝남 → 메모리를 확실히 돌려줌.
// 일꾼이 망가져도 앱은 그대로(컴퓨터 목소리로 대신 읽음). 윈도우는 낮은 우선순위·창 없이(platform::prepare_child).

pub const WORKER_ARG: &str = "--voice-worker";
/// 일꾼이 쉬다가 스스로 끝나는 시간
const WORKER_IDLE: Duration = Duration::from_secs(120);

struct Worker {
    child: std::process::Child,
    stdin: Arc<Mutex<std::process::ChildStdin>>,
    rx: std::sync::mpsc::Receiver<String>,
}

/// 지금 일꾼 입구 — 말하는 동안(say 가 일꾼을 쥐고 있어도) 끊기 줄을 넣으려고 따로 둠
static HUSH_TO: Mutex<Option<Arc<Mutex<std::process::ChildStdin>>>> = Mutex::new(None);
/// 일꾼 안: 끊기 줄을 받음 — 만들던 문장·나오던 소리를 바로 그만둠
static HUSHED: AtomicBool = AtomicBool::new(false);
/// 일꾼 안: 지금 나오는 소리 줄(끊으면 비움)
static PLAYING: Mutex<Option<Arc<Mutex<VecDeque<f32>>>>> = Mutex::new(None);
const HUSH_LINE: &str = "stop";

/// 지금 나오는 새 목소리를 바로 멈춤(일꾼을 끄지 않음 — 다음 말이 모델을 다시 읽지 않게)
pub fn hush() {
    let w = HUSH_TO.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if let Some(w) = w {
        use std::io::Write;
        let mut g = w.lock().unwrap_or_else(|e| e.into_inner());
        let _ = writeln!(g, "{HUSH_LINE}").and_then(|()| g.flush());
    }
}

impl Worker {
    fn spawn() -> Result<Worker, String> {
        use std::process::{Command, Stdio};
        let exe = std::env::current_exe().map_err(|e| crate::lang::tf("실행 파일을 못 찾았어요: {e}", &[("e", &e)]))?;
        #[cfg(test)]
        let exe = std::env::var_os("MYPET_WORKER_EXE").map(PathBuf::from).unwrap_or(exe); // 시험: 빌드한 앱을 일꾼으로
        let mut c = Command::new(exe);
        c.arg(WORKER_ARG).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        crate::platform::prepare_child(&mut c);
        let mut child = c.spawn().map_err(|e| crate::lang::tf("목소리 일꾼을 못 띄웠어요: {e}", &[("e", &e)]))?;
        let stdin = Arc::new(Mutex::new(child.stdin.take().ok_or(crate::lang::t("목소리 일꾼 입구가 없어요"))?));
        *HUSH_TO.lock().unwrap_or_else(|e| e.into_inner()) = Some(stdin.clone());
        let out = child.stdout.take().ok_or(crate::lang::t("목소리 일꾼 출구가 없어요"))?;
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::Builder::new()
            .name("voice-worker-out".into())
            .spawn(move || {
                use std::io::BufRead;
                for line in std::io::BufReader::new(out).lines() {
                    let Ok(line) = line else { break };
                    if tx.send(line).is_err() {
                        break;
                    }
                }
            })
            .map_err(|e| crate::lang::tf("목소리 일꾼 실을 못 띄웠어요: {e}", &[("e", &e)]))?;
        Ok(Worker { child, stdin, rx })
    }

    /// 한 번 맡김 → Ok(일꾼의 답) · Err(일꾼이 끝났거나 답이 없음 — 새로 띄워야 함)
    /// keep: 아직 말해도 되나 — 입구를 쥔 채 보고 넣음(끊기 줄이 이 글보다 먼저 들어가 끊기를 놓치는 일이 없게)
    fn ask(&mut self, text: &str, voice: &str, lang: &str, keep: &dyn Fn() -> bool) -> Result<Result<(), String>, String> {
        use std::io::Write;
        let line = json!({ "text": text, "voice": voice, "lang": lang }).to_string();
        {
            let mut g = self.stdin.lock().unwrap_or_else(|e| e.into_inner());
            if !keep() {
                return Ok(Ok(()));
            }
            writeln!(g, "{line}").and_then(|()| g.flush()).map_err(|e| crate::lang::tf("일꾼에게 못 보냄: {e}", &[("e", &e)]))?;
        }
        // 긴 대답도 1분 안쪽 — 넉넉히 기다리고 넘으면 버림
        match self.rx.recv_timeout(Duration::from_secs(150)) {
            Ok(r) if r == "ok" => Ok(Ok(())),
            Ok(r) => Ok(Err(r.strip_prefix("err ").unwrap_or(&r).to_owned())),
            Err(e) => Err(crate::lang::tf("일꾼이 답하지 않음: {e}", &[("e", &e)])),
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// 글을 그 목소리·그 말(lang.rs 코드)로 읽음(다 읽을 때까지 이 실을 붙잡음). 준비가 안 됐거나 못 읽으면 Err — 부른 쪽이 컴퓨터 목소리로
pub fn say(text: &str, voice: &str, lang: &str, keep: &dyn Fn() -> bool) -> Result<(), String> {
    if !ready() {
        return Err(crate::lang::t("목소리를 아직 받지 않았어요").into());
    }
    static W: Mutex<Option<Worker>> = Mutex::new(None);
    let mut g = W.lock().unwrap_or_else(|e| e.into_inner());
    let mut last = String::new();
    // 일꾼이 쉬다가 끝났으면 보내기·답받기가 실패 → 새로 띄워 한 번 더
    for _ in 0..2 {
        if g.is_none() {
            *g = Some(Worker::spawn()?);
        }
        let Some(w) = g.as_mut() else { break };
        match w.ask(text, voice, lang, keep) {
            Ok(r) => return r,
            Err(_) if !keep() => return Ok(()), // 끊김
            Err(e) => {
                last = e;
                *g = None;
            }
        }
    }
    Err(last)
}

/// 일꾼 프로세스(`mypet --voice-worker`): 한 줄 {"text","voice","lang"} 받으면 읽고 "ok" / "err 까닭". 2분 쉬거나 앱이 끝나면 끝
pub fn worker_main() -> ! {
    use std::io::{BufRead, Write};
    use std::sync::mpsc::RecvTimeoutError;
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    let _ = std::thread::Builder::new().name("voice-in".into()).spawn(move || {
        for line in std::io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            if line.trim() == HUSH_LINE {
                // 끊기: 나오던 소리를 비우고, 만들던 문장은 다음 문장 앞에서 그만둠
                HUSHED.store(true, std::sync::atomic::Ordering::SeqCst);
                if let Some(q) = PLAYING.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
                    q.lock().unwrap_or_else(|e| e.into_inner()).clear();
                }
                continue;
            }
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    log(format!("목소리 일꾼 켜짐(pid {})", std::process::id()));
    loop {
        match rx.recv_timeout(WORKER_IDLE) {
            Ok(line) => {
                let v: Value = serde_json::from_str(&line).unwrap_or_default();
                let text = v.get("text").and_then(Value::as_str).unwrap_or_default();
                let voice = v.get("voice").and_then(Value::as_str).unwrap_or("F1");
                let lang = v.get("lang").and_then(Value::as_str).unwrap_or("ko"); // 앱보다 먼저 뜬 예전 일꾼 줄엔 없음 — 그땐 한국어
                let reply = match speak_here(text, voice, lang) {
                    Ok(()) => "ok".to_owned(),
                    Err(e) => format!("err {}", e.replace(['\n', '\r'], " ")),
                };
                let mut o = std::io::stdout().lock();
                if writeln!(o, "{reply}").and_then(|()| o.flush()).is_err() {
                    break; // 앱이 끝남
                }
            }
            Err(RecvTimeoutError::Timeout) => {
                log("목소리 일꾼 끝(2분 쉼)");
                break;
            }
            Err(RecvTimeoutError::Disconnected) => break, // 앱이 끝남
        }
    }
    std::process::exit(0)
}

/// 이 프로세스 안에서 만들고 틀기(일꾼 안에서 부름). 앞 문장이 나오는 동안 다음 문장을 만듦
fn speak_here(text: &str, voice: &str, lang: &str) -> Result<(), String> {
    use std::sync::atomic::Ordering::SeqCst;
    HUSHED.store(false, SeqCst);
    let parts = sentences(&readable(text, lang));
    if parts.is_empty() {
        return Ok(());
    }
    let vi = voice_index(voice);
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1);
    let mut seed = 0x9E37_79B9_7F4A_7C15u64 ^ nanos | 1;
    let mut player: Option<Player> = None;
    let t = Instant::now();
    for (k, p) in parts.iter().enumerate() {
        if HUSHED.load(SeqCst) {
            break;
        }
        let pcm = {
            let mut g = ENGINE.lock().unwrap_or_else(|e| e.into_inner());
            if g.is_none() {
                *g = Some(Engine::load(&dir())?);
            }
            let e = g.as_mut().ok_or(crate::lang::t("목소리를 못 불러왔어요"))?;
            e.infer(&prepare(p, lang), vi, &mut seed)?
        };
        if k == 0 {
            log(format!("목소리 첫 문장 {:.2}초 만에 만듦", t.elapsed().as_secs_f32()));
        }
        if pcm.is_empty() {
            continue;
        }
        if HUSHED.load(SeqCst) {
            break;
        }
        if player.is_none() {
            let pl = Player::open()?;
            *PLAYING.lock().unwrap_or_else(|e| e.into_inner()) = Some(pl.q.clone());
            player = Some(pl);
        }
        if let Some(pl) = player.as_mut() {
            if k > 0 {
                pl.push(&vec![0.0; RATE as usize / 4]); // 문장 사이 0.25초
            }
            pl.push(&pcm);
        }
    }
    if let Some(pl) = player {
        if !HUSHED.load(SeqCst) {
            pl.finish();
        }
        *PLAYING.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
    Ok(())
}

/// 시험용: 글 → 44.1kHz 소리(재생 없이, 이 프로세스 안에서)
#[cfg(test)]
pub fn render(text: &str, voice: &str, lang: &str) -> Result<Vec<f32>, String> {
    let mut g = ENGINE.lock().unwrap_or_else(|e| e.into_inner());
    if g.is_none() {
        *g = Some(Engine::load(&dir())?);
    }
    let e = g.as_mut().ok_or(crate::lang::t("목소리를 못 불러왔어요"))?;
    let mut seed = 0x2545_F491_4F6C_DD1Du64;
    let mut all = Vec::new();
    for p in sentences(&readable(text, lang)) {
        all.extend(e.infer(&prepare(&p, lang), voice_index(voice), &mut seed)?);
        all.extend(std::iter::repeat_n(0.0, RATE as usize / 4));
    }
    Ok(all)
}

// ================================================================ 틀기

/// 기본 스피커로 틀기(장치 빠르기로 맞춤)
struct Player {
    q: Arc<Mutex<VecDeque<f32>>>,
    rate: u32,
    _stream: cpal::Stream,
}

impl Player {
    fn open() -> Result<Player, String> {
        use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
        use cpal::SampleFormat as F;
        let dev = cpal::default_host().default_output_device().ok_or(crate::lang::t("스피커를 찾지 못했어요"))?;
        let cfg = dev.default_output_config().map_err(|e| crate::lang::tf("스피커 설정을 읽지 못했어요: {e}", &[("e", &e)]))?;
        let ch = usize::from(cfg.channels()).max(1);
        let rate = cfg.sample_rate();
        let fmt = cfg.sample_format();
        let conf: cpal::StreamConfig = cfg.into();
        let q: Arc<Mutex<VecDeque<f32>>> = Arc::new(Mutex::new(VecDeque::new()));
        macro_rules! build {
            ($t:ty) => {{
                let q = q.clone();
                dev.build_output_stream::<$t, _, _>(
                    conf.clone(),
                    move |out: &mut [$t], _: &cpal::OutputCallbackInfo| {
                        let mut g = q.lock().unwrap_or_else(|e| e.into_inner());
                        for fr in out.chunks_mut(ch) {
                            let s: $t = cpal::Sample::from_sample(g.pop_front().unwrap_or(0.0));
                            fr.iter_mut().for_each(|x| *x = s);
                        }
                    },
                    |e| log(format!("스피커 오류: {e}")),
                    None,
                )
            }};
        }
        let stream = match fmt {
            F::F32 => build!(f32),
            F::I16 => build!(i16),
            F::I32 => build!(i32),
            F::U16 => build!(u16),
            F::F64 => build!(f64),
            F::I8 => build!(i8),
            F::U8 => build!(u8),
            other => return Err(crate::lang::tf("이 스피커 형식({other})으로는 못 틀어요", &[("other", &format!("{other:?}"))])),
        }
        .map_err(|e| crate::lang::tf("스피커를 열지 못했어요: {e}", &[("e", &e)]))?;
        stream.play().map_err(|e| crate::lang::tf("스피커를 켜지 못했어요: {e}", &[("e", &e)]))?;
        Ok(Player { q, rate, _stream: stream })
    }

    /// 44.1kHz → 장치 빠르기(선형)로 바꿔 넣음
    fn push(&mut self, pcm: &[f32]) {
        let out = resample(pcm, RATE, self.rate);
        self.q.lock().unwrap_or_else(|e| e.into_inner()).extend(out);
    }

    /// 다 나올 때까지 기다림
    fn finish(self) {
        let deadline = Instant::now() + Duration::from_secs(90);
        while Instant::now() < deadline && !HUSHED.load(std::sync::atomic::Ordering::SeqCst) && !self.q.lock().unwrap_or_else(|e| e.into_inner()).is_empty() {
            std::thread::sleep(Duration::from_millis(50));
        }
        std::thread::sleep(Duration::from_millis(200)); // 장치 안에 남은 소리
    }
}

fn resample(pcm: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to || pcm.is_empty() {
        return pcm.iter().map(|s| s.clamp(-1.0, 1.0)).collect();
    }
    let step = f64::from(from) / f64::from(to.max(1));
    let n = ((pcm.len() as f64) / step) as usize;
    (0..n)
        .map(|i| {
            let p = i as f64 * step;
            let a = p as usize;
            let f = (p - a as f64) as f32;
            let x = pcm[a.min(pcm.len() - 1)] * (1.0 - f) + pcm[(a + 1).min(pcm.len() - 1)] * f;
            x.clamp(-1.0, 1.0)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 뒤죽박죽 글에도 멈추지 않음
    #[test]
    fn odd_text() {
        crate::oddtext::each(|s| {
            for lang in ["ko", "en", "ja", "xx"] {
                for one in sentences(&readable(s, lang)) {
                    prepare(&one, lang);
                }
            }
            system_name(s);
        });
    }

    #[test]
    fn jamo() {
        assert_eq!(prepare("한 글", "ko"), "<ko>\u{1112}\u{1161}\u{11AB} \u{1100}\u{1173}\u{11AF}.</ko>");
        assert_eq!(prepare("가?", "ko"), "<ko>\u{1100}\u{1161}?</ko>");
    }

    /// 다른 말: NFKD 로 풀고 그 말 꼬리표(모델 글자표는 é·が 를 모르고 e+´·か+゙ 만 앎)
    #[test]
    fn other_langs() {
        assert_eq!(prepare("Café für dich", "fr"), "<fr>Cafe\u{301} fu\u{308}r dich.</fr>");
        assert_eq!(prepare("がんばって。", "ja"), "<ja>\u{304B}\u{3099}ん\u{306F}\u{3099}って。</ja>");
        assert_eq!(prepare("Hello  , world", "en"), "<en>Hello, world.</en>");
        // 새 목소리 모델에 없는 말(중국어)은 영어 꼬리표 — 부르는 쪽은 컴퓨터 목소리로 돌림(voice.rs)
        assert!(prepare("你好", "zh").starts_with("<en>"));
        // 한국어만 숫자·영어를 한국어 읽기로
        assert_eq!(readable("3 cats", "en"), "3 cats");
        assert_ne!(readable("고양이 3마리", "ko"), "고양이 3마리");
    }

    #[test]
    fn split() {
        assert_eq!(sentences("안녕하세요. 저는 루키예요! 3.5 배요"), vec!["안녕하세요.", "저는 루키예요!", "3.5 배요"]);
        assert!(sentences("  ").is_empty());
        let long = "가나다라마바사 ".repeat(40);
        assert!(sentences(&long).iter().all(|s| s.chars().count() <= 128));
    }

    #[test]
    fn rates() {
        assert_eq!(resample(&[0.0; 441], 44_100, 48_000).len(), 480);
        assert_eq!(resample(&[0.5; 10], 44_100, 44_100), vec![0.5; 10]);
    }

    fn wav(p: &Path, pcm: &[f32], rate: u32) {
        let mut b = Vec::with_capacity(44 + pcm.len() * 2);
        let n = (pcm.len() * 2) as u32;
        b.extend_from_slice(b"RIFF");
        b.extend_from_slice(&(36 + n).to_le_bytes());
        b.extend_from_slice(b"WAVEfmt ");
        b.extend_from_slice(&16u32.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&rate.to_le_bytes());
        b.extend_from_slice(&(rate * 2).to_le_bytes());
        b.extend_from_slice(&2u16.to_le_bytes());
        b.extend_from_slice(&16u16.to_le_bytes());
        b.extend_from_slice(b"data");
        b.extend_from_slice(&n.to_le_bytes());
        for s in pcm {
            b.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
        }
        std::fs::write(p, b).unwrap();
    }

    /// 빈 폴더에서 공개 저장소로 받기 → 확인 → 스피커로 한 문장(MYPET_DATA_DIR 를 빈 폴더로)
    #[test]
    #[ignore]
    fn fetch_and_say() {
        let t = Instant::now();
        ensure(|| {});
        loop {
            match state() {
                St::Ready => break,
                St::Failed(e) => panic!("받기 실패: {e}"),
                _ => std::thread::sleep(Duration::from_millis(500)),
            }
            assert!(t.elapsed() < Duration::from_secs(900), "너무 오래 걸림");
        }
        eprintln!("받기 {:.0}초 · {}", t.elapsed().as_secs_f32(), status());
        let t = Instant::now();
        speak_here("안녕하세요, 저는 루키예요. 오늘 3시에 회의가 있어요.", "F1", "ko").unwrap();
        eprintln!("말하기 {:.1}초(불러오기 포함)", t.elapsed().as_secs_f32());
    }

    /// 앱 쪽 say → 일꾼 프로세스 → 스피커. MYPET_WORKER_EXE=target/release/mypet
    #[test]
    #[ignore]
    fn worker_say() {
        assert!(ready());
        let t = Instant::now();
        say("일꾼이 읽어요. 메모리는 일꾼이 끝나면 돌아와요.", "M2", "ko", &|| true).unwrap();
        eprintln!("첫 번째(일꾼 띄우기 포함) {:.1}초", t.elapsed().as_secs_f32());
        let t = Instant::now();
        say("두 번째 문장이에요.", "F2", "ko", &|| true).unwrap();
        eprintln!("두 번째 {:.1}초", t.elapsed().as_secs_f32());
    }

    /// 실제 목소리 → 말 알아듣기로 되돌려 확인. MYPET_DATA_DIR 아래 models/voice(목소리)·models(말 알아듣기)가 있어야 함
    #[test]
    #[ignore]
    fn round_trip() {
        use transcribe_cpp::{Model, RunOptions, SessionOptions, TimestampKind};
        assert!(ready(), "목소리 파일 없음: {}", dir().display());
        let asr_model = Model::load(&config::data_dir().join("models").join("cohere-transcribe-2.0-nano-Q4_K_M.gguf")).unwrap();
        let mut asr = asr_model.session_with(&SessionOptions { n_threads: 4, ..Default::default() }).unwrap();
        let opts = RunOptions { language: Some("ko".into()), timestamps: TimestampKind::None, ..Default::default() };
        let out = config::data_dir();
        let cases = [
            ("안녕하세요, 저는 루키예요. 오늘 받은 메일 5개를 정리했어요.", "F1"),
            ("내일 오후 3시 30분에 회의가 있어요. 자료는 폴더에 넣어 뒀어요.", "M1"),
            ("Claude 와 ChatGPT 로 일해요. AI 가 PDF 를 읽었어요.", "F3"),
            ("2026년 12월 10일, 할 일이 120개나 남았어요!", "M3"),
        ];
        for (text, voice) in cases {
            let t = Instant::now();
            let pcm = render(text, voice, "ko").unwrap();
            let el = t.elapsed().as_secs_f32();
            let secs = pcm.len() as f32 / RATE as f32;
            wav(&out.join(format!("tts-{voice}.wav")), &pcm, RATE);
            let heard = asr.run(&resample(&pcm, RATE, 16_000), &opts).unwrap().text;
            eprintln!("[{voice}] 소리 {secs:.1}초를 {el:.2}초에 만듦 · 읽을 글: {} · 들은 말: {}", ko::read(text), heard.trim());
            assert!(secs > 1.0);
        }
        // 목소리 10개 들어 보기(한 파일)
        let mut all = Vec::new();
        for (id, name) in VOICES {
            all.extend(render(&format!("안녕하세요. {name} 목소리예요. 오늘도 같이 일해요."), id, "ko").unwrap());
            all.extend(std::iter::repeat_n(0.0, RATE as usize / 2));
        }
        wav(&out.join("tts-voices.wav"), &all, RATE);
    }

    /// 운영체제 언어 따라가기: 그 말로 만든 소리 → 같은 말로 알아듣기. 듣기 모델이 아는 말 목록도 찍음.
    /// MYPET_DATA_DIR 아래 models/voice(목소리)·models(말 알아듣기)가 있어야 함
    #[test]
    #[ignore]
    fn round_trip_langs() {
        use transcribe_cpp::{Model, RunOptions, SessionOptions, TimestampKind};
        assert!(ready(), "목소리 파일 없음: {}", dir().display());
        let asr_model = Model::load(&config::data_dir().join("models").join("cohere-transcribe-2.0-nano-Q4_K_M.gguf")).unwrap();
        let langs = asr_model.capabilities().unwrap().languages;
        eprintln!("듣기 모델이 아는 말 {}개: {}", langs.len(), langs.join(", "));
        for (c, ..) in crate::lang::LANGS {
            assert!(langs.iter().any(|l| l == c), "듣기 모델이 {c} 를 모름");
        }
        let mut asr = asr_model.session_with(&SessionOptions { n_threads: 4, ..Default::default() }).unwrap();
        let out = config::data_dir();
        for (lang, ..) in crate::lang::LANGS.iter().filter(|l| crate::lang::tts_ok(l.0)) {
            let text = crate::lang::sample(lang, "Looky").unwrap_or_else(|| "안녕하세요, 저는 루키예요. 이 목소리로 대답할게요.".into());
            let pcm = render(&text, "F1", lang).unwrap();
            let secs = pcm.len() as f32 / RATE as f32;
            wav(&out.join(format!("tts-{lang}.wav")), &pcm, RATE);
            let opts = RunOptions { language: Some((*lang).into()), timestamps: TimestampKind::None, ..Default::default() };
            let heard = asr.run(&resample(&pcm, RATE, 16_000), &opts).unwrap().text;
            eprintln!("[{lang}] 소리 {secs:.1}초 · 읽을 글: {text} · 들은 말: {}", heard.trim());
            assert!(secs > 1.0, "{lang}: 소리가 너무 짧음");
        }
    }
}
