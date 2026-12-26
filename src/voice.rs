//! 말로 부르기 — 마이크에 "루키야 나 심심해" 하면 그 펫(AI 세션)에게 그 말이 감.
//!
//! · 알아듣기는 이 컴퓨터 안에서만: transcribe.cpp(MIT) 위에 Silero VAD(말소리 찾기, MIT) +
//!   Cohere Transcribe 2 nano Q4_K_M(한국어 포함 14개 말, Apache-2.0).
//!   모델은 처음 켤 때 Hugging Face 에서 받음(판 고정·sha256 확인) → data_dir/models. 약 335MB, 한 번만.
//! · 들은 말은 펫 이름이 불렸을 때만 그 펫에게 감. 그 밖의 말은 버리고 기록에도 남기지 않음.
//! · 듣는 말·대답 소리 말은 앱 언어(운영체제 따라가기, lang.rs). 컴퓨터 목소리: 맥 say · 윈도우 System.Speech 의 그 말 목소리. 말하는 동안 마이크는 쉼.

use std::collections::VecDeque;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::config::{self, log};

// ================================================================ 모델 파일

pub(crate) struct ModelFile {
    pub name: &'static str,
    pub url: &'static str,
    pub size: u64,
    pub sha: &'static str,
}

/// 말 → 글(한국어 FLEURS 글자 오류 약 4.8%, 335MB)
const ASR: ModelFile = ModelFile {
    name: "cohere-transcribe-2.0-nano-Q4_K_M.gguf",
    url: "https://huggingface.co/handy-computer/cohere-transcribe-2.0-nano-gguf/resolve/e964315c3683c5c767418452ccce0819f455ac11/cohere-transcribe-2.0-nano-Q4_K_M.gguf",
    size: 334_728_224,
    sha: "96685bb54510d43e6cd7c729d02931a232466721cc4de3cec5d5d4f3438bcf81",
};
/// 말소리 찾기(32ms 마다 말일 확률)
const VAD: ModelFile = ModelFile {
    name: "silero-vad-v6.2-F32.gguf",
    url: "https://huggingface.co/handy-computer/silero-vad-v6.2-gguf/resolve/a9b2d61c20ae4ddf3644edb34969e8185a485448/silero-vad-v6.2-F32.gguf",
    size: 1_241_056,
    sha: "0d871a800c420fdd5d1b17a3aea4296d1c39608f0ff4a9295eb76457eb1c88e6",
};
const RATE: usize = 16_000;

/// 앱 자료의 models 폴더에 받아 두는 파일 이름
pub fn file_names() -> Vec<&'static str> {
    vec![ASR.name, VAD.name]
}

// ================================================================ 밖으로 알리는 것

#[derive(Debug)]
pub enum Event {
    State(State),
    /// 한 마디를 알아들음(글)
    Heard(String),
    /// 말소리가 들리기 시작함(true) · 끝났는데 알아들은 글이 없음(false) — 듣는 표시(말풍선)를 맞추려고
    Speech(bool),
    /// 소리로 대답하지 못함(그 펫, 까닭)
    SpeakFail(String, String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    Off,
    /// 모델 받는 중(%)
    Download(u8),
    Loading,
    Listening,
    /// 듣고는 있지만 소리가 안 들어옴(마이크 권한 등)
    Silent,
    Failed(String),
}

impl State {
    /// 설정 화면에 보일 상태
    pub fn json(&self) -> Value {
        match self {
            State::Off => json!({ "code": "off", "text": "" }),
            State::Download(p) => json!({ "code": "download", "pct": p, "text": crate::lang::tf("말 알아듣기 받는 중 {p}% · 약 335MB, 한 번만 받아요", &[("p", &p)]) }),
            State::Loading => json!({ "code": "loading", "text": crate::lang::t("말 알아듣기 준비 중") }),
            State::Listening => json!({ "code": "on", "text": crate::lang::t("듣는 중 · 펫 이름을 부르고 말해 보세요(\"루키야, 나 심심해\")") }),
            State::Silent => json!({ "code": "warn", "text": silent_hint() }),
            State::Failed(m) => json!({ "code": "error", "text": m }),
        }
    }
}

#[cfg(target_os = "macos")]
fn silent_hint() -> &'static str {
    crate::lang::t("마이크 소리가 안 들어와요 · 시스템 설정 › 개인정보 보호 및 보안 › 마이크에서 mypet 을 켜 주세요")
}
#[cfg(not(target_os = "macos"))]
fn silent_hint() -> &'static str {
    crate::lang::t("마이크 소리가 안 들어와요 · 설정 › 개인 정보 › 마이크에서 데스크톱 앱 마이크 사용을 켜 주세요")
}

// ================================================================ 듣기 실

/// 듣는 실 하나. 버리면 실이 스스로 끝남
pub struct Voice {
    stop: Arc<AtomicBool>,
    mute: Arc<AtomicBool>,
}

/// 실이 둘 겹치지 않게(껐다 바로 켜면 앞 실이 끝날 때까지 기다림 — 같은 파일을 둘이 받지 않게)
static WORKER: Mutex<()> = Mutex::new(());

impl Voice {
    pub fn start(send: impl Fn(Event) + Send + Sync + 'static) -> Voice {
        let stop = Arc::new(AtomicBool::new(false));
        let mute = Arc::new(AtomicBool::new(false));
        let (st, mu) = (stop.clone(), mute.clone());
        let r = std::thread::Builder::new().name("voice".into()).spawn(move || {
            let _one = WORKER.lock().unwrap_or_else(|e| e.into_inner());
            if st.load(Ordering::Relaxed) {
                return;
            }
            let r = listen(&send, &st, &mu);
            if st.load(Ordering::Relaxed) {
                return;
            }
            if let Err(e) = r {
                log(format!("말로 부르기 멈춤: {e}"));
                send(Event::State(State::Failed(e)));
            }
        });
        if let Err(e) = r {
            log(format!("말로 부르기 실을 못 띄움: {e}"));
        }
        Voice { stop, mute }
    }

    /// 대답을 소리로 읽는 동안 마이크를 쉬게 할 깃발
    pub fn mute_flag(&self) -> Arc<AtomicBool> {
        self.mute.clone()
    }
}

impl Drop for Voice {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn listen(send: &(dyn Fn(Event) + Send + Sync), stop: &AtomicBool, mute: &AtomicBool) -> Result<(), String> {
    use transcribe_cpp::{Model, RunOptions, TimestampKind};

    cpu_ok()?;
    let dir = config::data_dir().join("models");
    let vad_path = fetch(&dir, &VAD, &|_| {}, stop)?;
    let asr_path = fetch(&dir, &ASR, &|p| send(Event::State(State::Download(p))), stop)?;
    if stop.load(Ordering::Relaxed) {
        return Ok(());
    }
    send(Event::State(State::Loading));
    transcribe_cpp::disable_logging();
    let t = Instant::now();
    let vad_model = Model::load(&vad_path).map_err(|e| crate::lang::tf("말소리 찾기 모델을 못 열었어요: {e}", &[("e", &e)]))?;
    let frame = vad_model.vad_info().map(|i| i.frame_samples as usize).unwrap_or(512).clamp(64, 4096);
    let mut vad = vad_model.vad_session_with(&transcribe_cpp::VadSessionOptions { n_threads: 1 }).map_err(|e| crate::lang::tf("말소리 찾기를 못 시작했어요: {e}", &[("e", &e)]))?;
    let asr_model = Model::load(&asr_path).map_err(|e| crate::lang::tf("말 알아듣기 모델을 못 열었어요: {e}", &[("e", &e)]))?;
    // CPU 를 다 쓰지 않게: 코어 절반, 많아야 4개(다른 앱이 느려지지 않게)
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    let so = transcribe_cpp::SessionOptions { n_threads: (cores / 2).clamp(1, 4) as i32, ..Default::default() };
    let mut asr = asr_model.session_with(&so).map_err(|e| crate::lang::tf("말 알아듣기를 못 시작했어요: {e}", &[("e", &e)]))?;
    // 듣는 말 = 앱 언어(운영체제 따라가기 — lang.rs). 모델이 모르는 말이면 영어
    let known = asr_model.capabilities().map(|c| c.languages).unwrap_or_default();
    let want = crate::lang::voice();
    let lang = if known.is_empty() { want } else { crate::lang::pick(&want, &[], &known.iter().map(String::as_str).collect::<Vec<_>>()) };
    let opts = RunOptions { language: Some(lang.clone()), timestamps: TimestampKind::None, ..Default::default() };
    // 한 번 미리 돌려 둠(맥 Metal 준비가 첫 말에서 늦지 않게)
    let _ = asr.run(&vec![0.0; RATE / 2], &opts);
    log(format!("말로 부르기 준비 {:.1}초 · 듣는 말 {lang}", t.elapsed().as_secs_f32()));
    if stop.load(Ordering::Relaxed) {
        return Ok(());
    }

    let (tx, rx) = mpsc::channel::<Vec<f32>>();
    // 시험용: MYPET_VOICE_WAV 가 있으면 마이크 대신 그 WAV(16kHz 모노 16비트)를 흘려 넣음
    let (_stream, in_rate) = match std::env::var_os("MYPET_VOICE_WAV") {
        Some(p) => (None, feed_wav(&PathBuf::from(p), tx)?),
        None => {
            let (s, r) = open_mic(tx)?;
            (Some(s), r)
        }
    };
    send(Event::State(State::Listening));
    let mut rs = Resampler::new(in_rate);
    let mut seg = Segmenter::new(frame);
    let mut pend: Vec<f32> = Vec::new();
    let mut zero_since: Option<Instant> = None;
    let mut silent = false;
    let mut muted = false;
    while !stop.load(Ordering::Relaxed) {
        let chunk = match rx.recv_timeout(Duration::from_millis(200)) {
            Ok(c) => c,
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(mpsc::RecvTimeoutError::Disconnected) => return Err(crate::lang::t("마이크가 끊겼어요 · 끄고 다시 켜 주세요").into()),
        };
        // 소리가 통째로 0 이면 권한이 없는 것(맥은 막혀도 0 을 보냄) — 들어오면 다시 듣는 중
        if chunk.iter().all(|s| *s == 0.0) {
            let since = *zero_since.get_or_insert_with(Instant::now);
            if !silent && since.elapsed() > Duration::from_secs(4) {
                silent = true;
                send(Event::State(State::Silent));
            }
        } else {
            zero_since = None;
            if silent {
                silent = false;
                send(Event::State(State::Listening));
            }
        }
        if mute.load(Ordering::Relaxed) {
            if !muted {
                muted = true;
                if seg.on {
                    send(Event::Speech(false));
                }
                seg.reset();
                vad.stream_reset();
                pend.clear();
            }
            continue;
        }
        muted = false;
        rs.push(&chunk, &mut pend);
        let mut at = 0;
        while pend.len() - at >= frame {
            let fr = &pend[at..at + frame];
            at += frame;
            let p = vad.stream_feed(fr).ok().and_then(|r| r.probs.last().copied()).unwrap_or(0.0);
            let was = seg.on;
            let Some(utt) = seg.push(fr, p) else {
                if was != seg.on {
                    send(Event::Speech(seg.on)); // 시작 · 너무 짧아 버림
                }
                continue;
            };
            match asr.run(&utt, &opts) {
                Ok(t) => {
                    let text = t.text.trim();
                    if text.is_empty() {
                        send(Event::Speech(false));
                    } else {
                        send(Event::Heard(text.to_owned()));
                    }
                }
                Err(e) => {
                    log(format!("말 알아듣기 실패: {e}"));
                    send(Event::Speech(false));
                }
            }
        }
        pend.drain(..at);
    }
    Ok(())
}

/// 윈도우 x64 판은 AVX2·FMA 로 빌드함(교차 빌드라 CPU 를 골라 둠) — 없는 CPU 에선 켜지 않고 까닭을 말함
fn cpu_ok() -> Result<(), String> {
    #[cfg(all(windows, target_arch = "x86_64"))]
    if !(std::arch::is_x86_feature_detected!("avx2") && std::arch::is_x86_feature_detected!("fma")) {
        return Err(crate::lang::t("이 PC 의 CPU(AVX2 없음)로는 말 알아듣기를 못 써요").into());
    }
    Ok(())
}

// ================================================================ 모델 받기

/// 받아 두었으면 그 자리, 없으면 curl 로 받고(이어 받기) 크기·sha256 확인
pub(crate) fn fetch(dir: &Path, f: &ModelFile, progress: &dyn Fn(u8), stop: &AtomicBool) -> Result<PathBuf, String> {
    let path = dir.join(f.name);
    let ok = dir.join(format!("{}.ok", f.name));
    if path.metadata().is_ok_and(|m| m.len() == f.size) && fs::read_to_string(&ok).is_ok_and(|s| s.trim() == f.sha) {
        return Ok(path);
    }
    crate::config::make_dir(dir).map_err(|e| crate::lang::tf("모델 폴더를 못 만들었어요: {e}", &[("e", &e)]))?;
    let part = dir.join(format!("{}.part", f.name));
    if part.metadata().is_ok_and(|m| m.len() > f.size) {
        let _ = fs::remove_file(&part);
    }
    if part.metadata().map(|m| m.len()).unwrap_or(0) < f.size {
        log(format!("모델 받기: {}", f.name));
        let mut c = Command::new(crate::update::curl());
        c.args(["-fsSL", "--retry", "3", "--connect-timeout", "20", "-C", "-", "-o"]).arg(&part).arg(f.url);
        let (mut child, _listed) = crate::update::start_curl(&mut c)?;
        let mut last = u8::MAX;
        loop {
            if stop.load(Ordering::Relaxed) {
                let _ = child.kill();
                let _ = child.wait();
                return Err("멈춤".into());
            }
            match child.try_wait() {
                Ok(Some(st)) if st.success() => break,
                Ok(Some(st)) => return Err(crate::lang::tf("{a0} 을 받지 못했어요(인터넷 확인 · curl {st}) · 다시 하면 이어 받아요", &[("a0", &(f.name)), ("st", &st)])),
                Ok(None) => {}
                Err(e) => return Err(crate::lang::tf("받기를 지켜보지 못했어요: {e}", &[("e", &e)])),
            }
            let got = part.metadata().map(|m| m.len()).unwrap_or(0);
            let pct = (got.saturating_mul(100) / f.size.max(1)).min(99) as u8;
            if pct != last {
                last = pct;
                progress(pct);
            }
            std::thread::sleep(Duration::from_millis(300));
        }
    }
    let got = part.metadata().map(|m| m.len()).unwrap_or(0);
    if got != f.size || sha256_file(&part).as_deref() != Some(f.sha) {
        let _ = fs::remove_file(&part);
        return Err(crate::lang::tf("받은 파일({a0})이 달라요 · 다시 하면 새로 받아요", &[("a0", &(f.name))]));
    }
    fs::rename(&part, &path).map_err(|e| crate::lang::tf("모델을 제자리에 못 두었어요: {e}", &[("e", &e)]))?;
    let _ = fs::write(&ok, f.sha);
    progress(100);
    Ok(path)
}

pub(crate) fn sha256_file(p: &Path) -> Option<String> {
    use sha2::{Digest, Sha256};
    let mut f = fs::File::open(p).ok()?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Some(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

// ================================================================ 마이크

fn open_mic(tx: mpsc::Sender<Vec<f32>>) -> Result<(cpal::Stream, u32), String> {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::SampleFormat as F;
    let host = cpal::default_host();
    let dev = host.default_input_device().ok_or(crate::lang::t("마이크를 찾지 못했어요"))?;
    let cfg = dev.default_input_config().map_err(|e| crate::lang::tf("마이크 설정을 읽지 못했어요: {e}", &[("e", &e)]))?;
    let ch = usize::from(cfg.channels()).max(1);
    let rate = cfg.sample_rate();
    let fmt = cfg.sample_format();
    let conf: cpal::StreamConfig = cfg.into();
    macro_rules! build {
        ($t:ty) => {{
            let tx = tx.clone();
            dev.build_input_stream::<$t, _, _>(
                conf.clone(),
                move |d: &[$t], _: &cpal::InputCallbackInfo| {
                    let _ = tx.send(mono(d, ch));
                },
                |e| log(format!("마이크 오류: {e}")),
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
        other => return Err(crate::lang::tf("이 마이크 형식({other})은 못 받아요", &[("other", &format!("{other:?}"))])),
    }
    .map_err(|e| crate::lang::tf("마이크를 열지 못했어요: {e} · {hint}", &[("e", &e), ("hint", &silent_hint())]))?;
    stream.play().map_err(|e| crate::lang::tf("마이크를 켜지 못했어요: {e}", &[("e", &e)]))?;
    log(format!("마이크 {rate}Hz {ch}채널 {fmt:?}"));
    Ok((stream, rate))
}

/// 시험용 — WAV 를 실시간 빠르기로 흘려 보냄(앞뒤에 1.5초 작은 잡음)
fn feed_wav(p: &Path, tx: mpsc::Sender<Vec<f32>>) -> Result<u32, String> {
    let raw = fs::read(p).map_err(|e| format!("시험 WAV 를 못 읽었어요: {e}"))?;
    let at = raw.windows(4).position(|w| w == b"data").ok_or("WAV 가 아니에요")? + 8;
    let pcm: Vec<f32> = raw[at..].chunks_exact(2).map(|b| f32::from(i16::from_le_bytes([b[0], b[1]])) / 32768.0).collect();
    let hiss = |n: usize| (0..n).map(|i| if i % 2 == 0 { 1e-4 } else { -1e-4 }).collect::<Vec<f32>>();
    let mut all = hiss(RATE * 3 / 2);
    all.extend(pcm);
    all.extend(hiss(RATE * 3 / 2));
    log(format!("시험 WAV 넣기 {:.1}초", all.len() as f32 / RATE as f32));
    std::thread::spawn(move || {
        for c in all.chunks(RATE / 50) {
            if tx.send(c.to_vec()).is_err() {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        // 다 넣은 뒤엔 조용한 잡음만(끊긴 것으로 보지 않게)
        while tx.send(hiss(RATE / 50)).is_ok() {
            std::thread::sleep(Duration::from_millis(20));
        }
    });
    Ok(RATE as u32)
}

fn mono<T>(d: &[T], ch: usize) -> Vec<f32>
where
    T: cpal::Sample,
    f32: cpal::FromSample<T>,
{
    d.chunks(ch).map(|f| f.iter().map(|s| s.to_sample::<f32>()).sum::<f32>() / f.len() as f32).collect()
}

/// 마이크 빠르기 → 16kHz(내릴 땐 한 칸 평균, 올릴 땐 선형)
struct Resampler {
    step: f64,
    pos: f64,
    buf: Vec<f32>,
}

impl Resampler {
    fn new(rate: u32) -> Self {
        Self { step: f64::from(rate.max(1)) / RATE as f64, pos: 0.0, buf: Vec::new() }
    }

    fn push(&mut self, input: &[f32], out: &mut Vec<f32>) {
        if (self.step - 1.0).abs() < 1e-9 {
            out.extend_from_slice(input);
            return;
        }
        self.buf.extend_from_slice(input);
        let n = self.buf.len() as f64;
        if self.step > 1.0 {
            while self.pos + self.step <= n {
                let a = self.pos as usize;
                let b = ((self.pos + self.step) as usize).clamp(a + 1, self.buf.len());
                out.push(self.buf[a..b].iter().sum::<f32>() / (b - a) as f32);
                self.pos += self.step;
            }
        } else {
            while self.pos + 1.0 < n {
                let i = self.pos as usize;
                let f = (self.pos - i as f64) as f32;
                out.push(self.buf[i] * (1.0 - f) + self.buf[i + 1] * f);
                self.pos += self.step;
            }
        }
        let used = (self.pos.floor() as usize).min(self.buf.len());
        self.buf.drain(..used);
        self.pos -= used as f64;
    }
}

// ================================================================ 한 마디 자르기

/// 말 시작 앞 0.3초를 붙이고, 0.7초 조용하면 한 마디 끝(최대 20초)
struct Segmenter {
    frame: usize,
    pre: VecDeque<Vec<f32>>,
    seg: Vec<f32>,
    on: bool,
    speech: usize,
    quiet: usize,
}

const P_ON: f32 = 0.5;
const P_OFF: f32 = 0.35;

impl Segmenter {
    fn new(frame: usize) -> Self {
        Self { frame, pre: VecDeque::new(), seg: Vec::new(), on: false, speech: 0, quiet: 0 }
    }

    fn frames(&self, ms: usize) -> usize {
        (ms * RATE / 1000).div_ceil(self.frame)
    }

    fn reset(&mut self) {
        self.pre.clear();
        self.seg.clear();
        self.on = false;
        self.speech = 0;
        self.quiet = 0;
    }

    /// 한 칸(frame)과 그 칸이 말일 확률 → 한 마디가 끝나면 그 소리
    fn push(&mut self, fr: &[f32], p: f32) -> Option<Vec<f32>> {
        if !self.on {
            if p >= P_ON {
                self.on = true;
                self.seg = self.pre.drain(..).flatten().collect();
                self.seg.extend_from_slice(fr);
                self.speech = 1;
                self.quiet = 0;
            } else {
                self.pre.push_back(fr.to_vec());
                while self.pre.len() > self.frames(300) {
                    self.pre.pop_front();
                }
            }
            return None;
        }
        self.seg.extend_from_slice(fr);
        if p >= P_ON {
            self.speech += 1;
            self.quiet = 0;
        } else if p < P_OFF {
            self.quiet += 1;
        }
        if self.quiet < self.frames(700) && self.seg.len() < 20 * RATE {
            return None;
        }
        // 끝 — 뒤의 조용한 부분은 0.2초만 남김
        let cut = self.quiet.saturating_sub(self.frames(200)) * self.frame;
        let mut s = std::mem::take(&mut self.seg);
        s.truncate(s.len().saturating_sub(cut));
        let enough = self.speech >= self.frames(250);
        self.on = false;
        self.speech = 0;
        self.quiet = 0;
        enough.then_some(s)
    }
}

// ================================================================ 이름 부르기 찾기
//
// 알아듣기는 펫 이름을 모름(코헤어는 낱말 목록을 못 받음) — 그래서 글자가 아니라 소리로 맞춤("복댕아"처럼 줄여 부르거나
// "루키"를 우리말 소리로 불러도 알아듣게):
// · 비슷한 소리는 가깝게(ㄱ·ㅋ·ㄲ 같음, ㄹ·ㄴ, ㅗ·ㅜ, ㅐ·ㅔ …), 받침이 뒷소리로 넘어가도 같게(룩이 = 루키), 로마자도 소리로(Rookie = 루키)
// · "복댕이" 처럼 받침 뒤 "이" 로 끝나는 이름은 "복댕아" 로도
// · 이름 뒤에 토씨("루키가 그랬어")가 붙으면 부른 게 아님. 이름만 말할 땐("루키, 날씨 어때") 더 똑같아야 함

/// 이름 뒤에 붙는 부르는 말("루키야", "냥키아", "멍키씨")
const CALLS: [&str; 9] = ["", "야", "아", "이", "이야", "여", "이여", "씨", "님"];
/// 받침 뒤 "이" 로 끝나는 이름에서 "이" 를 뗀 꼴 뒤에 붙는 말("복댕아")
const STEM_CALLS: [&str; 3] = ["", "아", "야"];
/// 그 꼴이 ㅇ받침으로 끝나면 "아" 가 "가" 로 들림("복댕아" → "복대가")
const STEM_CALLS_NG: [&str; 4] = ["", "아", "야", "가"];
/// 이름 뒤에 붙으면 부른 게 아니라 이름을 말한 것("루키가 그랬어", "냥키는 자")
const PARTICLES: [&str; 16] = ["가", "는", "은", "를", "을", "도", "랑", "의", "께", "만", "한테", "에게", "하고", "처럼", "보다", "이랑"];
const PUNCT: &[char] = &[',', '.', '!', '?', '~', '…', '·', '"', '\'', '「', '」'];

/// 말 앞쪽(세 낱말 안)에서 펫 이름을 찾음 → (펫 번호, 이름 뒤 말). 알아듣기가 소리를 조금 틀려도(냥키 → 양키, 루키 → 로키) 맞춤
pub fn wake(text: &str, names: &[String]) -> Option<(usize, String)> {
    find_call(text, names, true).or_else(|| literal_call(text, names))
}

/// 한글·로마자가 아닌 글자로 지은 이름(ルキ·小白·Τάκη — 앱 언어가 그 말일 때) — 소리 부호로 못 바꾸니
/// 말 앞쪽(앞에 낱말 하나까지 — "Hey ルキ")에 그 글자 그대로 있으면 부른 것. 띄어 쓰지 않는 말은 이름 바로 뒤부터가 할 말
fn literal_call(text: &str, names: &[String]) -> Option<(usize, String)> {
    const MORE_PUNCT: &str = "、，。：:！？；;";
    // 소문자로 바꿔도 글자마다 길이가 같을 때만(그리스·키릴 대소문자) 소문자로 견줌 — 그래야 찾은 자리로 원래 글을 자를 수 있음
    let fold = text.chars().all(|c| c.to_lowercase().map(char::len_utf8).sum::<usize>() == c.len_utf8());
    let low = if fold { text.to_lowercase() } else { String::new() };
    let hay = if fold { low.as_str() } else { text };
    let mut best: Option<(usize, usize, usize)> = None; // (찾은 자리, 펫 번호, 이름 끝)
    for (i, n) in names.iter().enumerate() {
        let n: String = n.chars().filter(|c| !c.is_whitespace()).collect();
        let n = if fold { n.to_lowercase() } else { n };
        if n.is_empty() || !sound(&n).is_empty() {
            continue; // 한글·로마자가 든 이름은 find_call 이 맡음
        }
        let Some(at) = hay.find(&n) else { continue };
        let before = &hay[..at];
        if before.split_whitespace().count() > 1 || before.trim().chars().count() > 6 {
            continue;
        }
        if best.is_none_or(|b| at < b.0) {
            best = Some((at, i, at + n.len()));
        }
    }
    let (_, i, end) = best?;
    let rest = text.get(end..)?.trim_start_matches(|c: char| c.is_whitespace() || PUNCT.contains(&c) || MORE_PUNCT.contains(c)).trim_end();
    Some((i, rest.to_owned()))
}

/// bare_strict: 이름만(부르는 말 없이) 말한 것은 더 똑같아야 맞음 — 말로 부를 땐 켬, AI 가 적은 이름을 맞출 땐 끔
fn find_call(text: &str, names: &[String], bare_strict: bool) -> Option<(usize, String)> {
    let mut words: Vec<(usize, usize)> = Vec::new();
    let mut start = None;
    for (i, c) in text.char_indices() {
        if c.is_whitespace() {
            if let Some(s) = start.take() {
                words.push((s, i));
            }
        } else if start.is_none() {
            start = Some(i);
        }
    }
    if let Some(s) = start {
        words.push((s, text.len()));
    }
    let names: Vec<String> = names.iter().map(|n| n.chars().filter(|c| !c.is_whitespace()).collect()).collect();
    let mut best: Option<((u32, usize, std::cmp::Reverse<usize>), usize)> = None; // ((어긋남, 낱말 번호, 끝 자리), 펫 번호)
    for wi in 0..words.len().min(3) {
        // 낱말 하나, 또는 짧은 두 낱말을 붙여서("루키 야", "복 댕이야")
        for span in 1..=2 {
            let Some(&(_, e)) = words.get(wi + span - 1) else { break };
            let raw: String = text[words[wi].0..e].split_whitespace().map(|w| w.trim_matches(PUNCT)).collect();
            if raw.is_empty() || (span == 2 && raw.chars().count() > 6) {
                continue;
            }
            let w = sound(&raw);
            for (ni, n) in names.iter().enumerate() {
                if n.is_empty() {
                    continue;
                }
                for (form, tails) in call_forms(n) {
                    // 토씨로 끝나면 부른 게 아님 — 이름이 그 글자로 끝나거나, 그 꼴의 부르는 말이면 괜찮음("복대가")
                    if PARTICLES.iter().any(|p| raw.ends_with(p) && !n.ends_with(p) && !tails.contains(p)) || (tails.contains(&"가") && raw.ends_with("이가")) {
                        continue;
                    }
                    let Some(d) = call_dist(&w, &sound(&form), tails, bare_strict) else { continue };
                    let key = ((d * 100.0).round() as u32, wi, std::cmp::Reverse(e));
                    if best.as_ref().is_none_or(|b| key < b.0) {
                        best = Some((key, ni));
                    }
                }
            }
        }
    }
    let ((_, _, std::cmp::Reverse(end)), ni) = best?;
    let rest = text[end..].trim_start_matches(|c: char| c.is_whitespace() || PUNCT.contains(&c)).trim_end();
    Some((ni, rest.to_owned()))
}

/// 이름을 부르는 꼴과 그 뒤에 붙는 말: 이름 그대로 + CALLS, 받침 뒤 "이" 로 끝나면 "이" 뗀 꼴 + STEM_CALLS
fn call_forms(name: &str) -> Vec<(String, &'static [&'static str])> {
    let mut v: Vec<(String, &'static [&'static str])> = vec![(name.to_owned(), &CALLS)];
    let cs: Vec<char> = name.chars().collect();
    if cs.len() >= 2 && cs[cs.len() - 1] == '이' {
        let u = cs[cs.len() - 2] as u32;
        if (0xAC00..=0xD7A3).contains(&u) && (u - 0xAC00) % 28 != 0 {
            let tails: &'static [&'static str] = if (u - 0xAC00) % 28 == 21 { &STEM_CALLS_NG } else { &STEM_CALLS };
            v.push((cs[..cs.len() - 1].iter().collect(), tails));
        }
    }
    v
}

/// 들은 낱말(소리) = 이름 꼴 + 부르는 말 → 어긋남. 부르는 말은 거의 똑같아야(ㅎ·ㅑ 정도), 이름만이면 더 엄하게
fn call_dist(w: &[u8], form: &[u8], tails: &[&str], bare_strict: bool) -> Option<f32> {
    if form.is_empty() {
        return None;
    }
    let lim = limit(form);
    let mut best: Option<f32> = None;
    for t in tails {
        let tc = sound(t);
        for j in 0..=w.len() {
            let dt = sound_dist(&w[j..], &tc);
            if dt > 0.4 {
                continue;
            }
            let dn = sound_dist(&w[..j], form);
            let ok = if t.is_empty() && bare_strict { dn <= 0.5 } else { dn <= lim };
            if ok && best.is_none_or(|b| dn + dt < b) {
                best = Some(dn + dt);
            }
        }
    }
    best
}

/// 다른 펫을 부르기만 하는 말("멍키 불러 줘"·"계산기 열어 줘"·"멍키 좀 데려와") → 그 펫 번호.
/// 그 밖의 말(물음·부탁)은 None — 불린 펫의 AI 가 받음
pub fn relay(rest: &str, names: &[String]) -> Option<usize> {
    const PARTICLES: [&str; 8] = ["을", "를", "이", "가", "좀", "한테", "에게", "도"];
    const VERBS: [&str; 10] = ["불러", "열어", "켜", "실행해", "실행시켜", "띄워", "데려와", "깨워", "틀어", "찾아"];
    const TAIL: &str = "줘주세요래봐라렴줄요";
    let s: String = rest.chars().filter(|c| !c.is_whitespace() && !PUNCT.contains(c)).collect();
    let mut best: Option<(f32, usize)> = None; // (어긋남, 펫 번호)
    for (i, name) in names.iter().enumerate() {
        let n: String = name.chars().filter(|c| !c.is_whitespace()).collect();
        let nc = n.chars().count();
        if nc == 0 || s.chars().count() <= nc {
            continue;
        }
        let head: String = s.chars().take(nc).collect();
        let ns = sound(&n);
        let d = sound_dist(&sound(&head), &ns);
        if d > limit(&ns) {
            continue;
        }
        let mut r: String = s.chars().skip(nc).collect();
        for _ in 0..3 {
            match PARTICLES.iter().find(|p| r.starts_with(**p)) {
                Some(p) => r = r[p.len()..].to_owned(),
                None => break,
            }
        }
        let Some(v) = VERBS.iter().find(|v| r.starts_with(**v)) else { continue };
        let tail = &r[v.len()..];
        if tail.chars().count() <= 4 && tail.chars().all(|c| TAIL.contains(c)) && best.is_none_or(|b| d < b.0) {
            best = Some((d, i));
        }
    }
    best.map(|b| b.1)
}

/// 이름(AI 가 적은 것, "멍키"·"멍키야"·"멍 키") → 펫 번호. 똑같은 이름 먼저, 없으면 소리가 비슷한 것까지
pub fn name_match(said: &str, names: &[String]) -> Option<usize> {
    let norm = |s: &str| s.chars().filter(|c| !c.is_whitespace() && !PUNCT.contains(c)).collect::<String>().to_lowercase();
    let said_n = norm(said);
    if said_n.is_empty() {
        return None;
    }
    if let Some(i) = names.iter().position(|n| !n.trim().is_empty() && norm(n) == said_n) {
        return Some(i);
    }
    find_call(said, names, false).filter(|(_, rest)| rest.is_empty()).map(|(i, _)| i)
}

/// 이름 소리 길이에 따라 봐주는 어긋남(루키 1.25 · 냥키 1.75 · 복댕이 2.0)
fn limit(form: &[u8]) -> f32 {
    0.25 * form.len() as f32 + 0.25
}

/// 글 → 소리 부호. 한글은 첫소리·가운뎃소리·받침을, 로마자는 읽는 소리를 같은 부호로. 같은 부호가 잇달면 하나로(룩키 = 루키)
/// 닿소리: k(ㄱㅋㄲ) t(ㄷㅌㄸ) p(ㅂㅍㅃ) c(ㅈㅊㅉ) s(ㅅㅆ) l(ㄹ·r) n m N(ㅇ받침·ng) h
/// 홀소리: a e(ㅐㅔ) O(ㅓ) o u U(ㅡ) i, 반홀소리 y w
fn sound(s: &str) -> Vec<u8> {
    const INIT2: [&str; 19] = ["k", "k", "n", "t", "t", "l", "m", "p", "p", "s", "s", "", "c", "c", "c", "k", "t", "p", "h"];
    const MID: [&str; 21] = ["a", "e", "ya", "ye", "O", "e", "yO", "ye", "o", "wa", "we", "we", "yo", "u", "wO", "we", "wi", "yu", "U", "Ui", "i"];
    const FIN: [&str; 28] = ["", "k", "k", "k", "n", "n", "n", "t", "l", "k", "m", "l", "l", "l", "p", "l", "m", "p", "p", "t", "t", "N", "t", "t", "k", "t", "p", "t"];
    let mut out: Vec<u8> = Vec::new();
    let mut latin: Vec<char> = Vec::new();
    for c in s.chars().flat_map(char::to_lowercase).chain(std::iter::once(' ')) {
        if c.is_ascii_alphabetic() {
            latin.push(c);
            continue;
        }
        if !latin.is_empty() {
            latin_sound(&latin, &mut out);
            latin.clear();
        }
        let u = c as u32;
        if (0xAC00..=0xD7A3).contains(&u) {
            let x = (u - 0xAC00) as usize;
            out.extend_from_slice(INIT2[x / 588].as_bytes());
            out.extend_from_slice(MID[(x % 588) / 28].as_bytes());
            out.extend_from_slice(FIN[x % 28].as_bytes());
        }
    }
    out.dedup();
    out
}

/// 로마자 낱말 → 소리 부호(대충 읽는 대로: rookie·looky → luki, nyangky → nyaNki)
fn latin_sound(w: &[char], out: &mut Vec<u8>) {
    let vowel = |c: char| "aeiou".contains(c);
    let mut i = 0;
    while i < w.len() {
        let c = w[i];
        let n = w.get(i + 1).copied().unwrap_or(' ');
        let (code, step) = match (c, n) {
            ('c', 'k') => ("k", 2),
            ('p', 'h') => ("p", 2),
            ('t', 'h') => ("t", 2),
            ('s', 'h') => ("s", 2),
            ('c', 'h') => ("c", 2),
            ('n', 'g') => ("N", 2),
            ('o', 'o') | ('o', 'u') => ("u", 2),
            ('e', 'e') | ('e', 'a') | ('i', 'e') | ('e', 'y') => ("i", 2),
            ('a', 'y') | ('a', 'i') => ("e", 2),
            _ => (
                match c {
                    'a' => "a",
                    'e' if i + 1 == w.len() && i > 0 => "", // 끝 e 는 소리 없음
                    'e' => "e",
                    'i' => "i",
                    'o' => "o",
                    'u' => "u",
                    'y' | 'w' if vowel(n) => if c == 'y' { "y" } else { "w" },
                    'y' => "i",
                    'w' => "u",
                    'b' | 'p' | 'f' | 'v' => "p",
                    'c' | 'g' | 'k' | 'q' => "k",
                    'd' | 't' => "t",
                    'j' | 'z' => "c",
                    's' => "s",
                    'x' => "ks",
                    'l' | 'r' => "l",
                    'm' => "m",
                    'n' => "n",
                    'h' => "h",
                    _ => "",
                },
                1,
            ),
        };
        out.extend_from_slice(code.as_bytes());
        i += step;
    }
}

/// 소리 부호 사이 어긋남: 비슷한 소리로 바뀌면 덜, ㅎ·반홀소리·ㅇ받침·ㅡ 가 빠지거나 끼면 덜
fn sound_dist(a: &[u8], b: &[u8]) -> f32 {
    fn sub(x: u8, y: u8) -> f32 {
        const NEAR: [(u8, u8, f32); 23] = [
            (b'k', b't', 0.6), (b'k', b'p', 0.6), (b't', b'p', 0.6), (b'l', b'n', 0.5), (b'n', b'N', 0.5), (b'm', b'n', 0.6),
            (b'm', b'N', 0.6), (b'c', b's', 0.6), (b'c', b't', 0.6), (b's', b't', 0.6), (b'N', b'k', 0.8),
            (b'o', b'u', 0.4), (b'O', b'o', 0.4), (b'U', b'u', 0.4), (b'U', b'O', 0.5), (b'O', b'u', 0.6), (b'e', b'a', 0.6),
            (b'e', b'i', 0.6), (b'U', b'i', 0.6), (b'e', b'O', 0.6), (b'a', b'O', 0.5), (b'e', b'U', 0.7), (b'a', b'o', 0.7),
        ];
        if x == y {
            return 0.0;
        }
        NEAR.iter().find(|(p, q, _)| (*p == x && *q == y) || (*p == y && *q == x)).map_or(1.0, |n| n.2)
    }
    fn gap(x: u8) -> f32 {
        match x {
            b'h' => 0.3,
            b'y' | b'w' => 0.4,
            b'N' | b'U' => 0.5,
            _ => 1.0,
        }
    }
    let mut prev: Vec<f32> = std::iter::once(0.0).chain(b.iter().scan(0.0, |s, &y| { *s += gap(y); Some(*s) })).collect();
    for &x in a {
        let mut cur = vec![prev[0] + gap(x); b.len() + 1];
        for (j, &y) in b.iter().enumerate() {
            cur[j + 1] = (prev[j] + sub(x, y)).min(prev[j + 1] + gap(x)).min(cur[j] + gap(y));
        }
        prev = cur;
    }
    prev[b.len()]
}

// ================================================================ 대답 소리

/// 마크다운 답 → 읽을 앞부분(문장 끝에서 끊음, 약 200자)
pub fn speakable(md: &str) -> String {
    let mut out = String::new();
    let mut in_code = false;
    for line in md.lines() {
        let t = line.trim();
        if t.starts_with("```") {
            in_code = !in_code;
            continue;
        }
        if in_code || t.starts_with('|') {
            continue;
        }
        let t = t.trim_start_matches(['#', '>', '-', '*', '+', ' ']);
        let mut s = String::new();
        let mut chars = t.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '*' | '_' | '`' | '#' => {}
                c if is_pictograph(c) => {}
                '[' => {
                    // [글](주소) → 글
                    let mut label = String::new();
                    for c2 in chars.by_ref() {
                        if c2 == ']' {
                            break;
                        }
                        label.push(c2);
                    }
                    if chars.peek() == Some(&'(') {
                        for c2 in chars.by_ref() {
                            if c2 == ')' {
                                break;
                            }
                        }
                    }
                    s.push_str(&label);
                }
                _ => s.push(c),
            }
        }
        let s: String = s.split_whitespace().filter(|w| !w.starts_with("http://") && !w.starts_with("https://")).collect::<Vec<_>>().join(" ");
        if !s.is_empty() {
            if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(&s);
        }
        if out.chars().count() > 400 {
            break;
        }
    }
    const MAX: usize = 200;
    let chars: Vec<char> = out.chars().collect();
    if chars.len() <= MAX {
        return out;
    }
    let head = &chars[..MAX];
    let cut = head.iter().rposition(|c| matches!(c, '.' | '?' | '!' | '。')).filter(|&i| i >= 40);
    match cut {
        Some(i) => head[..=i].iter().collect(),
        None => head.iter().collect::<String>() + "…",
    }
}

/// 그림 글자(이모지 등) — 소리로 읽으면 "웃는 얼굴" 처럼 이름을 읽어 버림
fn is_pictograph(c: char) -> bool {
    matches!(c as u32, 0x1F000..=0x1FAFF | 0x2600..=0x27BF | 0x2B00..=0x2BFF | 0xFE0F | 0x200D)
}

/// 소리 내기는 하나씩(두 펫이 같이 끝나도 겹치지 않게)
static SPEAKING: Mutex<()> = Mutex::new(());

// ---------------------------------------------------------------- 끊기(목소리를 바꾸면 앞 소리가 쌓이지 않고 바로 바뀌게)
// 예전엔 말할 때마다 실을 띄워 하나씩 차례로 말해서, 들어 보기를 여러 번 누르면 줄이 쌓여 다 말했음.
// 이제 말마다 번호를 매기고: 들어 보기(Try)는 앞의 모든 말을 끊고(지금 나오는 소리 즉시 멈춤·줄 선 것 버림) 새 것만,
// 대답(Reply)은 같은 펫의 앞 대답만 끊음(다른 펫 대답은 차례로). 멈추기를 누르면 그 펫 말도 끊음(hush).

/// 무엇으로 말하나
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// 목소리 들어 보기 — 앞의 모든 말을 끊음
    Try,
    /// 말로 시킨 일의 대답 — 같은 펫 앞 대답만 끊음
    Reply,
}

static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
/// 이 번호보다 앞 말은 모두 끊김
static FLOOR: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
/// 펫마다 가장 새 말 번호 — 그보다 앞 말은 끊김
static LATEST: Mutex<Vec<(String, u64)>> = Mutex::new(Vec::new());
/// 지금 나오는 말 (번호, 펫)
static NOW: Mutex<Option<(u64, String)>> = Mutex::new(None);
/// 지금 컴퓨터 목소리를 내는 프로그램(say·PowerShell) — 끊을 때 끔
static SAY_PID: Mutex<Option<u32>> = Mutex::new(None);

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn latest(owner: &str) -> u64 {
    lock(&LATEST).iter().find(|(o, _)| o == owner).map(|(_, n)| *n).unwrap_or(0)
}

/// 이 말이 아직 살아 있나(끊기지 않았나)
fn alive(id: u64, owner: &str) -> bool {
    id >= FLOOR.load(Ordering::SeqCst) && latest(owner) <= id
}

/// 지금 나오는 소리를 바로 멈춤(새 목소리 일꾼·컴퓨터 목소리 둘 다)
fn cut_now() {
    crate::tts::hush();
    if let Some(pid) = lock(&SAY_PID).take() {
        kill_say(pid);
    }
}

#[cfg(unix)]
fn kill_say(pid: u32) {
    let _ = Command::new("/bin/kill").args(["-TERM", &pid.to_string()]).stderr(std::process::Stdio::null()).status();
}
#[cfg(windows)]
fn kill_say(pid: u32) {
    crate::platform::kill_tree(pid);
}
#[cfg(not(any(unix, windows)))]
fn kill_say(_pid: u32) {}

/// 그 펫의 말을 끊음(멈추기·펫 보내기). 줄 선 것도 버림
pub fn hush(owner: &str) {
    let id = NEXT.fetch_add(1, Ordering::SeqCst);
    {
        let mut l = lock(&LATEST);
        l.retain(|(o, _)| o != owner);
        l.push((owner.to_owned(), id));
    }
    if lock(&NOW).as_ref().is_some_and(|(_, o)| o == owner) {
        cut_now();
    }
}

/// 다른 실에서 읽음. 그동안 마이크 쉼. owner = 말하는 펫 id
/// voice: tts::VOICES 의 번호(새 목소리 · 받아 둔 뒤) · tts::SYSTEM(컴퓨터 기본 목소리) · "sys:이름"(컴퓨터에 깔린 그 목소리).
/// 새 목소리를 아직 못 쓰면 컴퓨터 목소리로
pub fn speak(text: String, voice: String, owner: String, kind: Kind, mute: Arc<AtomicBool>, fail: impl FnOnce(String) + Send + 'static) {
    if text.trim().is_empty() {
        return;
    }
    let id = NEXT.fetch_add(1, Ordering::SeqCst);
    {
        let mut l = lock(&LATEST);
        l.retain(|(o, _)| *o != owner);
        l.push((owner.clone(), id));
    }
    let cut = match kind {
        Kind::Try => {
            FLOOR.store(id, Ordering::SeqCst);
            lock(&NOW).is_some()
        }
        Kind::Reply => lock(&NOW).as_ref().is_some_and(|(_, o)| *o == owner),
    };
    if cut {
        cut_now();
    }
    let _ = std::thread::Builder::new().name("speak".into()).spawn(move || {
        let _one = lock(&SPEAKING);
        if !alive(id, &owner) {
            return; // 기다리는 동안 더 새 말이 옴 — 버림
        }
        *lock(&NOW) = Some((id, owner.clone()));
        mute.store(true, Ordering::Relaxed);
        let t = Instant::now();
        let mut how = "컴퓨터 목소리";
        let sys = crate::tts::system_name(&voice);
        // 읽을 말 = 앱 언어(운영체제 따라가기). 앱이 만든 한국어 글(알림 등)은 한국어로 — lang::for_text
        let want = crate::lang::voice();
        let lang = crate::lang::for_text(&text, &want).to_owned();
        let r = if sys.is_none() && voice != crate::tts::SYSTEM && crate::tts::ready() && crate::lang::tts_ok(&lang) {
            how = "새 목소리";
            crate::tts::say(&text, &voice, &lang, &|| alive(id, &owner)).or_else(|e| {
                if !alive(id, &owner) {
                    return Ok(());
                }
                log(format!("새 목소리를 못 냄({e}) · 컴퓨터 목소리로"));
                how = "컴퓨터 목소리";
                say(&text, None, &lang)
            })
        } else {
            say(&text, sys, &lang)
        };
        let gone = !alive(id, &owner);
        *lock(&NOW) = None;
        if !gone {
            std::thread::sleep(Duration::from_millis(400)); // 방 울림이 마이크로 들어가지 않게
        }
        mute.store(false, Ordering::Relaxed);
        if gone {
            log(format!("소리 끊음({kind:?}) — 새 말이 옴 · {:.1}초", t.elapsed().as_secs_f32()));
            return;
        }
        match r {
            Ok(()) => log(format!("소리 대답 {}자 {:.1}초 · {how} {voice} · {lang}", text.chars().count(), t.elapsed().as_secs_f32())),
            Err(e) => {
                log(format!("소리 대답 못 함: {e}"));
                fail(e);
            }
        }
    });
}

/// 컴퓨터 목소리 프로그램을 띄워 끝날 때까지 기다림(끊으면 cut_now 가 끔)
fn run_say(mut c: Command) -> Result<std::process::ExitStatus, String> {
    let mut child = c.spawn().map_err(|e| crate::lang::tf("목소리 프로그램을 못 불렀어요: {e}", &[("e", &e)]))?;
    *lock(&SAY_PID) = Some(child.id());
    // 띄우는 사이에 끊겼으면(끊을 때 아직 번호가 없었음) 바로 끔
    let now = lock(&NOW).clone();
    if now.is_some_and(|(id, o)| !alive(id, &o)) {
        if let Some(pid) = lock(&SAY_PID).take() {
            kill_say(pid);
        }
    }
    let st = child.wait().map_err(|e| e.to_string());
    let mut g = lock(&SAY_PID);
    if *g == Some(child.id()) {
        *g = None;
    }
    st
}

/// 컴퓨터에 깔린 목소리 (이름, 보일 이름, 말 코드 "ko"·"en" …) — 모든 말을 한 번 읽어 둠
static SYS_LIST: std::sync::OnceLock<Vec<(String, String, String)>> = std::sync::OnceLock::new();

fn of_lang(all: &[(String, String, String)], lang: &str) -> Vec<(String, String)> {
    all.iter().filter(|v| v.2 == lang).map(|v| (v.0.clone(), v.1.clone())).collect()
}

/// 컴퓨터에 깔린 그 말 목소리 — 이미 읽었으면 그것, 아직이면 빈 목록(화면 실을 붙잡지 않게 — 켤 때 따로 읽음)
pub fn system_voices_ready(lang: &str) -> Vec<(String, String)> {
    SYS_LIST.get().map(|l| of_lang(l, lang)).unwrap_or_default()
}

/// 컴퓨터에 깔린 그 말 목소리 (이름, 보일 이름) — 한 번 읽고 둠(맥 say -v ? · 윈도우 System.Speech). 처음엔 읽는 동안 기다림
pub fn system_voices(lang: &str) -> Vec<(String, String)> {
    let all = SYS_LIST.get_or_init(|| {
        let l = list_system_voices();
        let mine = of_lang(&l, lang);
        log(format!(
            "컴퓨터 목소리 {}개 · {} {}개: {}",
            l.len(),
            crate::lang::ko_name(lang),
            mine.len(),
            mine.iter().map(|(_, s)| s.as_str()).collect::<Vec<_>>().join(", ")
        ));
        l
    });
    of_lang(all, lang)
}

/// 그 말에서 먼저 고를 맥 목소리(기본 목소리들 — 목록 차례는 이름 순이라 'Albert' 같은 장난 목소리가 앞에 옴)
#[cfg(any(target_os = "macos", test))]
const MAC_FIRST: [&str; 19] = [
    "Yuna", "Samantha", "Kyoko", "Tingting", "Mónica", "Monica", "Paulina", "Thomas", "Amélie", "Anna", "Alice", "Luciana", "Joana", "Xander",
    "Ellen", "Zosia", "Melina", "Linh", "Majed",
];
/// 장난 목소리(영어) — 목록 맨 뒤로
#[cfg(any(target_os = "macos", test))]
const MAC_NOVELTY: [&str; 19] = [
    "Albert", "Bad News", "Bahh", "Bells", "Boing", "Bubbles", "Cellos", "Good News", "Jester", "Organ", "Superstar", "Trinoids", "Whisper",
    "Wobble", "Zarvox", "Fred", "Junior", "Kathy", "Ralph",
];

/// 맥 목소리 이름 → 보일 이름(한국어 이름이 있는 것만 바꿈)
#[cfg(any(target_os = "macos", test))]
fn shown_name(n: &str) -> String {
    let base = n.split(" (").next().unwrap_or(n).trim();
    let tail = n.find(" (").map(|i| &n[i..]).unwrap_or("");
    let ko = match base {
        "Yuna" => "유나",
        "Eddy" => "에디",
        "Flo" => "플로",
        "Grandma" => "할머니",
        "Grandpa" => "할아버지",
        "Reed" => "리드",
        "Rocko" => "로코",
        "Sandy" => "샌디",
        "Shelley" => "셸리",
        "Jian" => "지안",
        "Suhyun" => "수현",
        "Minsu" => "민수",
        "Sora" => "소라",
        "Narae" => "나래",
        _ => base,
    };
    let extra = if tail.contains("Premium") { crate::lang::t(" (프리미엄)") } else if tail.contains("Enhanced") { crate::lang::t(" (고음질)") } else { "" };
    format!("{ko}{extra}")
}

#[cfg(target_os = "macos")]
fn list_system_voices() -> Vec<(String, String, String)> {
    let Ok(out) = Command::new("/usr/bin/say").args(["-v", "?"]).output() else { return Vec::new() };
    parse_say_list(&String::from_utf8_lossy(&out.stdout))
}

/// `say -v ?` 줄: "Eddy (한국어(한국))      ko_KR    # 안녕하세요…" → ("Eddy (한국어(한국))", "에디", "ko").
/// 말마다 기본 목소리(유나·Samantha·Kyoko …)가 앞, 장난 목소리가 뒤
#[cfg(any(target_os = "macos", test))]
fn parse_say_list(list: &str) -> Vec<(String, String, String)> {
    let mut v: Vec<(String, String, String)> = list
        .lines()
        .filter_map(|l| {
            let head = l.split('#').next()?.trim_end();
            let (name, locale) = head.rsplit_once(char::is_whitespace)?;
            let (name, lang) = (name.trim(), crate::lang::base(locale));
            (!name.is_empty() && !lang.is_empty()).then(|| (name.to_owned(), shown_name(name), lang))
        })
        .collect();
    let rank = |n: &str| {
        let base = n.split(" (").next().unwrap_or(n).trim();
        match MAC_FIRST.iter().position(|f| *f == base) {
            Some(i) => i,
            None if MAC_NOVELTY.contains(&base) => 200,
            None => 100,
        }
    };
    v.sort_by_key(|(n, ..)| rank(n));
    v
}

#[cfg(windows)]
fn list_system_voices() -> Vec<(String, String, String)> {
    let script = "Add-Type -AssemblyName System.Speech; $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; \
        $s.GetInstalledVoices() | Where-Object { $_.Enabled } | ForEach-Object { $_.VoiceInfo.Culture.Name + '|' + $_.VoiceInfo.Name }";
    let mut c = Command::new(crate::platform::win_tool("powershell.exe"));
    c.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script]);
    crate::platform::prepare_child(&mut c);
    let Ok(out) = c.output() else { return Vec::new() };
    parse_win_list(&String::from_utf8_lossy(&out.stdout))
}

/// 윈도우 목록 줄 "ko-KR|Microsoft Heami Desktop" → ("Microsoft Heami Desktop", "Heami", "ko")
#[cfg(any(windows, test))]
fn parse_win_list(list: &str) -> Vec<(String, String, String)> {
    list.lines()
        .filter_map(|l| {
            let (culture, n) = l.trim().split_once('|')?;
            let (n, lang) = (n.trim(), crate::lang::base(culture));
            (!n.is_empty() && !lang.is_empty()).then(|| (n.to_owned(), n.trim_start_matches("Microsoft ").trim_end_matches(" Desktop").to_owned(), lang))
        })
        .collect()
}

#[cfg(not(any(target_os = "macos", windows)))]
fn list_system_voices() -> Vec<(String, String, String)> {
    Vec::new()
}

/// 그 말 목소리가 없을 때 알릴 말
#[cfg(any(target_os = "macos", windows))]
fn no_voice(lang: &str) -> String {
    let n = if crate::lang::ui() == "ko" {
        crate::lang::ko_name(lang)
    } else {
        match lang {
            "ko" => "Korean", "en" => "English", "ja" => "Japanese", "zh" => "Chinese", "es" => "Spanish", "fr" => "French", "de" => "German",
            "it" => "Italian", "pt" => "Portuguese", "nl" => "Dutch", "pl" => "Polish", "el" => "Greek", "vi" => "Vietnamese", "ar" => "Arabic",
            _ => crate::lang::ko_name(lang),
        }
    };
    if cfg!(windows) {
        crate::lang::tf("윈도우에 {n} 목소리가 없어요 · 설정 › 시간 및 언어 › 음성에서 {n} 음성을 추가해 주세요", &[("n", &n)])
    } else {
        crate::lang::tf("맥에 {n} 목소리가 없어요 · 시스템 설정 › 손쉬운 사용 › 읽기 및 말하기에서 {n} 목소리를 받아 주세요", &[("n", &n)])
    }
}

/// 컴퓨터 목소리로 읽기 — lang(lang.rs 코드) 말 목소리 가운데 고른 것, 없으면 그 말의 첫 목소리
#[cfg(target_os = "macos")]
fn say(text: &str, voice: Option<&str>, lang: &str) -> Result<(), String> {
    let list = system_voices(lang);
    let v = match voice.filter(|n| list.iter().any(|(x, _)| x == n)) {
        Some(n) => n.to_owned(),
        None => match list.first() {
            Some((n, _)) => n.clone(),
            None => return Err(no_voice(lang)),
        },
    };
    #[cfg(test)]
    let prog = std::env::var("MYPET_SAY").unwrap_or_else(|_| "/usr/bin/say".into()); // 시험: 소리 없는 가짜 say
    #[cfg(not(test))]
    let prog = "/usr/bin/say";
    let mut c = Command::new(prog);
    c.args(["-v", &v, "--", text]); // -- 뒤는 읽을 글(- 로 시작해도 선택지로 읽지 않게)
    let st = run_say(c)?;
    if st.success() { Ok(()) } else { Err(crate::lang::tf("say 실패({st})", &[("st", &st)])) }
}

#[cfg(windows)]
fn say(text: &str, voice: Option<&str>, lang: &str) -> Result<(), String> {
    let want = voice.map(|v| base64(v.as_bytes())).unwrap_or_default();
    let code: String = lang.chars().filter(char::is_ascii_lowercase).take(3).collect(); // lang.rs 코드(글자만 — 명령에 그대로 들어감)
    let script = format!(
        "$ErrorActionPreference='Stop'; Add-Type -AssemblyName System.Speech; \
         $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; \
         $all = @($s.GetInstalledVoices() | Where-Object {{ $_.Enabled -and $_.VoiceInfo.Culture.TwoLetterISOLanguageName -eq '{code}' }}); \
         if ($all.Count -eq 0) {{ exit 3 }}; $want = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('{want}')); \
         $v = $all | Where-Object {{ $_.VoiceInfo.Name -eq $want }} | Select-Object -First 1; if (-not $v) {{ $v = $all[0] }}; \
         $s.SelectVoice($v.VoiceInfo.Name); \
         $s.Speak([Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('{}')))",
        base64(text.as_bytes())
    );
    let mut c = Command::new(crate::platform::win_tool("powershell.exe"));
    c.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", &script]);
    crate::platform::prepare_child(&mut c);
    let st = run_say(c)?;
    match st.code() {
        Some(0) => Ok(()),
        Some(3) => Err(no_voice(lang)),
        _ => Err(crate::lang::tf("소리 내기 실패({st})", &[("st", &st)])),
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
fn say(_text: &str, _voice: Option<&str>, _lang: &str) -> Result<(), String> {
    Err(crate::lang::t("이 운영체제에선 소리로 대답하지 못해요").into())
}

pub fn base64(b: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = (u32::from(c[0]) << 16) | (u32::from(*c.get(1).unwrap_or(&0)) << 8) | u32::from(*c.get(2).unwrap_or(&0));
        for (k, sh) in [18, 12, 6, 0].into_iter().enumerate() {
            if k <= c.len() {
                s.push(T[((n >> sh) & 63) as usize] as char);
            } else {
                s.push('=');
            }
        }
    }
    s
}

// ================================================================ 윈도우 CRT 칸

// 새 mingw CRT 는 btowc·wctob 를 DLL 에서 가져오지 않고 mingwex 에 둔다. MSYS2 libc++(정적)는 옛 머리글로
// 만들어져 가져오기 칸(__imp_btowc)을 찾으므로 그 칸을 여기서 만든다(transcribe.cpp 를 묶느라 libc++ 를 씀).
#[cfg(all(windows, target_env = "gnu"))]
mod crt_shim {
    unsafe extern "C" {
        fn btowc(c: i32) -> u16;
        fn wctob(c: u16) -> i32;
    }
    #[unsafe(no_mangle)]
    #[used]
    static __imp_btowc: unsafe extern "C" fn(i32) -> u16 = btowc;
    #[unsafe(no_mangle)]
    #[used]
    static __imp_wctob: unsafe extern "C" fn(u16) -> i32 = wctob;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 뒤죽박죽 글에도 멈추지 않음
    #[test]
    fn odd_text() {
        let names = vec!["루키".to_owned(), "복댕이".into(), "İ K".into(), "Σ".into(), "7".into()];
        crate::oddtext::each(|s| {
            speakable(s);
            wake(s, &names);
            relay(s, &names);
            name_match(s, &names);
            shown_name(s);
            parse_say_list(s);
            wake("루키야 안녕", &[s.to_owned()]);
        });
    }

    fn names() -> Vec<String> {
        vec!["루키".into(), "냥키".into(), "멍키".into()]
    }

    #[test]
    fn wake_names() {
        let n = names();
        assert_eq!(wake("루키야, 나 심심해. 농담 하나 해줄래?", &n), Some((0, "나 심심해. 농담 하나 해줄래?".into())));
        // 알아듣기가 한 소리 틀림(냥키 → 양키)
        assert_eq!(wake("양키야 내일 오전 일정 좀 알려줘.", &n), Some((1, "내일 오전 일정 좀 알려줘.".into())));
        assert_eq!(wake("멍키 이거 해 줄래", &n), Some((2, "이거 해 줄래".into())));
        assert_eq!(wake("저기 루키 야 이거 봐", &n), Some((0, "이거 봐".into())));
        assert_eq!(wake("루키야.", &n), Some((0, String::new())));
        // 이름이 안 불림
        assert_eq!(wake("오늘 날씨 좋네", &n), None);
        assert_eq!(wake("누구야 이거", &n), None);
        assert_eq!(wake("밥 먹고 나서 루키야 이거", &n), None); // 앞 세 낱말 밖
        assert_eq!(wake("루키가 그랬어", &n), None); // 부르는 말이 아님
        assert_eq!(wake("냥키가 밥 먹었어", &n), None);
        assert_eq!(wake("냥키는 자", &n), None);
        // 받침 뒤 "이" 로 끝나는 이름은 "이" 를 떼고 불러도
        let mut b = n.clone();
        b.push("복댕이".into());
        assert_eq!(wake("복댕아, 이리 와", &b), Some((3, "이리 와".into())));
        assert_eq!(wake("복댕이야 뭐 해", &b), Some((3, "뭐 해".into())));
        assert_eq!(wake("복댕이 일정 알려 줘", &b), Some((3, "일정 알려 줘".into())));
        assert_eq!(wake("북등아 이리 와", &b), Some((3, "이리 와".into()))); // 알아듣기가 소리를 틀림
        assert_eq!(wake("복덩아 이리 와", &b), Some((3, "이리 와".into())));
        assert_eq!(wake("복댕이가 그랬어", &b), None);
        assert_eq!(wake("독대가 이리 와", &b), Some((3, "이리 와".into()))); // ㅇ받침 + 아 → 가 로 들림
        assert_eq!(wake("폭탄가 오늘 일정 알려 줘", &b), Some((3, "오늘 일정 알려 줘".into())));
        // 루키를 한국말로 불러 알아듣기가 조금 다르게 적어도
        assert_eq!(wake("로키 오늘 날씨 어때?", &n), Some((0, "오늘 날씨 어때?".into())));
        assert_eq!(wake("누키야 나 심심해", &n), Some((0, "나 심심해".into())));
        assert_eq!(wake("룩이야 나 심심해", &n), Some((0, "나 심심해".into())));
        assert_eq!(wake("루피아 음악 틀어 줘", &n), Some((0, "음악 틀어 줘".into())));
        assert_eq!(wake("Rookie야 음악 틀어 줘", &n), Some((0, "음악 틀어 줘".into())));
        assert_eq!(wake("루 키야 음악 틀어 줘", &n), Some((0, "음악 틀어 줘".into())));
        // 이름만 말할 땐 더 똑같아야(럭키 세븐 ≠ 루키)
        assert_eq!(wake("럭키 세븐 사러 가자", &n), None);
        assert_eq!(wake("여기 오늘 날씨 어때", &n), None);
        assert_eq!(wake("오키 알았어", &n), None);
        assert_eq!(wake("누구야 이거", &n), None);
        assert_eq!(wake("토끼야 이리 와", &n), None);
    }

    #[test]
    fn relay_and_names() {
        let mut n = names();
        n.push("계산기".into());
        assert_eq!(relay("멍키 불러줘", &n), Some(2));
        assert_eq!(relay("멍키 좀 불러 줘.", &n), Some(2));
        assert_eq!(relay("멍기를 불러 주세요", &n), Some(2)); // 한 소리 틀림
        assert_eq!(relay("계산기 열어 줘", &n), Some(3));
        assert_eq!(relay("계산기 켜", &n), Some(3));
        assert_eq!(relay("멍키한테 내일 일정 물어봐 줘", &n), None, "부르기만이 아니면 AI 가 받음");
        assert_eq!(relay("불러 줘", &n), None);
        assert_eq!(relay("오늘 날씨 알려 줘", &n), None);
        assert_eq!(name_match("멍키", &n), Some(2));
        assert_eq!(name_match("멍키야", &n), Some(2));
        assert_eq!(name_match(" 계산 기 ", &n), Some(3));
        assert_eq!(name_match("양키", &n), Some(1));
        assert_eq!(name_match("고양이", &n), None);
    }

    #[test]
    fn sound_distance() {
        assert_eq!(sound("루키"), b"luki");
        assert_eq!(sound("룩이"), b"luki"); // 받침이 뒷소리로
        assert_eq!(sound("루끼"), b"luki");
        assert_eq!(sound("Rookie"), b"luki");
        assert_eq!(sound("looky"), b"luki");
        assert_eq!(sound("냥키"), b"nyaNki");
        assert_eq!(sound("nyangky"), b"nyaNki");
        assert!(sound_dist(&sound("로키"), &sound("루키")) <= 0.5);
        assert!(sound_dist(&sound("누키"), &sound("루키")) <= 0.5);
        assert!(sound_dist(&sound("누구"), &sound("루키")) > limit(&sound("루키")));
        assert!(sound_dist(&sound("멍키"), &sound("냥키")) > 1.0);
        assert!(sound_dist(&sound("복등"), &sound("복댕")) <= limit(&sound("복댕")));
    }

    #[test]
    fn speakable_text() {
        assert_eq!(speakable("## 좋아요\n- **하나**: [링크](https://x.y)\n```\ncode\n```\n끝."), "좋아요 하나: 링크 끝.");
        assert_eq!(speakable("“난 윈도우니까!” 😄"), "“난 윈도우니까!”");
        let long = "가나다라마바사. ".repeat(40);
        let s = speakable(&long);
        assert!(s.chars().count() <= 200 && s.ends_with('.'));
    }

    #[test]
    fn segment_cut() {
        let mut s = Segmenter::new(512);
        let fr = vec![0.1f32; 512];
        let mut got = None;
        for _ in 0..30 {
            assert!(s.push(&fr, 0.9).is_none());
        }
        for _ in 0..40 {
            if let Some(u) = s.push(&fr, 0.0) {
                got = Some(u);
                break;
            }
        }
        let u = got.expect("끝남");
        assert!(u.len() >= 30 * 512 && u.len() < 60 * 512);
        // 너무 짧은 소리는 버림
        let mut s = Segmenter::new(512);
        s.push(&fr, 0.9);
        let mut any = false;
        for _ in 0..40 {
            any |= s.push(&fr, 0.0).is_some();
        }
        assert!(!any);
    }

    #[test]
    fn resample_rates() {
        let mut r = Resampler::new(48_000);
        let mut out = Vec::new();
        r.push(&vec![0.5; 4800], &mut out);
        assert_eq!(out.len(), 1600);
        assert!(out.iter().all(|v| (*v - 0.5).abs() < 1e-6));
        let mut r = Resampler::new(8_000);
        let mut out = Vec::new();
        r.push(&vec![0.25; 800], &mut out);
        assert!((1590..=1600).contains(&out.len()));
    }

    /// 진짜 알아듣기로 이름 부르기 보기(MYPET_ASR_DIR=모델 받을 폴더, MYPET_ASR_WAVS=16kHz 모노 WAV 폴더, MYPET_ASR_NAMES=이름,이름):
    /// 파일마다 알아들은 글과 부른 펫
    #[test]
    #[ignore]
    fn asr_names() {
        use transcribe_cpp::{Model, RunOptions, TimestampKind};
        let dir = PathBuf::from(std::env::var("MYPET_ASR_DIR").expect("MYPET_ASR_DIR"));
        let wavs = PathBuf::from(std::env::var("MYPET_ASR_WAVS").expect("MYPET_ASR_WAVS"));
        let names: Vec<String> = std::env::var("MYPET_ASR_NAMES").unwrap_or("루키,냥키,멍키,복댕이".into()).split(',').map(str::to_owned).collect();
        // MYPET_ASR_MODEL=다른 모델 파일(비교용), MYPET_ASR_VOCAB=1 이면 펫 이름을 미리 알려 줌
        let path = match std::env::var_os("MYPET_ASR_MODEL") {
            Some(p) => PathBuf::from(p),
            None => fetch(&dir, &ASR, &|_| {}, &AtomicBool::new(false)).expect("모델"),
        };
        transcribe_cpp::disable_logging();
        let model = Model::load(&path).unwrap();
        let mut asr = model.session_with(&transcribe_cpp::SessionOptions { n_threads: 4, ..Default::default() }).unwrap();
        let vocab = if std::env::var_os("MYPET_ASR_VOCAB").is_some() { names.clone() } else { Vec::new() };
        let opts = RunOptions { language: Some("ko".into()), timestamps: TimestampKind::None, vocabulary: vocab, ..Default::default() };
        let t0 = Instant::now();
        let mut files: Vec<PathBuf> = fs::read_dir(&wavs).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "wav")).collect();
        files.sort();
        let (mut hit, mut all) = (0, 0);
        for f in files {
            let b = fs::read(&f).unwrap();
            let at = b.windows(4).position(|w| w == b"data").expect("data") + 8;
            let pcm: Vec<f32> = b[at..].chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0).collect();
            if pcm.len() < RATE / 4 {
                continue; // 목소리가 없어 빈 파일
            }
            let text = asr.run(&pcm, &opts).unwrap().text.trim().to_owned();
            let w = wake(&text, &names).map(|(i, r)| format!("{} ← \"{r}\"", names[i]));
            all += 1;
            hit += usize::from(w.is_some());
            println!("{:<28} {:<36} {}", f.file_stem().unwrap().to_string_lossy(), text, w.unwrap_or("✗ 못 알아들음".into()));
        }
        println!("부름 알아들음 {hit}/{all} · {:.2}초/개", t0.elapsed().as_secs_f32() / all.max(1) as f32);
    }

    #[test]
    fn b64() {
        assert_eq!(base64(b"hi"), "aGk=");
        assert_eq!(base64("루키".as_bytes()), "66Oo7YKk");
    }

    #[test]
    fn say_list_by_lang() {
        let l = "Albert              en_US    # Hello! My name is Albert.\nEddy (한국어(한국))      ko_KR    # 안녕하세요. 제 이름은 Eddy입니다.\nGrandma (한국어(한국))   ko_KR    # 안녕하세요.\nYuna                ko_KR    # 안녕하세요. 제 이름은 유나입니다.\nYuna (Premium)      ko_KR    # 안녕\nSamantha            en_US    # Hello! My name is Samantha.\nKyoko               ja_JP    # こんにちは! 私の名前はKyokoです。\nMajed               ar_001   # مرحبًا! اسمي ماجد.\n";
        let all = parse_say_list(l);
        let v = of_lang(&all, "ko");
        let names: Vec<&str> = v.iter().map(|(_, s)| s.as_str()).collect();
        assert_eq!(names, ["유나", "유나 (프리미엄)", "에디", "할머니"]);
        assert_eq!(v[2].0, "Eddy (한국어(한국))");
        // 운영체제가 영어면 영어 목소리 — 기본 목소리(Samantha)가 장난 목소리(Albert)보다 앞
        let en: Vec<String> = of_lang(&all, "en").into_iter().map(|v| v.0).collect();
        assert_eq!(en, ["Samantha", "Albert"]);
        assert_eq!(of_lang(&all, "ja")[0].0, "Kyoko");
        assert_eq!(of_lang(&all, "ar")[0].0, "Majed");
        assert!(of_lang(&all, "de").is_empty());
        // 윈도우 목록
        let w = parse_win_list("ko-KR|Microsoft Heami Desktop\r\nen-US|Microsoft Zira Desktop\r\n\r\n");
        assert_eq!(of_lang(&w, "ko"), [("Microsoft Heami Desktop".to_owned(), "Heami".to_owned())]);
        assert_eq!(of_lang(&w, "en")[0].1, "Zira");
        assert!(crate::tts::valid_voice("sys:Eddy (한국어(한국))"));
        assert!(!crate::tts::valid_voice("sys:"));
        assert!(!crate::tts::needs_model("sys:Yuna") && !crate::tts::needs_model("system") && crate::tts::needs_model("F1"));
    }

    /// 들어 보기를 연달아 누르면 앞 소리는 바로 끊기고 마지막 것만
    #[cfg(target_os = "macos")]
    #[test]
    fn try_cuts_earlier_speech() {
        let dir = std::env::temp_dir().join(format!("mypet-say-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let fake = dir.join("say");
        let log = dir.join("said.txt");
        // 가짜 say: 받은 글을 적고 3초 '말함'(소리 없음)
        std::fs::write(&fake, format!("#!/bin/sh\necho \"start $4\" >> '{0}'\nsleep 3\necho \"end $4\" >> '{0}'\n", log.display())).unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        let _ = system_voices("ko"); // 목록은 처음 한 번만 읽음 — 바쁜 컴퓨터에선 몇 초라 아래에서 재는 시간에 넣지 않음
        unsafe { std::env::set_var("MYPET_SAY", &fake) };
        let mute = Arc::new(AtomicBool::new(false));
        let t0 = Instant::now();
        for w in ["하나", "둘", "셋", "넷"] {
            speak(w.into(), "sys:Yuna".into(), "pet1".into(), Kind::Try, mute.clone(), |_| {});
            std::thread::sleep(Duration::from_millis(300));
        }
        // 마지막 것이 끝날 때까지
        let done = loop {
            let t = std::fs::read_to_string(&log).unwrap_or_default();
            if t.contains("end 넷") || t0.elapsed() > Duration::from_secs(12) {
                break t;
            }
            std::thread::sleep(Duration::from_millis(100));
        };
        let took = t0.elapsed();
        unsafe { std::env::remove_var("MYPET_SAY") };
        let _ = std::fs::remove_dir_all(&dir);
        assert!(done.contains("end 넷"), "마지막 말이 끝까지 나와야 함: {done}");
        for w in ["하나", "둘", "셋"] {
            assert!(!done.contains(&format!("end {w}")), "앞 말 {w} 이 끝까지 나옴(쌓임): {done}");
        }
        // 예전(쌓임)이면 3초 × 4 = 12초, 이제 마지막 것 3초 + 누른 시간 0.9초쯤
        assert!(took < Duration::from_secs(6), "너무 오래 걸림(쌓임) {took:?}");
    }
}

#[cfg(test)]
mod lang_tests {
    use super::wake;

    /// 앱 언어가 운영체제를 따라 다른 말일 때 이름 부르기
    #[test]
    fn wake_other_languages() {
        let n = |s: &str| vec![s.to_owned()];
        // 로마자로 들은 한국어 이름(영어·스페인어 듣기) — 예전처럼 소리로 맞춤
        assert_eq!(wake("Lucky, what time is it?", &n("루키")), Some((0, "what time is it?".into())));
        assert_eq!(wake("Hola Luki, ¿qué hora es?", &n("루키")), Some((0, "¿qué hora es?".into())));
        assert_eq!(wake("Hey Max, what time is it?", &n("Max")), Some((0, "what time is it?".into())));
        // 그 말 글자로 지은 이름
        assert_eq!(wake("ルキ、今何時?", &n("ルキ")), Some((0, "今何時?".into())));
        assert_eq!(wake("小白现在几点？", &n("小白")), Some((0, "现在几点？".into())));
        assert_eq!(wake("Τάκη, τι ώρα είναι;", &n("Τάκη")), Some((0, "τι ώρα είναι;".into())));
        // 말 뒤쪽에 이름만 나온 것은 부른 게 아님
        assert_eq!(wake("今日は天気がいいからルキと散歩したい", &n("ルキ")), None);
    }
}
