//! 사진 한 장으로 펫 만들기(공방에서 하나씩 만드는 것보다 손이 덜 가는 길).
//! 사진 → 버튼 하나 → 펫 완성 → 바로 바탕화면. 그 사람 PC 에 깔린 그 사람 AI 구독으로만(키 넣기 없음, 우리 서버 없음).
//!
//! 흐름(사람 손 없이 끝까지):
//! 1. 계획: 사진의 몸(두 발·네 발·발 없음)·이름·생김새 한 줄을 글 AI(Claude 먼저, 없으면 그림 AI)에게 물음. 못 물으면 두 발.
//! 2. 동작마다(앱이 늘 쓰는 12개, `pack::USED` 앞 12): 표준 동작 뼈대(네 발 = 복댕이, 두 발·발 없음 = 루키 — `assets/guide/`)
//!    8칸을 4×2 초록 시트로 만들어 사진과 함께 그림 AI 에 넘김 → "이 뼈대를 내 캐릭터로 다시 그려" (공방 pet-harness.js 와 같은 문장).
//!    그림 AI: Gemini(안티그래비티 CLI `agy` 의 generate_image — Nano Banana) 또는 ChatGPT(Codex CLI 의 image_gen).
//!    Claude Code·OpenCode 는 그림을 못 그림 — 계획만.
//! 3. 받은 시트 → 4×2 칸 자르기 → 배경 빼기(초록 키·단색 가장자리) → 쉬기와 같은 비율로 높이 256 칸·발은 칸 아래 → 칸 그림(PNG) 한 장.
//! 4. pet.json(iconpet-pet v1, `펫묶음_규격.md`) + 칸 그림 → `pack::import_dir` 로 앱에 넣음(공방 묶음과 같은 다듬기·검사) → 새 펫.
//! 실패는 숨기지 않음: 동작마다 까닭을 남기고, '없으면 쉬기'인 동작이 실패하면 쉬기 그림으로 대신 넣었다고 알림.
//! 작업 폴더(데이터 폴더 `만든 펫/<시각>-<이름>/`)에 사진·뼈대·받은 그림·칸을 남겨 다시 만들 때 씀.
use crate::config::{self, log};
use crate::{agent, connector, pack, platform};
use image::{imageops, Rgba, RgbaImage};
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

/// 칸 높이(규격 `h`)
pub const CELL_H: u32 = 256;
/// 그림 한 장 = 동작 셋(줄마다 하나) × 칸 넷 — 펫 하나(12동작)를 4장에 끝냄. Gemini 그림 하루 몫이 스무 장 남짓이라
/// 동작마다 한 장(12장)씩 그리면 펫 하나를 다 못 만들었음
const GRID_COLS: u32 = 4;
const GRID_ROWS: u32 = 3;
/// 칸 경계를 찾는 너비(칸 크기의 몫) — 이름 자리에서 이만큼 안쪽·바깥쪽까지 빈 띠를 찾음
const GRID_SLACK: f64 = 0.12;
const SHEET_W: u32 = 1536;
const SHEET_H: u32 = 1024;
/// 처음 그리는 네 장 — 같은 쪽을 보는 동작끼리(한 장 안에서 AI 가 헷갈리지 않게). 쉬기가 맨 앞(크기 기준)
const GROUPS: [[&str; 3]; 4] = [["idle", "think", "work"], ["walk", "climb", "cling"], ["hello", "cheer", "sad"], ["turn", "sleep", "look"]];
/// 못 만든 동작만 모아 다시 그리는 차례 수
const RETRY_ROUNDS: usize = 1;
/// 서 있는 몸이 칸 높이에서 차지하는 몫(나머지는 위 여유) — 공방 FILL
const FILL: f64 = 0.86;
/// 그림 AI 한 번을 기다리는 시간(안티그래비티가 그림을 옮겨 저장하기까지 3분쯤 걸린 적 있음)
const PAINT_SECS: u64 = 15 * 60;
/// 동시에 그리는 동작 수(그 사람 한도를 한꺼번에 쓰지 않게)
const PARALLEL: usize = 2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum View {
    Front,
    Side,
}

pub struct Motion {
    pub id: &'static str,
    pub ko: &'static str,
    /// 그림 AI 에 주는 움직임 설명(공방 catalog.js promptEn)
    pub en: &'static str,
    pub view: View,
    pub looped: bool,
    /// 실패하면 쉬기 그림으로 대신 넣는 동작(공방 '없으면 쉬기') — 꼭 있어야 하는 건 쉬기 하나(pack.rs REQUIRED)
    pub need: bool,
}

const fn m(id: &'static str, ko: &'static str, view: View, looped: bool, need: bool, en: &'static str) -> Motion {
    Motion { id, ko, en, view, looped, need }
}

/// 만드는 동작 — 앱이 늘 쓰는 12개(pack::USED 앞 12). 쉬기가 첫째(크기 기준)
pub const MOTIONS: [Motion; 12] = [
    m("idle", "쉬기", View::Front, true, true, "Stands facing straight forward in place, breathing gently, swaying subtly left and right, blinking once with a curious head tilt."),
    m("walk", "걷기", View::Side, true, true, "Exact 90-degree pure side profile facing right, walking smoothly in place as if on a treadmill with a steady stride."),
    m("turn", "돌아서기", View::Front, false, false, "Starts in exact 90-degree side profile facing right, turns smoothly in place through facing straight forward, and finishes in side profile facing left."),
    m("think", "생각", View::Front, true, true, "Facing front, taps chin thoughtfully while slowly tilting head side to side and glancing upward."),
    m("work", "일하기", View::Front, true, true, "Facing front, works busily on a small laptop with a focused expression and rhythmic typing."),
    m("sleep", "잠", View::Front, true, true, "Lying down asleep on the floor from the very first frame with eyes closed, only breathing slowly and peacefully. It never gets up, sits up or stands during the whole loop."),
    m("hello", "반가움", View::Front, false, true, "Facing front, raises one hand and waves warmly side to side with a friendly bounce, returning cleanly to the front standing pose."),
    m("cheer", "기쁨", View::Front, true, true, "Facing front, raises both arms joyfully with bright eyes, does two cute low hops in place and wiggles happily."),
    m("sad", "시무룩", View::Front, true, true, "Facing front, slowly lowers head with drooping shoulders and looks down softly with a gentle sigh."),
    m("look", "쳐다보기", View::Front, true, false, "Facing front, looks around curiously to the left and to the right by turning only the head, then looks back at the viewer."),
    m("climb", "벽 타기", View::Side, true, false, "Exact 90-degree side profile facing right against an invisible vertical wall on the right edge, hugging it tightly with both arms and both legs like climbing a pole or tree trunk, feet never touching the floor, climbing upward smoothly in place. Never draw any wall."),
    m("cling", "매달리기", View::Side, true, false, "Exact 90-degree side profile facing right, clinging tightly to an invisible vertical wall on the right with both arms and both legs like hugging a pole or tree trunk, feet off the floor, with a subtle swaying motion. Never draw any wall."),
];

pub fn motion(id: &str) -> Option<&'static Motion> {
    MOTIONS.iter().find(|m| m.id == id)
}

/// 몸 기준
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Body {
    Two,
    Four,
    NoLegs,
}

impl Body {
    pub fn id(self) -> &'static str {
        match self {
            Body::Two => "two",
            Body::Four => "four",
            Body::NoLegs => "none",
        }
    }
    pub fn ko(self) -> &'static str {
        match self {
            Body::Two => "두 발",
            Body::Four => "네 발",
            Body::NoLegs => "발 없음",
        }
    }
    pub fn from_id(s: &str) -> Option<Body> {
        match s.trim().to_ascii_lowercase().as_str() {
            "two" | "biped" | "2" => Some(Body::Two),
            "four" | "quadruped" | "4" => Some(Body::Four),
            "none" | "nolegs" | "no legs" | "0" => Some(Body::NoLegs),
            _ => None,
        }
    }
    /// 뼈대 그림 이름 앞: 네 발 = 복댕이, 그 밖 = 루키
    pub fn guide(self) -> &'static str {
        if self == Body::Four { "four" } else { "two" }
    }
    fn line(self) -> &'static str {
        match self {
            Body::Two => "MY CHARACTER stands upright on two legs; keep that body plan even if the pose guide mascot stands on four legs.",
            Body::Four => "MY CHARACTER stands on four legs like an animal; keep that body plan even if the pose guide mascot stands on two legs.",
            Body::NoLegs => "MY CHARACTER has no legs (like a plant, a rock or an object): never give it legs, arms or a new body; show the motion by hopping, leaning, wobbling or sliding instead.",
        }
    }
}

/// 그림을 그리는 AI
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Painter {
    /// 안티그래비티 CLI(agy) — Gemini 구독, generate_image(Nano Banana)
    Gemini,
    /// Codex CLI — ChatGPT 구독, image_gen
    Codex,
    /// Claude Code — 그 사람 계정에 붙은 그림 커넥터(예: 힉스필드 MCP)로
    Claude,
    /// OpenCode — 그 사람이 붙인 그림 도구(MCP·이 컴퓨터의 그림 프로그램)로
    OpenCode,
}

impl Painter {
    /// 자동으로 고르는 차례(그림 도구가 확인된 것 중 먼저) — Claude(붙인 그림 커넥터, 예: Higgsfield)가 첫째,
    /// 안티그래비티(agy 구독 로그인)는 맨 뒤(앱이 부르는 agy 구독 로그인은 구글 정지 사례가 있어 다른 게 없을 때만)
    pub const ALL: [Painter; 4] = [Painter::Claude, Painter::Codex, Painter::OpenCode, Painter::Gemini];
    pub fn id(self) -> &'static str {
        match self {
            Painter::Gemini => "gemini",
            Painter::Codex => "codex",
            Painter::Claude => "claude",
            Painter::OpenCode => "opencode",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Painter::Gemini => "안티그래비티(Gemini)",
            Painter::Codex => "ChatGPT(Codex)",
            Painter::Claude => "Claude",
            Painter::OpenCode => "OpenCode",
        }
    }
    pub fn from_id(s: &str) -> Option<Painter> {
        Painter::ALL.into_iter().find(|p| p.id() == s)
    }
    pub fn find(self) -> Option<PathBuf> {
        match self {
            Painter::Gemini => agent::find(agent::Provider::Gemini),
            Painter::Codex => agent::find(agent::Provider::Codex),
            Painter::Claude => agent::find(agent::Provider::Claude),
            Painter::OpenCode => agent::find(agent::Provider::OpenCode),
        }
    }
}

/// 글로 계획을 묻는 AI(몸·이름·생김새)
#[derive(Clone, Debug)]
pub enum Planner {
    Claude(PathBuf),
    Gemini(PathBuf),
    /// OpenCode — 그 사람이 고른 모델(없으면 OpenCode 기본). 로컬 모델도 됨
    OpenCode(PathBuf, Option<String>),
}

impl Planner {
    pub fn id(&self) -> &'static str {
        match self {
            Planner::Claude(_) => "claude",
            Planner::Gemini(_) => "gemini",
            Planner::OpenCode(..) => "opencode",
        }
    }
}

pub struct Request {
    pub photo: PathBuf,
    /// 사람이 적은 이름(비면 AI 가 지음)
    pub name: String,
    pub painter: Painter,
    pub painter_path: PathBuf,
    pub planner: Option<Planner>,
    /// 사람이 정한 몸(없으면 계획 AI)
    pub body: Option<Body>,
    /// 다시 만들기: 이 작업 폴더에서 이어(만든 동작은 그대로 두고 빠진 것만)
    pub resume: Option<PathBuf>,
    /// 이미 있는 캐릭터 이름(새 이름이 겹치면 "콩이 2"처럼)
    pub taken: Vec<String>,
}

/// 진행 알림
#[derive(Debug)]
pub enum Ev {
    /// 화면에 보낼 것(type: make)
    Json(Value),
    /// 끝 — 넣은 캐릭터
    Done(Result<Made, String>),
}

#[derive(Debug, Clone)]
pub struct Made {
    pub char_id: String,
    pub name: String,
    /// 못 만든 동작과 까닭
    pub failed: Vec<(String, String)>,
    /// 못 만들어 쉬기 그림으로 대신 넣은 꼭 동작
    pub stand_in: Vec<String>,
    pub dir: PathBuf,
    pub body: Body,
    pub secs: u64,
    /// 다시 만들기로 이미 넣은 캐릭터를 덮어씀(새 펫을 또 만들지 않음)
    pub replaced: bool,
    /// 이번에 받은 그림 장수(그림 AI 한도를 얼마나 썼는지)
    pub images: usize,
}

pub struct Handle {
    stop: Arc<AtomicBool>,
}

impl Handle {
    pub fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

type Send2 = Arc<dyn Fn(Ev) + Send + Sync>;

/// 만들기 시작(따로 실을 엶). 알림은 send 로
pub fn start(req: Request, send: impl Fn(Ev) + Send + Sync + 'static) -> Handle {
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    let send: Send2 = Arc::new(send);
    let _ = std::thread::Builder::new().name("pet-make".into()).spawn(move || {
        let t0 = Instant::now();
        // 실 안에서 멈춰도(panic) 늘 끝을 알림 — 안 그러면 앱은 계속 "만드는 중"으로 앎
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(&req, &flag, &send)))
            .unwrap_or_else(|p| Err(crate::lang::tf("만드는 중 앱 안에서 문제가 생겼어요: {why}", &[("why", &p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default())])))
            .map(|mut m| {
            m.secs = t0.elapsed().as_secs();
            m
        });
        match &r {
            Ok(m) => log(format!(
                "사진으로 펫 만듦: {} ({}) {}초 · 그림 {} {}장 · 못 만든 동작 {}",
                m.name,
                m.char_id,
                m.secs,
                req.painter.id(),
                m.images,
                if m.failed.is_empty() { "없음".into() } else { m.failed.iter().map(|(id, why)| format!("{id}({why})")).collect::<Vec<_>>().join(", ") }
            )),
            Err(e) => log(format!("사진으로 펫 못 만듦: {e}")),
        }
        send(Ev::Done(r));
    });
    Handle { stop }
}

fn line(send: &Send2, text: impl Into<String>) {
    send(Ev::Json(json!({ "state": "line", "text": text.into() })));
}

// ---------------------------------------------------------------- 큰 흐름

fn run(req: &Request, stop: &AtomicBool, send: &Send2) -> Result<Made, String> {
    // 작업 폴더 + 사진(PNG, 긴 변 1536 이하 — 그림 AI 가 읽기 쉽고 한도를 덜 씀)
    let dir = match &req.resume {
        Some(d) if d.is_dir() => d.clone(),
        _ => {
            let stamp = chrono::Local::now().format("%m%d-%H%M%S");
            let d = config::data_dir().join("만든 펫").join(format!("{stamp}-{}", safe_name(&req.name)));
            config::make_dir(&d).map_err(|e| crate::lang::tf("작업 폴더를 못 만들었어요: {e}", &[("e", &e)]))?;
            d
        }
    };
    let photo = dir.join("photo.png");
    if req.resume.is_none() || !photo.is_file() {
        line(send, crate::lang::t("사진 읽는 중"));
        let img = read_photo(&req.photo)?;
        img.save(&photo).map_err(|e| crate::lang::tf("사진을 저장하지 못했어요: {e}", &[("e", &e)]))?;
    }
    let mut meta: Value = std::fs::read(dir.join("make.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_else(|| json!({}));

    // 1) 계획
    let (body, name, look) = if let (Some(b), Some(n)) = (Body::from_id(meta["body"].as_str().unwrap_or("")), meta["name"].as_str()) {
        (req.body.unwrap_or(b), if req.name.trim().is_empty() { n.to_owned() } else { req.name.trim().to_owned() }, meta["look"].as_str().unwrap_or("").to_owned())
    } else {
        line(send, crate::lang::t("사진 보고 몸·이름 정하는 중"));
        let p = plan(req, &dir, stop);
        let body = req.body.or(p.as_ref().map(|p| p.0)).unwrap_or(Body::Two);
        let name = if !req.name.trim().is_empty() {
            req.name.trim().to_owned()
        } else {
            p.as_ref().map(|p| p.1.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| "새 펫".into())
        };
        (body, name, p.map(|p| p.2).unwrap_or_default())
    };
    let name: String = name.chars().take(24).collect();
    let name = if req.resume.is_none() { unique_name(&name, &req.taken) } else { name };
    meta["body"] = json!(body.id());
    meta["name"] = json!(name);
    meta["look"] = json!(look);
    meta["painter"] = json!(req.painter.id());
    let _ = std::fs::write(dir.join("make.json"), serde_json::to_vec_pretty(&meta).unwrap_or_default());
    let alts: serde_json::Map<String, Value> = MOTIONS.iter().filter_map(|m| motion_alt(body, m.id).map(|a| (m.id.to_owned(), json!(a)))).collect();
    send(Ev::Json(json!({ "state": "plan", "body": body.id(), "bodyKo": body.ko(), "name": name, "look": look, "dir": dir.to_string_lossy(), "alts": alts })));
    if stop.load(Ordering::SeqCst) {
        return Err(stopped());
    }

    // 2) 그리기 — 그림 한 장에 동작 셋(줄마다 하나, 4칸). 쉬기가 든 장을 먼저(크기 기준), 나머지 장은 둘씩 함께,
    //    못 만든 동작만 모아 한 번 더(빈 줄은 같은 동작을 한 번 더 그려 고를 거리로)
    let total = MOTIONS.len();
    let ctx = Ctx { dir: dir.clone(), body, look: look.clone(), painter: req.painter, painter_path: req.painter_path.clone() };
    let results: Mutex<Vec<(&'static str, Result<Cells, String>)>> = Mutex::new(Vec::new());
    let quota: Mutex<Option<String>> = Mutex::new(None);
    // 이번에 그린 장 번호(화면 "그림 2/4") · 그릴 장 수 · 받은 그림 장수 · 작업 폴더 번호(다시 만들기 때 전 장을 덮지 않게)
    let sheet_n = AtomicUsize::new(0);
    let planned = AtomicUsize::new(0);
    let images = AtomicUsize::new(0);
    let dir_base = std::fs::read_dir(&dir).into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().starts_with("sheet-")).count();

    // done = 결과가 난 동작 수(같은 동작을 다시 그려도 늘지 않음)
    let report = |m: &'static Motion, r: &Result<Cells, String>, done: usize| match r {
        Ok(c) => send(Ev::Json(json!({ "state": "motion", "id": m.id, "ko": m.ko, "ok": true, "done": done, "total": total, "preview": c.preview_url(), "frames": c.frames.len(), "w": c.w, "fps": fps_of(m, c.frames.len()) }))),
        Err(e) => send(Ev::Json(json!({ "state": "motion", "id": m.id, "ko": m.ko, "ok": false, "why": e, "done": done, "total": total }))),
    };
    let put = |m: &'static Motion, r: Result<Cells, String>| {
        let mut v = results.lock().unwrap();
        v.retain(|(id, _)| *id != m.id);
        report(m, &r, v.len() + 1);
        v.push((m.id, r));
    };
    let have = |id: &str| results.lock().unwrap().iter().any(|(i, r)| *i == id && r.is_ok());
    let missing = || MOTIONS.iter().filter(|m| !have(m.id)).collect::<Vec<&'static Motion>>();
    let idle_rel = || results.lock().unwrap().iter().find(|(i, _)| *i == "idle").and_then(|(_, r)| r.as_ref().ok().map(|c| c.rel)).unwrap_or(0.0);
    let halted = || stop.load(Ordering::SeqCst) || quota.lock().unwrap().is_some();

    // 이미 만든 동작(다시 만들기)은 그대로
    for m in MOTIONS.iter() {
        if let Some(c) = Cells::load(&dir.join(m.id)) {
            put(m, Ok(c));
        }
    }

    // 그림 한 장 — 줄마다 동작 → 동작마다 결과. 한도에 걸린 뒤엔 그리지 않고 그 까닭으로 접음
    let sheet = |rows: Vec<&'static Motion>| {
        let ids = distinct(&rows);
        let q = quota.lock().unwrap().clone();
        if let Some(q) = q {
            // 장 번호·"그리는 중" 없이 바로 접음(그리지 않은 장을 화면에 세지 않게)
            for m in ids {
                put(m, Err(q.clone()));
            }
            return;
        }
        let k = sheet_n.fetch_add(1, Ordering::SeqCst) + 1;
        for m in &ids {
            send(Ev::Json(json!({ "state": "making", "id": m.id, "ko": m.ko, "total": total, "sheet": k, "sheets": planned.load(Ordering::SeqCst) })));
        }
        match paint_grid(&ctx, dir_base + k, k, &rows, idle_rel(), stop, send, &images) {
            Ok(per) => {
                for (m, r) in per {
                    put(m, r);
                }
            }
            Err(e) => {
                if why_quota(&e) {
                    *quota.lock().unwrap() = Some(e.clone());
                }
                for m in ids {
                    put(m, Err(e.clone()));
                }
            }
        }
    };
    let run_sheets = |plan: Vec<Vec<&'static Motion>>| {
        let queue: Mutex<VecDeque<Vec<&'static Motion>>> = Mutex::new(plan.into());
        std::thread::scope(|s| {
            // Codex 는 결과를 공용 폴더(generated_images)에서 찾을 수 있어 한 장씩 — 다른 장 그림을 집지 않게
            let parallel = if matches!(req.painter, Painter::Codex | Painter::OpenCode) { 1 } else { PARALLEL };
            for _ in 0..parallel {
                s.spawn(|| loop {
                    if stop.load(Ordering::SeqCst) {
                        break;
                    }
                    let Some(rows) = queue.lock().unwrap().pop_front() else { break };
                    sheet(rows);
                });
            }
        });
    };

    // 쉬기(크기 기준)가 든 장부터 — 쉬기가 안 되면 한 번 더(쉬기 없이는 다른 동작의 크기를 맞출 수 없음)
    let mut idle_tries = 0;
    while !have("idle") {
        let why = results.lock().unwrap().iter().find(|(i, _)| *i == "idle").and_then(|(_, r)| r.as_ref().err().cloned());
        if halted() || idle_tries == 2 {
            if stop.load(Ordering::SeqCst) {
                break;
            }
            note_images(&dir, &mut meta, images.load(Ordering::SeqCst));
            return Err(crate::lang::tf("쉬기 그림을 못 만들었어요 — {why}", &[("why", &why.unwrap_or_else(|| crate::lang::t("까닭 모름").into()))]));
        }
        let plan = plan_sheets(&missing());
        planned.store(sheet_n.load(Ordering::SeqCst) + plan.len(), Ordering::SeqCst);
        sheet(plan[0].clone());
        idle_tries += 1;
    }
    // 나머지 장 → 못 만든 동작만 모아 한 번 더
    for round in 0..=RETRY_ROUNDS {
        if halted() {
            break;
        }
        let left = missing();
        if left.is_empty() {
            break;
        }
        if round > 0 {
            line(send, crate::lang::tf("못 그린 동작 {n}개 다시 그리는 중", &[("n", &left.len())]));
        }
        let plan = plan_sheets(&left);
        planned.store(sheet_n.load(Ordering::SeqCst) + plan.len(), Ordering::SeqCst);
        run_sheets(plan);
    }
    let images = images.load(Ordering::SeqCst);
    note_images(&dir, &mut meta, images);
    if stop.load(Ordering::SeqCst) {
        return Err(crate::lang::t("멈췄어요 — 만든 동작은 작업 폴더에 남아 있어 [다시 만들기]로 이어 갈 수 있어요").into());
    }

    // 3) 묶음 → 앱에 넣기
    line(send, crate::lang::t("펫 묶음 만들어 넣는 중"));
    let results = std::mem::take(&mut *results.lock().unwrap());
    let mut failed = Vec::new();
    let mut made: Vec<(&'static str, Cells)> = Vec::new();
    for (id, r) in results {
        match r {
            Ok(c) => made.push((id, c)),
            Err(e) => failed.push((id.to_owned(), e)),
        }
    }
    failed.sort_by_key(|(id, _)| MOTIONS.iter().position(|m| m.id == id));
    let stand_in: Vec<String> = MOTIONS.iter().filter(|m| m.need && !made.iter().any(|(id, _)| *id == m.id)).map(|m| m.id.to_owned()).collect();
    let pack_dir = dir.join("pack");
    write_pack(&pack_dir, &name, body, &made, &stand_in)?;
    // 다시 만들기면 전에 넣은 캐릭터 자리에 덮어씀(그 캐릭터를 쓰는 펫이 새 그림으로)
    let keep = req.resume.as_ref().and(meta["char"].as_str()).filter(|id| pack::exists(id)).map(str::to_owned);
    let c = pack::import_dir(&pack_dir, keep.as_deref())?;
    meta["char"] = json!(c.id);
    let _ = std::fs::write(dir.join("make.json"), serde_json::to_vec_pretty(&meta).unwrap_or_default());
    Ok(Made { char_id: c.id, name: c.name, failed, stand_in, dir, body, secs: 0, replaced: keep.is_some(), images })
}

struct Ctx {
    dir: PathBuf,
    body: Body,
    look: String,
    painter: Painter,
    painter_path: PathBuf,
}

fn safe_name(s: &str) -> String {
    let t: String = s.trim().chars().filter(|c| c.is_alphanumeric() || *c == ' ' || *c == '-').take(24).collect();
    let t = t.trim().replace(' ', "-");
    if t.is_empty() { "새펫".into() } else { t }
}

/// 사진 → RGBA(긴 변 1536 이하). jpg·png·webp. 맥은 heic 등도 sips 로 바꿔 읽음
fn read_photo(path: &Path) -> Result<RgbaImage, String> {
    let bytes = std::fs::read(path).map_err(|_| crate::lang::t("사진 파일을 읽지 못했어요").to_string())?;
    let img = match image::load_from_memory(&bytes) {
        Ok(i) => i,
        Err(_) => convert_photo(path).ok_or(crate::lang::t("이 사진 형식은 읽지 못해요 — jpg·png·webp 로 넣어 주세요"))?,
    };
    let img = img.to_rgba8();
    let (w, h) = img.dimensions();
    if w < 64 || h < 64 {
        return Err(crate::lang::t("사진이 너무 작아요(64점 넘게)").into());
    }
    let k = 1536.0 / w.max(h) as f64;
    Ok(if k < 1.0 { imageops::resize(&img, (w as f64 * k).round() as u32, (h as f64 * k).round() as u32, imageops::FilterType::Lanczos3) } else { img })
}

#[cfg(target_os = "macos")]
fn convert_photo(path: &Path) -> Option<image::DynamicImage> {
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let out = std::env::temp_dir().join(format!("mypet-photo-{}-{}.png", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
    let ok = Command::new("/usr/bin/sips").args(["-s", "format", "png"]).arg(path).arg("--out").arg(&out).stdout(Stdio::null()).stderr(Stdio::null()).status().ok()?.success();
    let r = ok.then(|| image::open(&out).ok()).flatten();
    let _ = std::fs::remove_file(&out);
    r
}

#[cfg(not(target_os = "macos"))]
fn convert_photo(_: &Path) -> Option<image::DynamicImage> {
    None
}

// ---------------------------------------------------------------- 자식 프로그램

/// 자식 프로그램 꾸밈(agent.rs command 와 같게): PATH, 창 없이·한 칸 낮게(윈도우)·따로 무리(맥), Claude Code 안에서 켠 표시 지우기
pub(crate) fn child(program: &Path) -> Command {
    let mut c = platform::program(program, agent::child_path());
    c.env("PATH", agent::child_path());
    for k in ["CLAUDECODE", "CLAUDE_CODE_ENTRYPOINT", "CLAUDE_CODE_SSE_PORT", "CLAUDE_AGENT_SDK_VERSION"] {
        c.env_remove(k);
    }
    platform::prepare_child(&mut c);
    c
}

/// 돌려 끝까지 기다림(멈춤·시간 넘김이면 통째로 끝냄) → (성공, 표준 출력, 표준 오류)
pub(crate) fn run_child(cmd: Command, stop: &AtomicBool, timeout: Duration) -> Result<(bool, String, String), String> {
    run_child_in(cmd, "", stop, timeout)
}

/// run_child 와 같고, say 를 표준 입력으로 줌(비었으면 닫아 둠)
pub(crate) fn run_child_in(mut cmd: Command, say: &str, stop: &AtomicBool, timeout: Duration) -> Result<(bool, String, String), String> {
    cmd.stdin(if say.is_empty() { Stdio::null() } else { Stdio::piped() }).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut ch = cmd.spawn().map_err(|e| crate::lang::tf("AI 프로그램을 켜지 못했어요: {e}", &[("e", &e)]))?;
    if let Some(mut to) = ch.stdin.take() {
        let say = say.to_owned();
        std::thread::spawn(move || {
            let _ = std::io::Write::write_all(&mut to, say.as_bytes());
        });
    }
    let read = |s: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            if let Some(mut s) = s {
                let _ = s.read_to_end(&mut buf);
            }
            String::from_utf8_lossy(&buf).into_owned()
        })
    };
    let out = read(ch.stdout.take().map(|s| Box::new(s) as Box<dyn Read + Send>));
    let err = read(ch.stderr.take().map(|s| Box::new(s) as Box<dyn Read + Send>));
    let until = Instant::now() + timeout;
    let ok = loop {
        match ch.try_wait() {
            Ok(Some(st)) => break st.success(),
            Ok(None) if !stop.load(Ordering::SeqCst) && Instant::now() < until => std::thread::sleep(Duration::from_millis(200)),
            _ => {
                platform::kill_tree(ch.id());
                let _ = ch.kill();
                let _ = ch.wait();
                return Err(if stop.load(Ordering::SeqCst) { stopped() } else { crate::lang::tf("AI 가 {min}분 안에 끝내지 못했어요", &[("min", &(timeout.as_secs() / 60))]) });
            }
        }
    };
    Ok((ok, out.join().unwrap_or_default(), err.join().unwrap_or_default()))
}

// ---------------------------------------------------------------- 계획

const PLAN_PROMPT: &str = "Look at the image file ./photo.png (read it with your file/image tool). It is a photo or drawing of a character that will become a desktop pet.\n\
Answer with ONE line of JSON only, no other text:\n\
{\"body\":\"two|four|none\",\"name\":\"<a short cute Korean pet name, 2-4 syllables>\",\"look\":\"<one English sentence describing ONLY the character itself: species/type, colors, outfit, notable features. Never mention the background, scenery, lighting or camera>\"}\n\
body: \"two\" if it stands upright on two legs (people, mascots, most cartoon characters), \"four\" if it stands on four legs (dogs, cats, most real animals), \"none\" if it has no legs (plants, rocks, objects, blobs).";

/// 몸·이름·생김새 → (몸, 이름, 생김새). 못 물으면 None(두 발로 감)
fn plan(req: &Request, dir: &Path, stop: &AtomicBool) -> Option<(Body, String, String)> {
    // 따로 된 폴더에 사진만 옮겨 두고 물음 — 도구 설정 파일이 그림 그리는 폴더에 남지 않게.
    // 이름은 동작 이름(그 동작 칸을 두는 폴더)과 겹치지 않게
    let desk = dir.join("plan");
    crate::config::make_dir(&desk).ok()?;
    let got = std::fs::copy(dir.join("photo.png"), desk.join("photo.png")).ok().and_then(|_| plan_in(req, &desk, stop));
    let _ = std::fs::remove_dir_all(&desk);
    got
}

fn plan_in(req: &Request, dir: &Path, stop: &AtomicBool) -> Option<(Body, String, String)> {
    let planner = req.planner.clone().or_else(|| match req.painter {
        Painter::Gemini => Some(Planner::Gemini(req.painter_path.clone())),
        Painter::Claude => Some(Planner::Claude(req.painter_path.clone())),
        Painter::OpenCode => Some(Planner::OpenCode(req.painter_path.clone(), None)),
        Painter::Codex => None,
    })?;
    let provider = match &planner {
        Planner::Claude(_) => agent::Provider::Claude,
        Planner::Gemini(_) => agent::Provider::Gemini,
        Planner::OpenCode(..) => agent::Provider::OpenCode,
    };
    // 사진을 보고 답 한 줄만 받으면 되는 일이라 파일 읽기만
    let look = agent::look_args(provider, dir).map_err(|e| log(format!("펫 만들기 계획 못 함: {e}"))).ok()?;
    let (who, mut cmd) = match &planner {
        Planner::Claude(p) => {
            let mut c = child(p);
            c.args(["-p", PLAN_PROMPT, "--output-format", "json", "--model", "haiku"]).args(&look);
            ("claude", c)
        }
        Planner::Gemini(p) => {
            let mut c = child(p);
            c.args(["-p", PLAN_PROMPT, "--output-format", "json"]).args(&look);
            ("gemini", c)
        }
        Planner::OpenCode(p, model) => {
            let mut c = child(p);
            c.args(["run", "--format", "json", "--file", "photo.png"]).args(&look);
            if let Some(m) = model.as_deref().filter(|m| !m.is_empty()) {
                c.args(["--model", m]);
            }
            c.args(["--", PLAN_PROMPT]);
            ("opencode", c)
        }
    };
    cmd.current_dir(dir);
    let t0 = Instant::now();
    let text = match run_child(cmd, stop, Duration::from_secs(180)) {
        Ok((_, out, _)) => plan_text(&out),
        Err(e) => {
            log(format!("펫 만들기 계획({who}) 못 함: {e}"));
            return None;
        }
    };
    let got = parse_plan(&text);
    log(format!(
        "펫 만들기 계획({who}) {:.0}초: {}",
        t0.elapsed().as_secs_f64(),
        got.as_ref().map_or_else(|| format!("못 읽음 — {}", clip(&text, 160)), |g| format!("{} · {} · {}", g.0.id(), g.1, g.2))
    ));
    got
}

/// 계획 AI 의 출력 → 답 글(Claude·agy 는 JSON 한 덩어리, OpenCode 는 줄마다 JSON 의 text 조각)
fn plan_text(out: &str) -> String {
    if let Ok(v) = serde_json::from_str::<Value>(out.trim()) {
        return v["result"].as_str().or(v["response"].as_str()).unwrap_or("").to_owned();
    }
    let parts: Vec<String> = out
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l.trim()).ok())
        .filter(|v| v["type"] == "text")
        .filter_map(|v| v.pointer("/part/text").and_then(Value::as_str).map(str::to_owned))
        .collect();
    if parts.is_empty() {
        out.to_owned()
    } else {
        parts.join("")
    }
}

fn parse_plan(text: &str) -> Option<(Body, String, String)> {
    let s = text.find('{')?;
    let e = text.rfind('}')?;
    let v: Value = serde_json::from_str(text.get(s..=e)?).ok()?;
    let body = Body::from_id(v["body"].as_str().unwrap_or(""))?;
    let name: String = v["name"].as_str().unwrap_or("").trim().chars().take(12).collect();
    let look: String = v["look"].as_str().unwrap_or("").trim().chars().take(300).collect();
    Some((body, name, look))
}

fn clip(s: &str, n: usize) -> String {
    let t: String = s.trim().chars().take(n).collect();
    t.replace('\n', " ")
}

// ---------------------------------------------------------------- 뼈대(가이드) 시트

/// 표준 동작 뼈대 칸들(투명 바탕) — assets/guide/<four|two>-<동작>.webp(가로로 24칸, 정지 그림은 1칸)
pub fn guide_frames(body: Body, id: &str) -> Option<Vec<RgbaImage>> {
    let (bytes, _) = crate::assets::get(&format!("guide/{}-{id}.webp", body.guide()))?;
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::WebP).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    let n = if w > h * 4 { 24 } else { 1 };
    let cw = w / n;
    Some((0..n).map(|i| imageops::crop_imm(&img, i * cw, 0, cw, h).to_image()).collect())
}

fn sample_idx(n: usize, k: usize, looped: bool) -> Vec<usize> {
    if n <= k {
        return (0..k).map(|i| i * n / k).collect();
    }
    let span = if looped { n } else { n - 1 };
    let div = if looped { k } else { k - 1 } as f64;
    (0..k).map(|i| ((i * span) as f64 / div).round() as usize).map(|i| i.min(n - 1)).collect()
}

/// 뼈대 줄 하나에 넣을 칸 번호(4칸). 돌아서기는 정면 칸이 꼭 들게(옆 → ¾ → 정면 → 반대 옆) — 앱이 정면에서 반으로 나눠 씀(pack turn_parts)
/// 이번에 받은 그림 장수를 make.json 에 더해 둠 — 멈추거나 한도로 끝나도 다시 만들기 때 모두 셈
fn note_images(dir: &Path, meta: &mut Value, n: usize) {
    meta["images"] = json!(meta["images"].as_u64().unwrap_or(0) as usize + n);
    let _ = std::fs::write(dir.join("make.json"), serde_json::to_vec_pretty(meta).unwrap_or_default());
}

fn row_idx(n: usize, m: &Motion) -> Vec<usize> {
    if m.id == "turn" && n >= GRID_COLS as usize {
        return vec![0, n / 3, n / 2, n - 1];
    }
    sample_idx(n, GRID_COLS as usize, m.looped)
}

/// 뼈대를 칸에 넣을 배율 — 그 몸의 모든 동작에 같은 값(한 장 안에서도, 여러 장 사이에서도 크기가 같게). 뼈대 칸은 모두 같은 높이·같은 바닥.
/// 칸 크기는 늘 같으니 몸마다 한 번만 재 둠(장마다 뼈대 12개를 다시 풀지 않게)
fn guide_scale(body: Body, cw: f64, ch: f64) -> Option<f64> {
    static CACHE: [std::sync::OnceLock<Option<f64>>; 3] = [std::sync::OnceLock::new(), std::sync::OnceLock::new(), std::sync::OnceLock::new()];
    let slot = match body {
        Body::Two => 0,
        Body::Four => 1,
        Body::NoLegs => 2,
    };
    *CACHE[slot].get_or_init(|| guide_scale_of(body, cw, ch))
}

fn guide_scale_of(body: Body, cw: f64, ch: f64) -> Option<f64> {
    let (mut canvas_h, mut max_w) = (1.0f64, 1.0f64);
    for m in MOTIONS.iter() {
        let frames = guide_frames(body, m.id)?;
        canvas_h = canvas_h.max(frames[0].height() as f64);
        let boxes: Vec<BoxI> = row_idx(frames.len(), m).into_iter().filter_map(|i| robust_box(&frames[i])).collect();
        if let (Some(x0), Some(x1)) = (boxes.iter().map(|b| b.x).min(), boxes.iter().map(|b| b.x + b.w).max()) {
            max_w = max_w.max((x1 - x0) as f64);
        }
    }
    Some((ch * 0.86 / canvas_h).min(cw * 0.9 / max_w))
}

/// 뼈대 시트(1536×1024 초록, 4칸 × 줄마다 동작 하나) — 칸 가운데·줄 바닥선에 맞춰 같은 배율로
pub fn guide_grid(body: Body, rows: &[&Motion]) -> Option<RgbaImage> {
    let cw = (SHEET_W / GRID_COLS) as f64;
    let ch = (SHEET_H / GRID_ROWS) as f64;
    let k = guide_scale(body, cw, ch)?;
    let mut sheet = RgbaImage::from_pixel(SHEET_W, SHEET_H, Rgba([0, 255, 0, 255]));
    for (r, m) in rows.iter().take(GRID_ROWS as usize).enumerate() {
        let frames = guide_frames(body, m.id)?;
        let picks: Vec<&RgbaImage> = row_idx(frames.len(), m).into_iter().map(|i| &frames[i]).collect();
        let boxes: Vec<BoxI> = picks.iter().filter_map(|f| robust_box(f)).collect();
        let ux0 = boxes.iter().map(|b| b.x).min()? as f64;
        let ux1 = boxes.iter().map(|b| b.x + b.w).max()? as f64;
        for (c, f) in picks.iter().enumerate() {
            let (fw, fh) = f.dimensions();
            let ox = c as f64 * cw + cw / 2.0 - ((ux0 + ux1) / 2.0) * k;
            let oy = r as f64 * ch + ch * 0.95 - fh as f64 * k;
            let big = imageops::resize(*f, ((fw as f64 * k).round() as u32).max(1), ((fh as f64 * k).round() as u32).max(1), imageops::FilterType::Lanczos3);
            imageops::overlay(&mut sheet, &big, ox.round() as i64, oy.round() as i64);
        }
    }
    Some(sheet)
}

/// 몸 기준별 움직임 문장 — 그 몸에 어색한 동작은 바꿔 그림(공방 MF_ALT 와 같은 이름)
pub fn motion_en(body: Body, m: &Motion) -> &'static str {
    match (body, m.id) {
        (Body::NoLegs, "walk") => "Exact 90-degree pure side profile facing right, hopping in place with a soft squash-and-stretch bounce. It has no legs: never draw legs or feet.",
        (Body::NoLegs, "turn") => "Spins smoothly in place from side profile facing right, through facing straight forward, to side profile facing left. It has no legs: never draw legs or feet.",
        (Body::NoLegs, "think") => "Facing front, tilts slowly to one side and back as if thinking, glancing upward.",
        (Body::NoLegs, "work") => "Facing front, looks at a small laptop screen and nods along busily.",
        (Body::NoLegs, "hello") => "Facing front, leans to one side and back twice in a friendly greeting, returning cleanly to the front pose.",
        (Body::NoLegs, "cheer") => "Facing front, bounces happily twice in place and wiggles with bright eyes.",
        (Body::NoLegs, "sleep") => "Facing front, resting still in place asleep from the very first frame with eyes closed, only breathing slowly and peacefully. It never gets up or moves away during the whole loop. It has no legs: never draw legs or feet.",
        (Body::NoLegs, "climb") => "Exact 90-degree side profile facing right, stuck flat against an invisible vertical wall on the right edge, sliding slowly upward in place with a gentle wobble. It has no hands or legs: never draw any. Never draw any wall.",
        (Body::NoLegs, "cling") => "Exact 90-degree side profile facing right, stuck tightly to an invisible vertical wall on the right with a subtle swaying wobble. It has no hands or legs: never draw any. Never draw any wall.",
        (Body::Four, "think") => "Sitting facing front, tilts its head thoughtfully side to side and glances upward.",
        (Body::Four, "work") => "Facing front, taps a small laptop busily with its front paws, focused.",
        (Body::Four, "hello") => "Facing front, raises one front paw and waves it side to side with a friendly bounce, returning cleanly to the front standing pose.",
        (Body::Four, "cheer") => "Facing front, hops happily twice in place on all four legs and wiggles with bright eyes.",
        (Body::Four, "climb") => "Exact 90-degree side profile facing right against an invisible vertical wall on the right edge, gripping it with all four paws like climbing a tree trunk, hind legs never touching the floor, climbing upward smoothly in place. Never draw any wall.",
        (Body::Four, "cling") => "Exact 90-degree side profile facing right, clinging to an invisible vertical wall on the right with all four paws like hugging a tree trunk, hind legs off the floor, with a subtle swaying motion. Never draw any wall.",
        _ => m.en,
    }
}

/// 몸 기준에 따라 바뀌는 동작 이름(화면 "걷기 → 통통 튀기")
pub fn motion_alt(body: Body, id: &str) -> Option<&'static str> {
    Some(match (body, id) {
        (Body::NoLegs, "walk") => "통통 튀기",
        (Body::NoLegs, "turn") => "제자리 빙글",
        (Body::NoLegs, "think") => "기우뚱 생각",
        (Body::NoLegs, "work") => "화면 보며 끄덕",
        (Body::NoLegs, "hello") => "기울여 인사",
        (Body::NoLegs, "climb") => "붙어 미끄러지기",
        (Body::NoLegs, "cling") => "벽에 붙기",
        (Body::Four, "think") => "앉아 갸웃",
        (Body::Four, "work") => "앞발로 톡톡",
        (Body::Four, "hello") => "앞발 흔들기",
        _ => return None,
    })
}

/// 그림 AI 에 주는 글 — 줄마다 어떤 동작인지(몸 기준별 문장) + 크기·화면 조건(크기 같음·몸 전체·안 잘림)
fn grid_prompt(ctx: &Ctx, rows: &[&Motion]) -> String {
    let look = if ctx.look.is_empty() { String::new() } else { format!(" ({})", ctx.look) };
    let cells = GRID_COLS * GRID_ROWS;
    let mut v = vec![
        "Make a 2D sprite sheet for a desktop pet game.".to_owned(),
        format!("Image 1 (photo.png) is MY CHARACTER{look}: copy its exact design, colors, face, proportions and outfit, and ignore the photo background. If the photo shows only part of the body, complete the rest naturally in the same style."),
        format!("Image 2 (guide.png) is a POSE GUIDE sheet: a grid of {GRID_COLS} columns x {GRID_ROWS} rows ({cells} cells). Each ROW is one motion shown in {GRID_COLS} frames, read left to right. A plain placeholder mascot shows the poses."),
        format!("Redraw image 2 cell by cell with MY CHARACTER: keep the same {GRID_COLS}x{GRID_ROWS} grid, the same pose in each cell, the same position in each cell, and the feet on the same ground line in each row. MY CHARACTER must be exactly the same size in all {cells} cells, as big as the mascot, and every cell must show the whole body inside that cell."),
        ctx.body.line().to_owned(),
    ];
    for (i, m) in rows.iter().enumerate() {
        let view = match (m.id, m.view) {
            ("turn", _) => "",
            (_, View::Front) => " (front view, facing the viewer)",
            (_, View::Side) => " (side view, facing right like the guide)",
        };
        let again = if rows[..i].iter().any(|p| p.id == m.id) { " Draw it once more as another take." } else { "" };
        v.push(format!("Row {}: {}{view} — {}{again}", i + 1, m.id, motion_en(ctx.body, m)));
    }
    v.push(format!("Rules: flat pure green (#00FF00) background everywhere, no ground shadow, no text, no numbers, no grid lines or borders, no extra characters, no props except what a row asks for, full body visible in every cell (never crop the head or feet, never let a body cross into the next cell), the character keeps exactly the same size in every cell, no zoom. Output a 3:2 landscape image ({SHEET_W}x{SHEET_H})."));
    v.join("\n")
}

/// 그릴 동작들 → 그림 장들(장마다 줄 3개). 처음 묶음(GROUPS)이 다 있으면 그대로, 모자란 묶음끼리는 차례대로 셋씩 모음.
/// 줄이 모자라면 그 장의 동작을 한 번 더 그려 고를 거리로(늘 같은 4×3 모양). 쉬기가 든 장이 맨 앞
fn plan_sheets(need: &[&'static Motion]) -> Vec<Vec<&'static Motion>> {
    let n = GRID_ROWS as usize;
    let (mut full, mut rest) = (Vec::new(), Vec::new());
    for g in GROUPS.iter() {
        let part: Vec<&'static Motion> = g.iter().filter_map(|id| need.iter().find(|m| m.id == *id).copied()).collect();
        if part.len() == n {
            full.push(part);
        } else {
            rest.extend(part);
        }
    }
    rest.extend(need.iter().filter(|m| !GROUPS.iter().flatten().any(|id| *id == m.id)).copied());
    for c in rest.chunks(n) {
        let mut rows = c.to_vec();
        let mut i = 0;
        while rows.len() < n {
            rows.push(c[i % c.len()]);
            i += 1;
        }
        full.push(rows);
    }
    full.sort_by_key(|rows| !rows.iter().any(|m| m.id == "idle"));
    full
}

/// 같은 동작은 한 번만(차례 그대로)
fn distinct(rows: &[&'static Motion]) -> Vec<&'static Motion> {
    let mut v: Vec<&'static Motion> = Vec::new();
    for m in rows {
        if !v.iter().any(|x| x.id == m.id) {
            v.push(m);
        }
    }
    v
}

/// 그림 한 장: 뼈대 시트 → 그림 AI → 줄마다 칸. Err = 그림을 못 받았거나 모양이 틀림(그 장 동작 모두 다시 그리기 차례로)
#[allow(clippy::too_many_arguments)]
fn paint_grid(ctx: &Ctx, dir_no: usize, k: usize, rows: &[&'static Motion], ref_rel: f64, stop: &AtomicBool, send: &Send2, images: &AtomicUsize) -> Result<Vec<(&'static Motion, Result<Cells, String>)>, String> {
    let work = ctx.dir.join(format!("sheet-{dir_no}"));
    let _ = std::fs::remove_dir_all(&work);
    config::make_dir(&work).map_err(|e| crate::lang::tf("폴더를 못 만들었어요: {e}", &[("e", &e)]))?;
    let guide = guide_grid(ctx.body, rows).ok_or(crate::lang::t("뼈대 그림을 읽지 못했어요"))?;
    guide.save(work.join("guide.png")).map_err(|e| crate::lang::tf("뼈대를 저장하지 못했어요: {e}", &[("e", &e)]))?;
    std::fs::copy(ctx.dir.join("photo.png"), work.join("photo.png")).map_err(|e| crate::lang::tf("사진을 옮기지 못했어요: {e}", &[("e", &e)]))?;
    let prompt = grid_prompt(ctx, rows);
    let _ = std::fs::write(work.join("prompt.txt"), &prompt);
    let ids: Vec<&str> = distinct(rows).iter().map(|m| m.id).collect();
    send(Ev::Json(json!({ "state": "group", "n": k, "ids": ids, "guide": png_url(&guide, 480) })));
    let mut last = String::new();
    // 그림을 못 받았으면(파일 없음 등) 한 번 더. 받은 그림의 모양이 틀리면 그 장은 접음(한 장을 또 쓰지 않고 다시 그리기 차례에 모아서)
    for attempt in 0..2 {
        if stop.load(Ordering::SeqCst) {
            return Err(stopped());
        }
        let sheet = match paint(ctx, &work, &prompt, stop) {
            Ok(img) => img,
            // 한도·멈춤·로그인·그림 도구 없음·받기 실패는 바로 다시 해도 같음(크레딧만 씀)
            Err(e) if why_quota(&e) || why_stopped(&e) || why_login(&e) || why_no_tool(&e) || why_no_refs(&e) || why_fetch(&e) => return Err(e),
            Err(e) => {
                log(format!("펫 만들기 그림 {k}({}) {}번째 실패: {e}", ids.join("·"), attempt + 1));
                last = e;
                continue;
            }
        };
        images.fetch_add(1, Ordering::SeqCst);
        let _ = sheet.save(work.join("sheet.png"));
        send(Ev::Json(json!({ "state": "sheet", "n": k, "ids": ids, "sheet": png_url(&sheet, 480) })));
        let raw = rows_from_grid(&sheet).inspect_err(|e| log(format!("펫 만들기 그림 {k}({}) 못 씀: {e}", ids.join("·"))))?;
        return Ok(pick_rows(&ctx.dir, rows, raw, ref_rel));
    }
    Err(last)
}

/// 줄마다 칸 → 동작마다 결과(같은 동작이 두 줄이면 먼저 된 줄). 쉬기 줄을 먼저 봐 크기 기준으로 — 기준이 없으면 다른 줄은 다시
fn pick_rows(dir: &Path, rows: &[&'static Motion], raw: Vec<Vec<RawCell>>, ref_rel: f64) -> Vec<(&'static Motion, Result<Cells, String>)> {
    let mut ref_rel = ref_rel;
    let mut order: Vec<usize> = (0..rows.len().min(raw.len())).collect();
    order.sort_by_key(|&i| rows[i].id != "idle");
    let mut out: Vec<(&'static Motion, Result<Cells, String>)> = Vec::new();
    for i in order {
        let m = rows[i];
        if out.iter().any(|(x, r)| x.id == m.id && r.is_ok()) {
            continue;
        }
        let r = if ref_rel <= 0.0 && m.id != "idle" { Err(crate::lang::t("쉬기 칸이 안 돼 크기를 맞출 수 없어요").to_owned()) } else { cells_from_raw(raw[i].clone(), ref_rel) };
        if let (true, Ok(c)) = (m.id == "idle", &r) {
            ref_rel = c.rel;
        }
        if let Err(e) = &r {
            log(format!("펫 만들기 {} 줄 {} 못 씀: {e}", m.id, i + 1));
        }
        match out.iter_mut().find(|(x, _)| x.id == m.id) {
            Some(slot) => {
                if r.is_ok() {
                    slot.1 = r;
                }
            }
            None => out.push((m, r)),
        }
    }
    for (m, r) in out.iter_mut() {
        if let Ok(c) = r {
            let w = dir.join(m.id);
            let saved = config::make_dir(&w).map_err(|e| crate::lang::tf("폴더를 못 만들었어요: {e}", &[("e", &e)])).and_then(|_| c.save(&w));
            if let Err(e) = saved {
                *r = Err(e);
            }
        }
    }
    out.sort_by_key(|(m, _)| rows.iter().position(|x| x.id == m.id));
    out
}

/// 그림 AI 한 번 → 받은 그림
fn paint(ctx: &Ctx, work: &Path, prompt: &str, stop: &AtomicBool) -> Result<RgbaImage, String> {
    for f in out_files(work) {
        let _ = std::fs::remove_file(f);
    }
    let started = SystemTime::now();
    let t0 = Instant::now();
    let r = match ctx.painter {
        Painter::Gemini => paint_gemini(&ctx.painter_path, work, prompt, stop),
        Painter::Codex => paint_codex(&ctx.painter_path, work, prompt, stop),
        Painter::Claude => paint_claude(&ctx.painter_path, work, prompt, stop),
        Painter::OpenCode => paint_opencode(&ctx.painter_path, work, prompt, stop),
    };
    let found = out_files(work).into_iter().find(|p| !is_ref_copy(p, work)).or_else(|| match (&ctx.painter, &r) {
        (Painter::Gemini, Ok(conv)) => newest_image(&agy_brain(conv), started, work),
        (Painter::Codex, Ok(file)) => Some(PathBuf::from(file)),
        _ => None,
    });
    log(format!(
        "펫 만들기 그림({}) {:.0}초: {}",
        ctx.painter.id(),
        t0.elapsed().as_secs_f64(),
        match (&found, &r) {
            (Some(p), _) => p.display().to_string(),
            (None, Err(e)) => e.clone(),
            (None, Ok(_)) => "그림 파일 없음".into(),
        }
    ));
    match found {
        Some(p) => image::open(&p).map(|i| i.to_rgba8()).map_err(|e| crate::lang::tf("받은 그림을 읽지 못했어요: {e}", &[("e", &e)])),
        None => Err(r.err().unwrap_or_else(|| crate::lang::t("AI 가 그림 파일을 남기지 않았어요").into())),
    }
}

/// 작업 폴더의 out.* (그림 AI 에게 여기 두라고 함)
fn out_files(work: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(work)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.file_stem().is_some_and(|s| s == "out") && is_image(p))
        .collect();
    v.sort();
    v
}

fn is_image(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg" | "webp"))
}

/// 그림 AI 에게 넘긴 참고 그림(photo.png·guide.png)을 그대로 옮긴 것인가 — 그림 만들기가 실패했는데 복사본을 결과로 잡지 않게
fn is_ref_copy(p: &Path, work: &Path) -> bool {
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
    if stem == "photo" || stem == "guide" {
        return true;
    }
    let Ok(b) = std::fs::read(p) else { return true };
    ["photo.png", "guide.png"].iter().any(|r| std::fs::read(work.join(r)).is_ok_and(|x| x == b))
}

/// 폴더(아래까지) 안에서 그때 이후 생긴 가장 새 그림(참고 그림 복사본은 빼고)
pub(crate) fn newest_image(root: &Path, since: SystemTime, work: &Path) -> Option<PathBuf> {
    let mut best: Option<(SystemTime, PathBuf)> = None;
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            if p.is_dir() {
                if !name.starts_with('.') {
                    stack.push(p);
                }
                continue;
            }
            let Some(t) = e.metadata().ok().and_then(|m| m.modified().ok()) else { continue };
            if is_image(&p) && t >= since && best.as_ref().is_none_or(|(b, _)| t > *b) && !is_ref_copy(&p, work) {
                best = Some((t, p));
            }
        }
    }
    best.map(|(_, p)| p)
}

pub(crate) const SAVE_LINE: &str = "Save the result in the current folder as out.png (or out.jpg if the tool made a JPEG) — copy the generated file there as soon as it exists, without converting or editing it. Do not do anything else and do not ask questions.";

/// 안티그래비티: agy -p … (generate_image). 돌려줌: 대화 번호(그림이 남는 brain 폴더 이름)
fn paint_gemini(agy: &Path, work: &Path, prompt: &str, stop: &AtomicBool) -> Result<String, String> {
    let full = format!(
        "Use your generate_image tool (image generation) to make ONE image. Attach BOTH reference images to the image generation: ./photo.png (image 1) and ./guide.png (image 2).\n\n{prompt}\n\n{SAVE_LINE}"
    );
    let nap = |secs: u64| -> bool {
        for _ in 0..secs {
            if stop.load(Ordering::SeqCst) {
                return false;
            }
            std::thread::sleep(Duration::from_secs(1));
        }
        true
    };
    // 바쁨(구글 서버 자리 없음)은 40·90초 쉬고 두 번 더. 분당 한도(곧 풀림)는 풀릴 때까지 기다렸다 다시 — 실제로
    // "한도"로 접은 뒤 2분 만에 다음 그림이 됨. 풀리는 데 10분 넘게 걸리는 한도만 진짜 한도로 봄.
    let (mut busy_n, mut limit_n) = (0u32, 0u32);
    loop {
        let since = SystemTime::now();
        let mut c = child(agy);
        c.args(["-p", &full, "--output-format", "json"]).args(agent::draw_args(agent::Provider::Gemini, agy, work)?);
        c.current_dir(work);
        let (_, out, err) = run_child(c, stop, Duration::from_secs(PAINT_SECS))?;
        let v: Value = serde_json::from_str(out.trim()).unwrap_or(Value::Null);
        let conv = v["conversation_id"].as_str().unwrap_or("").to_owned();
        if out_files(work).iter().any(|p| !is_ref_copy(p, work)) || (!conv.is_empty() && newest_image(&agy_brain(&conv), since, work).is_some()) {
            return Ok(conv);
        }
        let text = agy_said(&v, &err);
        match gemini_why(&text) {
            Some(why) if why_quota(&why) => {
                let wait = reset_secs(&text).unwrap_or(60);
                if wait > 600 || limit_n >= 4 {
                    return Err(why);
                }
                limit_n += 1;
                log(format!("펫 만들기 그림: Gemini 잠깐 한도 — {}초 기다렸다 다시({limit_n}) · {}", wait + 5, clip(&text, 160)));
                if !nap(wait + 5) {
                    return Err(stopped());
                }
            }
            Some(why) if why_login(&why) => return Err(why),
            Some(why) => {
                if busy_n >= 2 {
                    return Err(why);
                }
                busy_n += 1;
                if !nap(if busy_n == 1 { 40 } else { 90 }) {
                    return Err(stopped());
                }
            }
            None => {
                return Err(if conv.is_empty() {
                    crate::lang::tf("안티그래비티가 답하지 않았어요: {text}", &[("text", &clip(&format!("{out} {err}"), 200))])
                } else {
                    log(format!("펫 만들기 그림: Gemini 답 — {}", clip(&text, 600)));
                    paint_why(&text, "Gemini").unwrap_or_else(|| crate::lang::tf("안티그래비티가 그림을 남기지 않았어요: {text}", &[("text", &clip(v["response"].as_str().unwrap_or(""), 200))]))
                });
            }
        }
    }
}

/// 안티그래비티 답(--output-format json)에서 까닭을 볼 글 — 대화 번호·쓴 양 같은 숫자는 빼고 답·오류만
pub(crate) fn agy_said(v: &Value, err: &str) -> String {
    let error = match &v["error"] {
        Value::Null => String::new(),
        Value::String(e) => e.clone(),
        e => e.to_string(), // { "code": 429, "message": … } 꼴
    };
    format!("{} {error} {err}", v["response"].as_str().unwrap_or(""))
}

/// "Resets in 1m31s" · "Resets in 45s" · "Resets in 2h3m" → 초
/// 한도 글에서 풀리는 때 낱말("1m31s." 등) — "Resets in 1m31s" · "Your quota will reset after 23s" 두 꼴
fn reset_tok(text: &str) -> Option<&str> {
    let low = text.to_ascii_lowercase();
    let at = ["resets in ", "reset after "].iter().find_map(|k| low.find(k).map(|i| i + k.len()))?;
    let rest = &text[at..];
    let end = rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '.')).unwrap_or(rest.len());
    Some(rest[..end].trim_end_matches('.')).filter(|t| !t.is_empty())
}

/// 초 → "4시간 10분" · "1분 31초" · "45초"(사람이 읽는 때 — 화면 말이 영어면 "4h 10m" · "1m 31s" · "45s")
fn ko_dur(secs: u64) -> String {
    let (h, m, s) = (secs / 3600, secs % 3600 / 60, secs % 60);
    if crate::lang::ui() != "ko" {
        return match (h, m) {
            (0, 0) => format!("{s}s"),
            (0, _) if s > 0 => format!("{m}m {s}s"),
            (0, _) => format!("{m}m"),
            (_, 0) => format!("{h}h"),
            _ => format!("{h}h {m}m"),
        };
    }
    match (h, m) {
        (0, 0) => format!("{s}초"),
        (0, _) if s > 0 => format!("{m}분 {s}초"),
        (0, _) => format!("{m}분"),
        (_, 0) => format!("{h}시간"),
        _ => format!("{h}시간 {m}분"),
    }
}

fn reset_secs(text: &str) -> Option<u64> {
    let tok = reset_tok(text)?;
    let (mut total, mut num) = (0f64, String::new());
    for c in tok.chars() {
        if c.is_ascii_digit() || c == '.' {
            num.push(c);
            continue;
        }
        let n: f64 = num.parse().ok()?;
        num.clear();
        total += n * match c {
            'h' => 3600.0,
            'm' => 60.0,
            's' => 1.0,
            _ => return None,
        };
    }
    (total > 0.0 && num.is_empty()).then(|| total.ceil() as u64)
}

/// 안티그래비티 답 글 → 사람이 읽을 까닭(한도·바쁨·로그인). 모르면 None
pub fn gemini_why(text: &str) -> Option<String> {
    gemini_why_as(text, "Gemini")
}

/// gemini_why — 한도 글에 쓸 이름(who)을 골라서
pub fn gemini_why_as(text: &str, who: &str) -> Option<String> {
    use crate::lang;
    let t = text.to_ascii_lowercase();
    if t.contains("resource_exhausted") || t.contains("quota") {
        return Some(match reset_secs(text).map(ko_dur) {
            Some(w) => lang::tf("한도: {who} 사용 한도가 찼어요({w} 뒤 풀려요)", &[("who", &who), ("w", &w)]),
            None => lang::tf("한도: {who} 사용 한도가 찼어요", &[("who", &who)]),
        });
    }
    if t.contains("unavailable") || t.contains("no capacity") || t.contains(" 503") || t.contains("(503") {
        return Some(lang::t("그림 모델이 바빠요(구글 서버에 자리가 없음) — 잠시 뒤 다시").into());
    }
    if t.contains("not logged in") || t.contains("sign in") || t.contains("unauthenticated") || t.contains("login required") {
        return Some(lang::tf("{who} 로그인이 필요해요", &[("who", &lang::t("안티그래비티"))]));
    }
    None
}

/// 그림 서버에 자리가 없다는 답인가(low = 소문자 글). "unavailable" 만으로는 도구가 없다는 말일 수도 있어 넣지 않음
fn no_room(low: &str) -> bool {
    let code = low.match_indices("503").any(|(i, _)| low[..i].ends_with([' ', '(']) && !low[i + 3..].starts_with(|c: char| c.is_ascii_digit()));
    code || ["no capacity", "server capacity", "service unavailable", "temporarily unavailable", "overloaded", "high demand"].iter().any(|k| low.contains(k))
}

/// 어느 그림 AI 든 같은 까닭 둘(서버 자리 없음 · 그림 없음)을 짧은 말로. 모르면 None.
/// 못 그렸다는 답엔 거의 늘 "그림 파일이 안 생겼다"는 말이 따라오니, 그림 없음은 도구가 낸 말만 봄
pub(crate) fn paint_why(text: &str, who: &str) -> Option<String> {
    let low = text.to_lowercase();
    if no_room(&low) {
        return Some(crate::lang::t("그림 서버가 바빠요(자리가 없음) — 잠시 뒤 다시").into());
    }
    ["no image generated", "no images generated", "no image data", "returned no image", "did not return an image"]
        .iter()
        .any(|k| low.contains(k))
        .then(|| crate::lang::tf("{who} 가 그림 없이 답했어요 — 다시 해 보세요", &[("who", &who)]))
}

// 오류 글 갈래 — 오류 글은 화면에 그대로 보여서 화면 말(lang)로 만듦. 갈래는 한국어 원문이든 영어든 같게 머리·낱말로 가름
pub(crate) fn why_quota(e: &str) -> bool {
    e.starts_with("한도") || e.starts_with(crate::lang::t("한도:"))
}

pub(crate) fn why_stopped(e: &str) -> bool {
    e.starts_with("멈췄") || e.starts_with(crate::lang::t("멈췄어요"))
}

pub(crate) fn why_login(e: &str) -> bool {
    e.contains("로그인") || e.contains(crate::lang::t("로그인이 필요해요"))
}

/// 다 만들어졌는데 받지 못함(connector.rs) — 바로 다시 만들면 크레딧이 또 듦
pub(crate) fn why_fetch(e: &str) -> bool {
    e.starts_with(crate::lang::t("만든 결과를 받지 못했어요: {e}").trim_end_matches("{e}"))
}

/// 붙인 그림 도구가 참고 그림을 못 받음(imagetool.rs)
pub(crate) const NO_REFS: &str = "{tool} 에는 참고 그림을 넣을 길이 없어요 — 그림 파일을 받는 도구를 붙이면 돼요";

fn why_no_refs(e: &str) -> bool {
    crate::lang::t(NO_REFS).split("{tool}").all(|x| e.contains(x))
}

fn why_no_tool(e: &str) -> bool {
    e.contains("그림 도구가 없어요") || e.contains(crate::lang::t("그림 도구가 없어요"))
}

/// "멈췄어요"(화면 말)
pub(crate) fn stopped() -> String {
    crate::lang::t("멈췄어요").to_owned()
}

/// 안티그래비티가 대화마다 만든 것을 두는 곳(generate_image 결과도 여기)
pub(crate) fn agy_brain(conv: &str) -> PathBuf {
    let base = config::home().unwrap_or_default().join(".gemini").join("antigravity-cli").join("brain");
    if conv.is_empty() || conv.contains(['/', '\\', '.']) {
        base.join("-")
    } else {
        base.join(conv)
    }
}

/// Codex: codex exec … -i photo -i guide (image_gen 도구). 돌려줌: $CODEX_HOME/generated_images 에 남은 그림
fn paint_codex(codex: &Path, work: &Path, prompt: &str, stop: &AtomicBool) -> Result<String, String> {
    let full = format!(
        "Use the built-in image generation tool (image_gen) to make ONE image. The first attached image is image 1 (photo.png) and the second is image 2 (guide.png); use both as references.\n\n{prompt}\n\n{CODEX_TAIL}"
    );
    let mut c = child(codex);
    c.arg("exec").args(agent::draw_args(agent::Provider::Codex, codex, work)?).args(["--skip-git-repo-check", "--json", "-i", "photo.png", "-i", "guide.png", "--", &full]);
    c.current_dir(work);
    let since = SystemTime::now();
    let (ok, out, err) = run_child(c, stop, Duration::from_secs(PAINT_SECS))?;
    // 그림이 생겼으면 성공(모델 말에 "quota" 같은 낱말이 있어도 한도로 보지 않음)
    codex_image(ok, &out, since, work).map(|p| p.to_string_lossy().into_owned()).ok_or_else(|| codex_why(&out, &err))
}

/// 그림은 Codex 가 제 폴더에 남기고 앱이 찾아 옴
pub(crate) const CODEX_TAIL: &str = "The app that runs you picks up the generated file by itself: do not copy, move or edit it. Do not do anything else and do not ask questions.";

/// 이번 부르기에서 Codex 가 남긴 그림 — 대화 번호 이름의 폴더에서만(함께 그리는 다른 대화의 그림을 집지 않게).
/// 대화 번호를 알려 주지 않는 판이면, 잘 끝났을 때만(ok) 가장 새것
pub(crate) fn codex_image(ok: bool, out: &str, since: SystemTime, work: &Path) -> Option<PathBuf> {
    codex_image_in(&codex_images(), ok, out, since, work)
}

fn codex_image_in(root: &Path, ok: bool, out: &str, since: SystemTime, work: &Path) -> Option<PathBuf> {
    let id = out.lines().filter_map(|l| serde_json::from_str::<Value>(l.trim()).ok()).find_map(|v| v["thread_id"].as_str().map(str::to_owned));
    match id.filter(|i| !i.is_empty() && i.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')) {
        Some(i) => newest_image(&root.join(i), since, work),
        None if ok => newest_image(root, since, work),
        None => None,
    }
}

/// ChatGPT(codex exec --json)가 그림을 남기지 않은 까닭. 한도·로그인은 오류 줄(type 에 error·failed)과 stderr 에서만 —
/// 모델이 한 말에 "quota" 같은 낱말이 있어도 한도로 보지 않음(한도면 남은 장을 모두 접음)
pub(crate) fn codex_why(out: &str, err: &str) -> String {
    use crate::lang;
    let rows: Vec<Value> = out.lines().filter_map(|l| serde_json::from_str(l.trim()).ok()).collect();
    let bad: Vec<&Value> = rows.iter().filter(|v| v["type"].as_str().is_some_and(|t| t.contains("error") || t.contains("failed"))).collect();
    let errs = bad.iter().map(|v| v.to_string()).collect::<Vec<_>>().join("\n");
    let said = rows.iter().rev().filter(|v| v["item"]["type"] == "agent_message").find_map(|v| v["item"]["text"].as_str()).unwrap_or("");
    // 사람이 붙여 둔 도구 서버(MCP)의 로그인·한도 글은 ChatGPT 의 것이 아님
    let low = format!("{errs}\n{err}").to_ascii_lowercase().lines().filter(|l| !l.contains("mcp")).collect::<Vec<_>>().join("\n");
    if low.contains("usage limit") || low.contains("rate limit") || low.contains("quota") {
        return lang::tf("한도: {who} 사용 한도가 찼어요", &[("who", &"ChatGPT")]);
    }
    if low.contains("not logged in") || low.contains("login") {
        return lang::tf("{who} 로그인이 필요해요", &[("who", &"Codex")]);
    }
    if let Some(why) = paint_why(&format!("{low}\n{said}"), "ChatGPT") {
        return why;
    }
    // 화면에는 오류 줄의 글만(마지막 것)
    let last = bad.iter().rev().find_map(|v| v["message"].as_str().or(v["error"]["message"].as_str())).unwrap_or(&errs);
    match [last, said, err].into_iter().find(|t| !t.trim().is_empty()) {
        Some(text) => lang::tf("Codex 가 그림을 못 만들었어요: {text}", &[("text", &clip(text, 200))]),
        None => lang::tf("{who} 가 그림 없이 답했어요 — 다시 해 보세요", &[("who", &"ChatGPT")]),
    }
}

/// Claude·OpenCode: 그 사람이 붙인 그림 도구(커넥터·MCP)로 한 장(connector.rs)
fn paint_connector(p: agent::Provider, bin: &Path, work: &Path, prompt: &str, hint: &str, stop: &AtomicBool) -> Result<String, String> {
    const TASK: &str = "Make ONE picture with the {tool} tool, using BOTH reference pictures: photo.png is image 1 (my character) and guide.png is image 2 (the pose guide sheet). Pick an image model that accepts reference images and a 3:2 landscape aspect ratio.";
    let refs = ["photo.png".to_owned(), "guide.png".to_owned()];
    let ask = connector::Ask { video: false, refs: &refs, task: TASK, prompt, hint, model: None, secs: PAINT_SECS, fixed: false };
    connector::draw(p, bin, work, &ask, stop).map(|()| String::new())
}

fn paint_claude(claude: &Path, work: &Path, prompt: &str, stop: &AtomicBool) -> Result<String, String> {
    paint_connector(agent::Provider::Claude, claude, work, prompt, crate::lang::t("Claude 에 그림 커넥터(예: 힉스필드)를 붙이면 돼요"), stop)
}

fn paint_opencode(oc: &Path, work: &Path, prompt: &str, stop: &AtomicBool) -> Result<String, String> {
    paint_connector(agent::Provider::OpenCode, oc, work, prompt, crate::lang::t("OpenCode 에 그림 도구(MCP)를 붙이면 돼요"), stop)
}

/// 그림 도구로 못 그렸을 때 까닭 한 줄 — 한도는 "한도:" 로 시작(남은 장을 그리지 않게)
pub(crate) fn tool_why(who: &str, said: &str, hint: &str) -> String {
    let low = said.to_lowercase();
    use crate::lang;
    if said.contains("NO_IMAGE_TOOL") {
        return lang::tf("{who} 에 그림 도구가 없어요 — {hint}", &[("who", &who), ("hint", &hint)]);
    }
    if let Some(i) = said.find("LIMIT:") {
        return lang::tf("한도: 그림 도구 한도·크레딧이 찼어요 — {said}", &[("said", &clip(said[i + 6..].trim(), 160))]);
    }
    // 잠깐 막힘(rate limit·429)은 한도로 보지 않음 — 다시 그리기로(한도면 남은 장을 모두 접음)
    if low.contains("usage limit") || low.contains("hit your limit") || low.contains("insufficient credit") || low.contains("not enough credit") {
        return lang::tf("한도: {who} 쪽 한도가 찼어요 — {said}", &[("who", &who), ("said", &clip(said.trim(), 160))]);
    }
    if low.contains("not logged in") || low.contains("please run /login") || low.contains("invalid api key") {
        return lang::tf("{who} 로그인이 필요해요", &[("who", &who)]);
    }
    paint_why(said, who).unwrap_or_else(|| lang::tf("{who} 가 그림을 못 만들었어요: {text}", &[("who", &who), ("text", &clip(said.trim(), 200))]))
}

fn codex_images() -> PathBuf {
    std::env::var_os("CODEX_HOME").map(PathBuf::from).unwrap_or_else(|| config::home().unwrap_or_default().join(".codex")).join("generated_images")
}

// ---------------------------------------------------------------- 칸

#[derive(Clone, Copy, Debug, PartialEq)]
struct BoxI {
    x: u32,
    y: u32,
    w: u32,
    h: u32,
}

/// 잡티(따로 떨어진 점 몇 개)는 빼고 몸통 상자만 — 공방 robustBox
fn robust_box(c: &RgbaImage) -> Option<BoxI> {
    let (w, h) = c.dimensions();
    let mut cols = vec![0u32; w as usize];
    let mut rows = vec![0u32; h as usize];
    let mut any = false;
    for (x, y, p) in c.enumerate_pixels() {
        if p[3] > 40 {
            cols[x as usize] += 1;
            rows[y as usize] += 1;
            any = true;
        }
    }
    if !any {
        return None;
    }
    let tx = ((h as f64 * 0.006).round() as u32).max(1);
    let ty = ((w as f64 * 0.006).round() as u32).max(1);
    let (mut x0, mut x1) = (0i64, w as i64 - 1);
    while x0 < w as i64 && cols[x0 as usize] < tx {
        x0 += 1;
    }
    while x1 > x0 && cols[x1 as usize] < tx {
        x1 -= 1;
    }
    let (mut y0, mut y1) = (0i64, h as i64 - 1);
    while y0 < h as i64 && rows[y0 as usize] < ty {
        y0 += 1;
    }
    while y1 > y0 && rows[y1 as usize] < ty {
        y1 -= 1;
    }
    if x0 >= x1 || y0 >= y1 {
        return None;
    }
    Some(BoxI { x: x0 as u32, y: y0 as u32, w: (x1 - x0 + 1) as u32, h: (y1 - y0 + 1) as u32 })
}

/// 초록 크로마키(공방 keyGreenCanvas — ffmpeg chromakey YUV 거리식 + 가장자리 초록 번짐 억제)
fn key_green(c: &mut RgbaImage) {
    for p in c.pixels_mut() {
        let (r, g, b) = (p[0] as f64, p[1] as f64, p[2] as f64);
        let du = -0.169 * r - 0.331 * g + 0.5 * b + 84.4;
        let dv = 0.5 * r - 0.419 * g - 0.081 * b + 106.8;
        let a = ((((du * du + dv * dv) / 130050.0).sqrt() - 0.2) / 0.1).clamp(0.0, 1.0);
        if a < 1.0 {
            let mx = p[0].max(p[2]);
            if p[1] > mx {
                p[1] = mx;
            }
        }
        p[3] = if a < 0.16 { 0 } else { (a * 255.0).round() as u8 };
    }
}

/// 단색 바탕: 가장자리에서 이어진 비슷한 색을 투명하게
fn cut_bg_edges(c: &mut RgbaImage) {
    let (w, h) = c.dimensions();
    if w < 3 || h < 3 {
        return;
    }
    let corners = [*c.get_pixel(1, 1), *c.get_pixel(w - 2, 1), *c.get_pixel(1, h - 2), *c.get_pixel(w - 2, h - 2)];
    let bg = [0usize, 1, 2].map(|k| corners.iter().map(|p| p[k] as i32).sum::<i32>() / 4);
    let near = |p: &Rgba<u8>| (0..3).map(|k| (p[k] as i32 - bg[k]).abs()).sum::<i32>() < 60;
    let mut seen = vec![false; (w * h) as usize];
    let mut q: VecDeque<(u32, u32)> = VecDeque::new();
    for x in 0..w {
        q.push_back((x, 0));
        q.push_back((x, h - 1));
    }
    for y in 0..h {
        q.push_back((0, y));
        q.push_back((w - 1, y));
    }
    while let Some((x, y)) = q.pop_front() {
        let i = (y * w + x) as usize;
        if seen[i] {
            continue;
        }
        seen[i] = true;
        if !near(c.get_pixel(x, y)) {
            continue;
        }
        c.get_pixel_mut(x, y)[3] = 0;
        if x > 0 {
            q.push_back((x - 1, y));
        }
        if x + 1 < w {
            q.push_back((x + 1, y));
        }
        if y > 0 {
            q.push_back((x, y - 1));
        }
        if y + 1 < h {
            q.push_back((x, y + 1));
        }
    }
}

/// 바탕 종류 — 모서리·위 가운데 다섯 점으로(공방 cornerKind): 투명이면 그대로, 초록이면 키, 그 밖 단색이면 가장자리부터
fn remove_background(c: &mut RgbaImage) {
    let (w, h) = c.dimensions();
    if w < 4 || h < 4 {
        return;
    }
    let pts = [(1, 1), (w - 2, 1), (1, h - 2), (w - 2, h - 2), (w / 2, 1)];
    let (mut green, mut clear) = (0, 0);
    for (x, y) in pts {
        let p = c.get_pixel(x, y);
        if p[3] < 40 {
            clear += 1;
        } else if p[1] > 120 && p[1] as i32 > p[0] as i32 + 50 && p[1] as i32 > p[2] as i32 + 50 {
            green += 1;
        }
    }
    if clear >= 3 {
        return;
    }
    if green >= 3 {
        key_green(c);
    } else {
        cut_bg_edges(c);
    }
}

/// 한 동작의 칸들(높이 256, 너비 같음)
#[derive(Debug)]
pub struct Cells {
    pub frames: Vec<RgbaImage>,
    pub w: u32,
    /// 몸 높이 ÷ 받은 칸 높이(쉬기의 값이 다른 동작의 크기 기준)
    pub rel: f64,
    /// 칸 아래에서 발까지 빈 몫
    pub foot: f64,
}

impl Cells {
    fn sheet(&self) -> RgbaImage {
        let mut s = RgbaImage::new(self.w * self.frames.len() as u32, CELL_H);
        for (i, f) in self.frames.iter().enumerate() {
            imageops::replace(&mut s, f, (i as u32 * self.w) as i64, 0);
        }
        s
    }
    fn save(&self, work: &Path) -> Result<(), String> {
        self.sheet().save(work.join("cells.png")).map_err(|e| crate::lang::tf("칸을 저장하지 못했어요: {e}", &[("e", &e)]))?;
        let meta = json!({ "frames": self.frames.len(), "w": self.w, "rel": self.rel, "foot": self.foot });
        std::fs::write(work.join("cells.json"), meta.to_string()).map_err(|e| crate::lang::tf("칸 정보를 저장하지 못했어요: {e}", &[("e", &e)]))
    }
    fn load(work: &Path) -> Option<Cells> {
        let meta: Value = serde_json::from_slice(&std::fs::read(work.join("cells.json")).ok()?).ok()?;
        let n = meta["frames"].as_u64()? as u32;
        let w = meta["w"].as_u64()? as u32;
        let sheet = image::open(work.join("cells.png")).ok()?.to_rgba8();
        if n == 0 || sheet.width() != w * n || sheet.height() != CELL_H {
            return None;
        }
        let frames = (0..n).map(|i| imageops::crop_imm(&sheet, i * w, 0, w, CELL_H).to_image()).collect();
        Some(Cells { frames, w, rel: meta["rel"].as_f64()?, foot: meta["foot"].as_f64().unwrap_or(0.0) })
    }
    /// 화면 미리 보기(칸 높이 96 — 화면이 steps 로 돌림)
    pub fn preview_url(&self) -> String {
        png_url(&self.sheet(), (96 * self.w * self.frames.len().max(1) as u32 / CELL_H).max(1))
    }
}

/// 이름이 겹치면 뒤에 2·3… 을 붙임
fn unique_name(name: &str, taken: &[String]) -> String {
    let used = |n: &str| taken.iter().any(|t| t.trim() == n);
    if !used(name) {
        return name.to_owned();
    }
    (2..).map(|i| format!("{name} {i}")).find(|n| !used(n)).unwrap_or_else(|| name.to_owned())
}

/// 화면 사진 칸 미리 보기(가로 320 이하 PNG data URL, 못 읽으면 빈 글)
pub fn photo_url(path: &Path) -> String {
    read_photo(path).map(|img| png_url(&img, 320)).unwrap_or_default()
}

/// base64 풀기(화면에서 끌어 놓은 사진 — 공백·줄바꿈 무시, 틀린 글자면 None)
pub fn b64_decode(s: &str) -> Option<Vec<u8>> {
    let val = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        } as u32)
    };
    let clean: Vec<u8> = s.bytes().filter(|c| !c.is_ascii_whitespace() && *c != b'=').collect();
    let mut out = Vec::with_capacity(clean.len() * 3 / 4);
    for chunk in clean.chunks(4) {
        if chunk.len() == 1 {
            return None;
        }
        let mut n = 0u32;
        for (i, &c) in chunk.iter().enumerate() {
            n |= val(c)? << (18 - 6 * i);
        }
        out.push((n >> 16) as u8);
        if chunk.len() > 2 {
            out.push((n >> 8) as u8);
        }
        if chunk.len() > 3 {
            out.push(n as u8);
        }
    }
    Some(out)
}

/// 그림 → data:image/png (가로 max_w 이하로 줄임)
fn png_url(img: &RgbaImage, max_w: u32) -> String {
    let (w, h) = img.dimensions();
    let small;
    let img = if w > max_w && max_w > 0 {
        small = imageops::resize(img, max_w, ((h as f64 * max_w as f64 / w as f64).round() as u32).max(1), imageops::FilterType::Triangle);
        &small
    } else {
        img
    };
    let mut buf = Vec::new();
    if img.write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png).is_err() {
        return String::new();
    }
    format!("data:image/png;base64,{}", crate::voice::base64(&buf))
}

/// 받은 칸 하나
#[derive(Clone)]
struct RawCell {
    /// 바탕 뺀 그림 — 이름 자리 격자 칸 둘레에 여백을 둔 같은 크기(칸끼리 좌표가 같음)
    img: RgbaImage,
    /// 그 안에서 이 칸 몫인 자리(빈 띠 사이) — 몸이 여기 끝에 닿으면 잘린 것
    area: BoxI,
    /// 크기 기준 높이(예전 칸 높이 = 줄 높이 - 위아래 1.5%) — rel 이 판이 바뀌어도 같은 뜻이게
    unit: u32,
}

/// 격자 경계 찾기 — 이름 자리(k × step) 둘레 ±12% 안에서 몸이 가장 적게 걸친 줄을 찾고, 그만큼 빈 줄이 이어진 띠의 가운데로.
/// AI 가 몸을 칸 선에 붙여 그려도(발끝이 선에 닿음) 자르지 않게(고정 자리로 1.5% 깎다 발끝 2~3점이 깎여 '잘림'으로 다시 그림)
fn grid_bounds(cnt: &[u32], n: u32, step: u32) -> Vec<u32> {
    let len = cnt.len() as u32;
    let win = ((step as f64 * GRID_SLACK).round() as u32).max(1);
    let mut b = vec![0u32];
    for k in 1..n {
        let nom = k * step;
        let lo = nom.saturating_sub(win).max(b[b.len() - 1] + 1);
        let hi = (nom + win).min(len.saturating_sub(1)).max(lo);
        let best = (lo..=hi).map(|i| cnt[i as usize]).min().unwrap_or(0);
        let tol = best + 2; // 바탕 뺀 뒤 남은 잡티 몇 점은 빈 줄로
        // 빈 줄이 이어진 띠들 중 가장 긴 것(같으면 이름 자리에 가까운 것)의 가운데
        let (mut pick, mut pick_len, mut pick_d) = (nom.clamp(lo, hi), 0u32, u32::MAX);
        let mut i = lo;
        while i <= hi {
            if cnt[i as usize] > tol {
                i += 1;
                continue;
            }
            let s0 = i;
            while i <= hi && cnt[i as usize] <= tol {
                i += 1;
            }
            let (run, mid) = (i - s0, (s0 + i - 1) / 2);
            let d = mid.abs_diff(nom);
            if run > pick_len || (run == pick_len && d < pick_d) {
                (pick, pick_len, pick_d) = (mid, run, d);
            }
        }
        b.push(pick);
    }
    b.push(len);
    b
}

/// 받은 그림(4칸 × 3줄) → 줄마다 칸(바탕 뺌). 모양이 틀리면 Err(공방 cutSheetRaw)
/// 칸 경계는 고정 자리가 아니라 근처 빈 띠에서 찾음(grid_bounds). 칸 그림은 모두 같은 크기·같은 좌표(이름 자리 칸 + 둘레 여백)라
/// 칸끼리 자리가 그대로 이어짐(걷기 등). AI 가 그린 칸 선·테두리는 지움.
fn rows_from_grid(sheet: &RgbaImage) -> Result<Vec<Vec<RawCell>>, String> {
    let (iw, ih) = sheet.dimensions();
    let ratio = iw as f64 / ih as f64;
    if !(1.1..=2.2).contains(&ratio) {
        return Err(crate::lang::tf("받은 그림이 {cols}×{rows} 칸 모양이 아니에요({iw}×{ih})", &[("cols", &GRID_COLS), ("rows", &GRID_ROWS), ("iw", &iw), ("ih", &ih)]));
    }
    if iw < 600 || ih < 380 {
        return Err(crate::lang::tf("받은 그림이 너무 작아요({iw}×{ih})", &[("iw", &iw), ("ih", &ih)]));
    }
    let cw = iw / GRID_COLS;
    let rh = ih / GRID_ROWS;
    // 바깥 테두리는 예전처럼 1.5% 깎음
    let tx = (cw as f64 * 0.015).round() as u32;
    let ty = (rh as f64 * 0.015).round() as u32;
    let mut m = sheet.clone();
    remove_background(&mut m);
    let on = |m: &RgbaImage, x: u32, y: u32| m.get_pixel(x, y)[3] > 40;
    // AI 가 그린 가로 칸 선(가로로 8할 넘게 찬 줄, 칸 경계 근처) 지우기
    let near = |v: u32, step: u32, n: u32| (0..=n).any(|k| v.abs_diff(k * step) <= (step as f64 * GRID_SLACK) as u32);
    for y in 0..ih {
        if near(y, rh, GRID_ROWS) && (0..iw).filter(|&x| on(&m, x, y)).count() as f64 > iw as f64 * 0.8 {
            (0..iw).for_each(|x| m.get_pixel_mut(x, y)[3] = 0);
        }
    }
    let row_cnt: Vec<u32> = (0..ih).map(|y| (0..iw).filter(|&x| on(&m, x, y)).count() as u32).collect();
    let ys = grid_bounds(&row_cnt, GRID_ROWS, rh);
    let (mx, my) = ((cw as f64 * GRID_SLACK).round() as u32 + 1, (rh as f64 * GRID_SLACK).round() as u32 + 1);
    let (fw, fh) = (cw + mx * 2, rh + my * 2);
    Ok((0..GRID_ROWS)
        .map(|r| {
            let (y0, y1) = (ys[r as usize].max(ty), ys[r as usize + 1].min(ih - ty));
            // 세로 칸 선(이 줄 높이의 95% 넘게 찬 세로줄, 칸 경계 근처) 지우기
            for x in 0..iw {
                if near(x, cw, GRID_COLS) && (y0..y1).filter(|&y| on(&m, x, y)).count() as f64 > (y1 - y0) as f64 * 0.95 {
                    (y0..y1).for_each(|y| m.get_pixel_mut(x, y)[3] = 0);
                }
            }
            let col_cnt: Vec<u32> = (0..iw).map(|x| (y0..y1).filter(|&y| on(&m, x, y)).count() as u32).collect();
            let xs = grid_bounds(&col_cnt, GRID_COLS, cw);
            (0..GRID_COLS)
                .map(|c| {
                    let (x0, x1) = (xs[c as usize].max(tx), xs[c as usize + 1].min(iw - tx));
                    // 이 칸 그림의 왼쪽 위 = 이름 자리 칸 왼쪽 위 - 여백
                    let (ox, oy) = ((c * cw) as i64 - mx as i64, (r * rh) as i64 - my as i64);
                    let mut cell = RgbaImage::new(fw, fh);
                    for y in y0..y1 {
                        for x in x0..x1 {
                            let (cx, cy) = (x as i64 - ox, y as i64 - oy);
                            if cx >= 0 && cy >= 0 && (cx as u32) < fw && (cy as u32) < fh {
                                cell.put_pixel(cx as u32, cy as u32, *m.get_pixel(x, y));
                            }
                        }
                    }
                    let ax0 = (x0 as i64 - ox).clamp(0, fw as i64) as u32;
                    let ax1 = (x1 as i64 - ox).clamp(0, fw as i64) as u32;
                    let ay0 = (y0 as i64 - oy).clamp(0, fh as i64) as u32;
                    let ay1 = (y1 as i64 - oy).clamp(0, fh as i64) as u32;
                    RawCell { img: cell, area: BoxI { x: ax0, y: ay0, w: ax1.saturating_sub(ax0), h: ay1.saturating_sub(ay0) }, unit: rh - ty * 2 }
                })
                .collect()
        })
        .collect())
}

/// 한 동작의 칸들 → 높이 256·같은 너비 칸(공방 normalizeFrames). ref_rel: 쉬기의 몸 높이 몫(0 = 이 동작이 기준)
fn cells_from_raw(raw: Vec<RawCell>, ref_rel: f64) -> Result<Cells, String> {
    if raw.is_empty() {
        return Err(crate::lang::t("칸이 없어요").into());
    }
    let (fw, fh) = raw[0].img.dimensions();
    let unit = raw[0].unit.max(1) as f64;
    let raw_n = raw.len();
    let kept: Vec<(RgbaImage, BoxI, BoxI)> = raw
        .into_iter()
        .filter_map(|RawCell { img, area, .. }| {
            let b = robust_box(&img)?;
            (b.h as f64 > unit * 0.04).then_some((img, b, area))
        })
        .collect();
    // 칸 넷 중 셋은 있어야(하나 빠지면 그 칸 없이 돎)
    let need = (raw_n * 3).div_ceil(4).max(2);
    if kept.len() < need {
        return Err(crate::lang::tf("동작 칸을 {n}개밖에 못 찾았어요", &[("n", &kept.len())]));
    }
    // 칸 끝에 몸이 닿은 칸(머리·발이 잘리거나 옆 칸으로 넘침 — AI 가 칸을 넘겨 그림)이 절반 넘으면 다시
    // 칸 끝 = 이 칸 몫인 자리(빈 띠 사이)의 가장자리
    let cut = kept.iter().filter(|(_, b, a)| b.y <= a.y + 1 || b.y + b.h + 1 >= a.y + a.h || b.x <= a.x + 1 || b.x + b.w + 1 >= a.x + a.w).count();
    if cut * 2 > kept.len() {
        return Err(crate::lang::tf("칸 끝에서 몸이 잘린 칸이 {cut}개예요", &[("cut", &cut)]));
    }
    let kept: Vec<(RgbaImage, BoxI)> = kept.into_iter().map(|(f, b, _)| (f, b)).collect();
    // 크기 튐: 칸마다 몸 높이가 가운데 값의 0.6~1.6 배 밖인 칸이 절반 넘으면 다시(펫의 크기는 늘 같아야 함)
    let mut hs: Vec<u32> = kept.iter().map(|(_, b)| b.h).collect();
    hs.sort_unstable();
    let mid = hs[hs.len() / 2] as f64;
    let odd = kept.iter().filter(|(_, b)| !(0.6..=1.6).contains(&(b.h as f64 / mid))).count();
    if odd * 2 > kept.len() {
        return Err(crate::lang::t("칸마다 몸 크기가 많이 달라요").into());
    }
    let ux0 = kept.iter().map(|(_, b)| b.x).min().unwrap_or(0) as f64;
    let uy0 = kept.iter().map(|(_, b)| b.y).min().unwrap_or(0) as f64;
    let ux1 = kept.iter().map(|(_, b)| b.x + b.w).max().unwrap_or(fw) as f64;
    let uy1 = kept.iter().map(|(_, b)| b.y + b.h).max().unwrap_or(fh) as f64;
    let (w_, h_) = (fw as f64, fh as f64);
    let union_h = uy1 - uy0;
    let rel = union_h / unit;
    let stand_h = if ref_rel > 0.0 { ref_rel * unit / FILL } else { union_h / FILL };
    let pad = (unit * 0.012).round();
    let crop_h = (union_h + pad).max(stand_h);
    let bottom = h_.min(uy1 + pad);
    let cx = (ux0 + ux1) / 2.0;
    let crop_w = (ux1 - ux0 + pad * 2.0).max(crop_h * 0.5);
    // 가로가 너무 넓은 몸(옆모습 네 발 등)은 칸 너비 512 를 넘지 않게 가로에 맞춰 줄임 — 잘라 내지 않음(다리·꼬리가 잘리면 안 됨)
    let k = (CELL_H as f64 / crop_h).min(512.0 / crop_w);
    let crop_h = CELL_H as f64 / k;
    let top = bottom - crop_h;
    let mut cell_w = (crop_w * k).round() as u32;
    cell_w += cell_w % 2;
    let cell_w = cell_w.clamp(32, 512);
    let left = cx - cell_w as f64 / k / 2.0;
    let frames: Vec<RgbaImage> = kept
        .iter()
        .map(|(f, _)| {
            let big = imageops::resize(f, ((w_ * k).round() as u32).max(1), ((h_ * k).round() as u32).max(1), imageops::FilterType::Lanczos3);
            let mut c = RgbaImage::new(cell_w, CELL_H);
            imageops::overlay(&mut c, &big, (-left * k).round() as i64, (-top * k).round() as i64);
            c
        })
        .collect();
    let foot = ((bottom - uy1) / crop_h * 1e4).round() / 1e4;
    Ok(Cells { frames, w: cell_w, rel, foot })
}

// ---------------------------------------------------------------- 묶음

/// 초당 칸 — 8칸일 때 값(공방)을 칸 수에 맞춰 줄임(4칸이면 반: 한 바퀴 길이는 같게)
fn fps_of(m: &Motion, frames: usize) -> u32 {
    let base = if m.id == "sleep" || m.id == "sad" {
        6
    } else if m.looped {
        8
    } else {
        10
    };
    ((base * frames as u32).div_ceil(8)).clamp(3, base)
}

/// pet.json + 칸 그림(iconpet-pet v1). 꼭 동작이 비면 쉬기 칸으로 대신
fn write_pack(dir: &Path, name: &str, body: Body, made: &[(&'static str, Cells)], stand_in: &[String]) -> Result<(), String> {
    let _ = std::fs::remove_dir_all(dir);
    config::make_dir(&dir.join("motions")).map_err(|e| crate::lang::tf("묶음 폴더를 못 만들었어요: {e}", &[("e", &e)]))?;
    let idle = made.iter().find(|(id, _)| *id == "idle").map(|(_, c)| c).ok_or(crate::lang::t("쉬기 그림이 없어요"))?;
    let mut motions = serde_json::Map::new();
    let mut put = |id: &str, m: &Motion, c: &Cells| -> Result<(), String> {
        let file = format!("motions/{id}.png");
        c.sheet().save(dir.join(&file)).map_err(|e| crate::lang::tf("{id} 칸 그림을 저장하지 못했어요: {e}", &[("id", &id), ("e", &e)]))?;
        motions.insert(
            id.to_owned(),
            json!({ "file": file, "frames": c.frames.len(), "w": c.w, "cols": c.frames.len().min(16), "fps": fps_of(m, c.frames.len()), "loop": m.looped, "still": 0, "foot": c.foot }),
        );
        Ok(())
    };
    for (id, c) in made {
        if let Some(m) = motion(id) {
            put(id, m, c)?;
        }
    }
    for id in stand_in {
        if let Some(m) = motion(id) {
            put(id, m, idle)?;
        }
    }
    idle.frames[0].save(dir.join("preview.png")).map_err(|e| crate::lang::tf("미리 보기를 저장하지 못했어요: {e}", &[("e", &e)]))?;
    let man = json!({
        "format": "iconpet-pet", "version": 1,
        "name": name, "made": chrono::Local::now().format("%Y-%m-%d").to_string(),
        "from": if body == Body::Four { "nyangky" } else { "rooki" },
        "h": CELL_H, "foot": idle.foot, "preview": "preview.png",
        "character": { "base": { "body": body.id(), "view": "front" }, "source": "photo" },
        "motions": motions,
    });
    std::fs::write(dir.join("pet.json"), serde_json::to_vec_pretty(&man).unwrap_or_default()).map_err(|e| crate::lang::tf("pet.json 을 저장하지 못했어요: {e}", &[("e", &e)]))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// 가짜 AI 프로그램 — 받은 인자를 제 옆의 args.txt 에 한 줄씩(OpenCode 는 도구 설정도) 적고 said.txt 대로 답함.
    /// 붙은 도구를 물으면 list.txt 대로(그림 도구 하나와 상관없는 도구 하나)
    #[cfg(unix)]
    pub(crate) fn fake_ai(dir: &Path) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        std::fs::create_dir_all(dir).unwrap();
        let bin = dir.join("fake-ai");
        std::fs::write(&bin, format!("#!/bin/sh\n{FAKE_CODEX}{FAKE}")).unwrap();
        std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::write(dir.join("list.txt"), "claude.ai Higgsfield: https://mcp.higgsfield.ai/mcp - ✔ Connected\nnotes: node notes.js - ✔ Connected\n").unwrap();
        bin
    }

    /// Codex 에 붙은 것을 묻는 두 가지의 답
    #[cfg(unix)]
    const FAKE_CODEX: &str = r#"case "$*" in
  "features list") printf 'shell_tool   stable  true\napps   stable  true\nsteer   removed  true\n'; exit 0;;
  *"mcp list --json") echo '[{"name":"comfyui","enabled":true},{"name":"notes","enabled":true},{"name":"old","enabled":false}]'; exit 0;;
esac
"#;

    #[cfg(unix)]
    const FAKE: &str = r#"if [ "$*" = "mcp list" ]; then cat "$(dirname "$0")/list.txt"; exit 0; fi
{ for a in "$@"; do printf '%s\n' "$a"; done; [ -f opencode.json ] && printf 'conf=%s\n' "$(cat opencode.json)"; echo ==END==; } >> "$(dirname "$0")/args.txt"
cat "$(dirname "$0")/said.txt" 2>/dev/null
"#;

    /// 정해 둔 답만 하고 그림은 남기지 않는 가짜 AI
    #[cfg(unix)]
    pub(crate) fn says(dir: &Path, out: &str) -> PathBuf {
        let bin = fake_ai(dir);
        std::fs::write(dir.join("say.txt"), out).unwrap();
        std::fs::write(&bin, format!("#!/bin/sh\n{FAKE_CODEX}cat \"$(dirname \"$0\")/say.txt\"\n")).unwrap();
        bin
    }

    /// 못 그린 그림 AI 가 실제로 한 답(파일 자리만 줄임): (답, 화면에 보일 까닭의 머리)
    pub(crate) const AGY_NO_IMAGE: &str = "Unable to generate the sprite sheet image. The `generate_image` tool was invoked across multiple attempts. Every attempt failed with: `Encountered error in tool execution: image failed to generate: no image generated in response`\n\nBecause no image was produced, `out.png` / `out.jpg` was not created.";
    pub(crate) const AGY_FULL: &str = "Image generation failed and no image was produced:\n\n- First attempt: `image failed to generate: no image generated in response`\n- Second attempt: `transport error (Unavailable, HTTP 503): No capacity available for model gemini-nano-banana-3 on the server`";
    pub(crate) const AGY_LIMIT: &str = "Image generation failed and no `out.png`/`out.jpg` was created:\n- **1st attempt:** `image failed to generate: no image generated in response`\n- **2nd attempt:** `image generation quota exceeded, try again later: transport error (ResourceExhausted, HTTP 429): You have exhausted your capacity on this model. Your quota will reset after 4h52m9s.`";
    pub(crate) fn agy(said: &str) -> String {
        json!({ "conversation_id": "461d3b8e-d3e7-46b0-bdb4-f2658d2a8a6d", "status": "SUCCESS", "response": said, "num_turns": 1, "usage": { "total_tokens": 49338 } }).to_string()
    }
    pub(crate) fn codex(rows: &[Value]) -> String {
        rows.iter().map(|v| format!("{v}\n")).collect()
    }

    /// 펫 만들기: 그림 AI 가 못 그린 까닭을 짧은 말로(그림 없음 · 한도 · 서버 자리 없음)
    #[test]
    #[cfg(unix)]
    fn painter_says_why_no_picture() {
        let dir = std::env::temp_dir().join(format!("mypet-why-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let stop = AtomicBool::new(false);
        let gem = |said: &str| paint_gemini(&says(&dir, &agy(said)), &dir, "x", &stop).unwrap_err();
        assert_eq!(gem(AGY_NO_IMAGE), "Gemini 가 그림 없이 답했어요 — 다시 해 보세요");
        assert_eq!(gem(AGY_LIMIT), "한도: Gemini 사용 한도가 찼어요(4시간 52분 뒤 풀려요)");
        assert_eq!(gemini_why(AGY_FULL).unwrap(), "그림 모델이 바빠요(구글 서버에 자리가 없음) — 잠시 뒤 다시");
        assert_eq!(gem("I can't draw this character."), "안티그래비티가 그림을 남기지 않았어요: I can't draw this character.", "모르는 까닭은 AI 의 말 그대로");
        assert_eq!(gem("I can't do this without an image of the character."), "안티그래비티가 그림을 남기지 않았어요: I can't do this without an image of the character.", "그림을 달라는 말은 그림 없음이 아님");
        assert!(gemini_why(&agy_said(&json!({ "response": "", "error": { "code": 429, "message": "RESOURCE_EXHAUSTED: quota reached. Resets in 2h3m" } }), "")).unwrap().starts_with("한도: Gemini"), "오류가 묶음 꼴이어도 까닭을 봄");
        let gpt = |rows: &[Value]| paint_codex(&says(&dir, &codex(rows)), &dir, "x", &stop).unwrap_err();
        let refused = codex(&[json!({ "type": "item.completed", "item": { "type": "agent_message", "text": "I can't draw this character." } })]);
        assert_eq!(codex_why(&refused, "The figma MCP server is not logged in. Run `codex mcp login figma`."), "Codex 가 그림을 못 만들었어요: I can't draw this character.", "붙인 도구 서버의 로그인은 Codex 로그인이 아님");
        assert_eq!(codex_why(&refused, "Error: Not logged in"), "Codex 로그인이 필요해요");
        let cut = format!("{}\n{}", json!({ "type": "error", "message": "Reconnecting... 1/5" }), json!({ "type": "turn.failed", "error": { "message": "stream disconnected before completion" } }));
        assert!(why_no_refs("flux 에는 참고 그림을 넣을 길이 없어요 — 그림 파일을 받는 도구를 붙이면 돼요") && !why_no_refs("그림 도구가 없어요"));
        assert_eq!(codex_why(&cut, ""), "Codex 가 그림을 못 만들었어요: stream disconnected before completion", "오류 줄은 글만");
        assert_eq!(gpt(&[json!({ "type": "turn.completed" })]), "ChatGPT 가 그림 없이 답했어요 — 다시 해 보세요");
        assert_eq!(gpt(&[json!({ "type": "item.completed", "item": { "type": "agent_message", "text": "I can't draw this character." } })]), "Codex 가 그림을 못 만들었어요: I can't draw this character.");
        assert_eq!(gpt(&[json!({ "type": "turn.failed", "error": { "message": "unexpected status 503 Service Unavailable" } })]), "그림 서버가 바빠요(자리가 없음) — 잠시 뒤 다시");
        assert_eq!(gpt(&[json!({ "type": "error", "message": "You've hit your usage limit. Try again at 5:00 PM." })]), "한도: ChatGPT 사용 한도가 찼어요");
        let _ = std::fs::remove_dir_all(&dir);
        // 붙인 그림 도구(힉스필드 등)
        assert_eq!(tool_why("Claude", "generate_image failed: 503 Service Unavailable", ""), "그림 서버가 바빠요(자리가 없음) — 잠시 뒤 다시");
        assert_eq!(tool_why("OpenCode", "The job finished but returned no image.", ""), "OpenCode 가 그림 없이 답했어요 — 다시 해 보세요");
        assert!(tool_why("Claude", "Stopped after 5031 tokens", "").starts_with("Claude 가 그림을 못 만들었어요"), "503 으로 시작하는 다른 숫자");
        assert!(tool_why("Claude", "The upload tool is unavailable in this session.", "").starts_with("Claude 가 그림을 못 만들었어요"), "도구가 없다는 말은 서버가 바쁜 것이 아님");
    }

    /// 가짜 AI 가 받은 인자에서 그림 도구 밖의 것이 닫혔는지(부른 것 모두). id = 그림 도구 서버
    #[cfg(unix)]
    pub(crate) fn closed(work: &Path, id: &str) -> bool {
        let all = std::fs::read_to_string(work.join("args.txt")).unwrap();
        let _ = std::fs::remove_file(work.join("args.txt"));
        all.split("==END==\n").filter(|s| !s.is_empty()).all(|c| closed_one(c, id))
    }

    #[cfg(unix)]
    fn closed_one(call: &str, id: &str) -> bool {
        let a: Vec<String> = call.lines().map(str::to_owned).collect();
        let after = |x: &str| a.iter().position(|y| y == x).and_then(|i| a.get(i + 1)).cloned().unwrap_or_default();
        let has = |x: &str, y: &str| a.windows(2).any(|w| w[0] == x && w[1] == y);
        let codex = has("--sandbox", "read-only")
            && has("-c", r#"approval_policy="never""#)
            && ["shell_tool", "apps"].iter().all(|k| has("--disable", k))
            && has("-c", r#"mcp_servers={"comfyui"={enabled=false},"notes"={enabled=false}}"#);
        let deny = a.iter().position(|x| x == "--settings").and_then(|i| std::fs::read_to_string(&a[i + 1]).ok());
        let agy = deny.is_some_and(|d| ["command(*)", "write_file(*)", "mcp(*)", "read_url(*)"].iter().all(|k| d.contains(k)));
        let mine = |t: &str, pre: &str| t.len() > pre.len() && t.starts_with(pre) && !t.ends_with("sandbox_exec") && !t.ends_with("run_script");
        let agent: Value = serde_json::from_str(&after("--agents")).unwrap_or_default();
        let seen: Vec<&str> = agent["iconpet-only"]["tools"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        // 고르기만 하는 부르기는 도구가 보이되 미리 허락된 것이 없음
        let allowed = after("--allowedTools");
        let claude = has("--permission-mode", "dontAsk")
            && has("--tools", "")
            && has("--agent", "iconpet-only")
            && !seen.is_empty()
            && seen.iter().all(|t| mine(t, &format!("mcp__{id}__")))
            && (allowed.is_empty() || (allowed == seen.join(",") && !allowed.contains('*')));
        let conf: Value = a.iter().find_map(|l| serde_json::from_str(l.strip_prefix("conf=")?).ok()).unwrap_or_default();
        let auto = a.iter().any(|x| x == "--auto");
        let rule = |t: &str, r: &Value| mine(t, &format!("{id}_")) && if t.contains('*') { r == "ask" && !auto } else { r == "allow" };
        let only = |v: &Value| v["*"] == "deny" && v.as_object().unwrap().iter().filter(|(_, r)| *r != "deny").all(|(t, r)| rule(t, r));
        let opencode = has("--agent", "iconpet-only") && conf["permission"].is_object() && only(&conf["permission"]) && only(&conf["agent"]["iconpet-only"]["permission"]);
        !a.iter().any(|x| x == "--dangerously-bypass-approvals-and-sandbox" || x == "bypassPermissions") && (codex || agy || claude || opencode)
    }

    /// 그림을 그릴 때 여는 것 — ChatGPT·Gemini 는 제 그림 도구만, Claude·OpenCode 는 붙인 그림 도구만
    #[test]
    #[cfg(unix)]
    fn painting_opens_the_picture_tool() {
        let top = std::env::temp_dir().join(format!("mypet-paint-{}", std::process::id()));
        let stop = AtomicBool::new(false);
        let dir = top.join("hf");
        let bin = fake_ai(&dir);
        let _ = paint_gemini(&bin, &dir, "x", &stop);
        assert!(closed(&dir, ""), "Gemini");
        let _ = paint_codex(&bin, &dir, "x", &stop);
        assert!(closed(&dir, ""), "ChatGPT");
        let _ = paint_claude(&bin, &dir, "x", &stop);
        assert!(closed(&dir, "claude_ai_Higgsfield"), "Claude");
        let _ = paint_opencode(&bin, &dir, "x", &stop);
        assert!(closed(&dir, "claude_ai_Higgsfield"), "OpenCode");
        // 다른 그림 도구 — 고르기와 그리기 둘 다
        for p in [agent::Provider::Claude, agent::Provider::OpenCode] {
            let dir = top.join(p.id());
            let bin = fake_ai(&dir);
            std::fs::write(dir.join("list.txt"), "comfyui: uvx comfy-mcp - ✔ Connected\nnotes: node notes.js - ✔ Connected\n").unwrap();
            let said = r#"{"make":"create_image","also":["get_image","run_script"],"refs":"path"}"#;
            let out = if p == agent::Provider::Claude { json!({ "type": "result", "result": said }) } else { json!({ "type": "text", "part": { "text": said } }) };
            std::fs::write(dir.join("said.txt"), out.to_string()).unwrap();
            for f in ["photo.png", "guide.png"] {
                std::fs::write(dir.join(f), f).unwrap();
            }
            let r = if p == agent::Provider::Claude { paint_claude(&bin, &dir, "x", &stop) } else { paint_opencode(&bin, &dir, "x", &stop) };
            let all = std::fs::read_to_string(dir.join("args.txt")).unwrap();
            assert!(r.is_err() && all.matches("==END==").count() == 2 && all.contains("get_image"), "{r:?} {all}");
            assert!(closed(&dir, "comfyui"), "{} {all}", p.label());
        }
        let _ = std::fs::remove_dir_all(&top);
    }

    /// 진짜 Codex 로 한 장(구독 한도를 씀, CODEX_BIN 은 부를 프로그램): cargo test live_codex_one -- --ignored --nocapture
    #[test]
    #[ignore]
    fn live_codex_one() {
        let bin = std::env::var_os("CODEX_BIN").map(PathBuf::from).or_else(|| agent::find(agent::Provider::Codex)).expect("Codex 를 못 찾음");
        let work = std::env::temp_dir().join(format!("mypet-codexlive-{}", std::process::id()));
        std::fs::create_dir_all(&work).unwrap();
        for f in ["photo.png", "guide.png"] {
            RgbaImage::from_fn(256, 256, |x, y| image::Rgba([x as u8, y as u8, f.len() as u8, 255])).save(work.join(f)).unwrap();
        }
        let r = paint_codex(&bin, &work, "A small red apple on a white table.", &AtomicBool::new(false));
        eprintln!("{} {r:?}", bin.display());
        let _ = std::fs::remove_dir_all(&work);
        assert!(r.is_ok_and(|p| Path::new(&p).is_file()));
    }

    /// Codex 가 남긴 그림은 그 대화의 폴더에서 — 함께 그리는 다른 그림과 섞이지 않게
    #[test]
    fn codex_picture_of_this_talk() {
        let dir = std::env::temp_dir().join(format!("mypet-codeximg-{}", std::process::id()));
        let since = SystemTime::now() - Duration::from_secs(5);
        for (d, f) in [("aa-1", "mine.png"), ("bb-2", "other.png"), ("cc-3", "")] {
            std::fs::create_dir_all(dir.join(d)).unwrap();
            if !f.is_empty() {
                std::fs::write(dir.join(d).join(f), f).unwrap();
            }
        }
        let out = |id: &str| format!("log\n{}\n", json!({ "type": "thread.started", "thread_id": id }));
        let name = |ok: bool, o: &str| codex_image_in(&dir, ok, o, since, &dir).map(|p| p.file_name().unwrap().to_string_lossy().into_owned());
        assert_eq!(name(true, &out("aa-1")).unwrap(), "mine.png");
        assert_eq!(name(false, &out("bb-2")).unwrap(), "other.png");
        assert!(name(true, &out("cc-3")).is_none() && name(true, &out("dd-4")).is_none(), "이번에 남긴 것이 없음");
        assert!(name(true, "").is_some() && name(false, "").is_none(), "대화 번호를 모르면 잘 끝났을 때만 가장 새것");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 뒤죽박죽 글에도 멈추지 않음
    #[test]
    fn odd_text() {
        crate::oddtext::each(|s| {
            parse_plan(s);
            plan_text(s);
            gemini_why(&format!("quota {s}"));
            gemini_why(&format!("quota resets in {s}"));
            tool_why("AI", &format!("{s}LIMIT:{s}"), "");
            b64_decode(s);
            safe_name(s);
        });
    }

    #[test]
    fn guides_cover_every_motion_and_body() {
        for body in [Body::Two, Body::Four] {
            for m in &MOTIONS {
                let f = guide_frames(body, m.id).unwrap_or_else(|| panic!("뼈대 없음: {}-{}", body.guide(), m.id));
                assert!(f.len() == 24 || f.len() == 1, "{} {}", body.guide(), m.id);
            }
            // 처음 네 장: 줄마다 뼈대가 그려지고, 쉬기 몸 높이가 어느 장에서나 같음(같은 배율)
            for g in GROUPS.iter() {
                let rows: Vec<&Motion> = g.iter().map(|id| motion(id).unwrap()).collect();
                let s = guide_grid(body, &rows).expect("시트");
                assert_eq!(s.dimensions(), (SHEET_W, SHEET_H));
                let rh = SHEET_H / GRID_ROWS;
                for r in 0..GRID_ROWS {
                    let row = imageops::crop_imm(&s, 0, r * rh, SHEET_W, rh).to_image();
                    let drawn = row.pixels().filter(|p| !(p[1] == 255 && p[0] == 0 && p[2] == 0)).count();
                    assert!(drawn > 4_000, "{} {} 빈 줄", body.guide(), g[r as usize]);
                }
            }
            let a = guide_grid(body, &[&MOTIONS[0], &MOTIONS[0], &MOTIONS[0]]).unwrap();
            let b = guide_grid(body, &[motion("walk").unwrap(), &MOTIONS[0], &MOTIONS[0]]).unwrap();
            assert_eq!(imageops::crop_imm(&a, 0, 341, 384, 341).to_image(), imageops::crop_imm(&b, 0, 341, 384, 341).to_image(), "다른 장에서도 쉬기 뼈대가 같은 크기");
        }
    }

    #[test]
    fn four_sheets_for_a_pet_and_retries_packed() {
        let all: Vec<&'static Motion> = MOTIONS.iter().collect();
        let plan = plan_sheets(&all);
        let ids: Vec<Vec<&str>> = plan.iter().map(|r| r.iter().map(|m| m.id).collect()).collect();
        assert_eq!(ids, GROUPS.iter().map(|g| g.to_vec()).collect::<Vec<_>>(), "펫 하나 = 4장");
        // 다시 그리기: 빠진 다섯 개 → 2장(줄이 모자라면 같은 동작을 한 번 더)
        let again: Vec<&'static Motion> = ["cheer", "sad", "look", "climb", "cling"].iter().map(|id| motion(id).unwrap()).collect();
        let plan = plan_sheets(&again);
        assert_eq!(plan.len(), 2);
        assert!(plan.iter().all(|r| r.len() == GRID_ROWS as usize));
        for m in &again {
            assert!(plan.iter().flatten().any(|x| x.id == m.id), "{}", m.id);
        }
        // 쉬기가 빠졌으면 쉬기 든 장이 맨 앞
        let plan = plan_sheets(&[motion("walk").unwrap(), motion("think").unwrap(), &MOTIONS[0]]);
        assert_eq!(plan[0][0].id, "idle");
        assert_eq!(plan_sheets(&[motion("sad").unwrap()])[0].iter().map(|m| m.id).collect::<Vec<_>>(), ["sad", "sad", "sad"]);
        // 돌아서기 4칸엔 정면 칸이 꼭(앱이 정면에서 반으로 나눔)
        assert_eq!(row_idx(24, motion("turn").unwrap()), [0, 8, 12, 23]);
        // 4칸이면 한 바퀴 길이가 같게 느리게
        assert_eq!(fps_of(&MOTIONS[0], 8), 8);
        assert_eq!(fps_of(&MOTIONS[0], 4), 4);
        assert_eq!(fps_of(motion("walk").unwrap(), 4), 4);
        assert_eq!(fps_of(motion("turn").unwrap(), 4), 5);
        assert_eq!(fps_of(motion("sleep").unwrap(), 4), 3);
    }

    /// 그림 한 장(쉬기·생각·일하기)만 실제로 — 크레딧을 아끼며 그림 AI 길을 확인
    /// MYPET_DATA_DIR=/tmp/x MYPET_MAKE_PHOTO=사진 MYPET_MAKE_PAINTER=claude [MYPET_MAKE_LOOK=생김새] cargo test one_sheet_real -- --ignored --nocapture
    #[test]
    #[ignore]
    fn one_sheet_real() {
        assert!(std::env::var("MYPET_DATA_DIR").is_ok(), "운영 데이터 폴더를 건드리지 않게 MYPET_DATA_DIR 를 정해 주세요");
        let photo = PathBuf::from(std::env::var("MYPET_MAKE_PHOTO").expect("MYPET_MAKE_PHOTO"));
        let painter = Painter::from_id(&std::env::var("MYPET_MAKE_PAINTER").unwrap_or_else(|_| "claude".into())).unwrap();
        let painter_path = painter.find().expect("그림 AI 가 없음");
        let dir = config::data_dir().join("one-sheet");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        image::open(&photo).unwrap().save(dir.join("photo.png")).unwrap();
        let look = std::env::var("MYPET_MAKE_LOOK").unwrap_or_else(|_| "the character in the photo".into());
        let ctx = Ctx { dir: dir.clone(), body: Body::Two, look, painter, painter_path };
        let rows: Vec<&'static Motion> = GROUPS[0].iter().map(|id| motion(id).unwrap()).collect();
        let images = AtomicUsize::new(0);
        let stop = AtomicBool::new(false);
        let t0 = Instant::now();
        let send: Send2 = Arc::new(move |e: Ev| {
            if let Ev::Json(mut v) = e {
                for k in ["guide", "sheet", "preview"] {
                    if v[k].is_string() {
                        v[k] = json!("(그림)");
                    }
                }
                println!("[{:>5.0}초] {v}", t0.elapsed().as_secs_f64());
            }
        });
        let r = paint_grid(&ctx, 1, 1, &rows, 0.0, &stop, &send, &images);
        println!("받은 그림 {}장 · 작업 폴더 {}", images.load(Ordering::SeqCst), dir.display());
        let per = r.expect("그림 한 장");
        for (m, c) in &per {
            match c {
                Ok(c) => println!("{}: 됨 {}칸 너비 {}", m.id, c.frames.len(), c.w),
                Err(e) => println!("{}: 못 함 — {e}", m.id),
            }
        }
        assert!(per.iter().any(|(_, c)| c.is_ok()), "한 동작도 못 만듦");
    }

    #[test]
    fn tool_painter_reasons() {
        assert!(tool_why("Claude", "NO_IMAGE_TOOL", "붙이면 돼요").contains("그림 도구가 없어요"));
        assert!(tool_why("Claude", "LIMIT: Not enough credits", "").starts_with("한도:"));
        assert!(tool_why("Claude", "You've hit your limit · resets 5pm", "").starts_with("한도:"));
        assert!(tool_why("OpenCode", "something broke", "").starts_with("OpenCode 가 그림을 못 만들었어요"));
        assert_eq!(Painter::from_id("claude"), Some(Painter::Claude));
        assert_eq!(Painter::ALL[0], Painter::Claude);
        assert_eq!(Painter::ALL[Painter::ALL.len() - 1], Painter::Gemini);
    }

    #[test]
    fn grid_prompt_names_every_row_and_keeps_size_rules() {
        let ctx = Ctx { dir: PathBuf::new(), body: Body::NoLegs, look: "a round green cactus".into(), painter: Painter::Gemini, painter_path: PathBuf::new() };
        let rows: Vec<&Motion> = ["walk", "climb", "walk"].iter().map(|id| motion(id).unwrap()).collect();
        let t = grid_prompt(&ctx, &rows);
        assert!(t.contains("Row 1: walk") && t.contains("Row 2: climb") && t.contains("Row 3: walk"), "{t}");
        assert!(t.contains("another take"));
        assert!(t.contains("same size in all 12 cells") && t.contains("never crop the head or feet") && t.contains("no zoom"));
        assert!(t.contains("never draw legs"), "발 없음 몸 문장");
    }

    #[test]
    fn plan_reads_json_line() {
        let (b, n, l) = parse_plan("sure:\n{\"body\":\"four\",\"name\":\"콩이\",\"look\":\"a white fluffy dog\"}").unwrap();
        assert_eq!(b, Body::Four);
        assert_eq!(n, "콩이");
        assert_eq!(l, "a white fluffy dog");
        assert!(parse_plan("no json").is_none());
        assert!(parse_plan("{\"body\":\"six\"}").is_none());
    }

    #[test]
    fn gemini_reasons() {
        let q = gemini_why("RESOURCE_EXHAUSTED (code 429): Individual quota reached. Please upgrade your subscription to increase your limits. Resets in 1m31s.").unwrap();
        assert!(q.starts_with("한도") && q.contains("1분 31초"), "{q}");
        assert!(gemini_why("UNAVAILABLE (HTTP 503): No capacity available for model gemini-nano-banana-3").unwrap().contains("바빠요"));
        assert!(gemini_why("all good").is_none());
    }

    /// 가짜 그림 AI 시트(4칸 × 3줄, 줄 높이 341) — 줄마다 몸 위·아래(ys, 줄 위에서)
    fn fake_grid(bg: Rgba<u8>, body: Rgba<u8>, rows: [(u32, u32); 3], half_w: u32) -> RgbaImage {
        let mut s = RgbaImage::from_pixel(SHEET_W, SHEET_H, bg);
        for (r, ys) in rows.iter().enumerate() {
            for c in 0..GRID_COLS {
                let (cx, cy) = (c * 384 + 192, r as u32 * 341);
                for y in cy + ys.0..cy + ys.1 {
                    for x in cx - half_w + c * 2..cx + half_w + c * 2 {
                        s.put_pixel(x, y, body);
                    }
                }
            }
        }
        s
    }
    fn fake_sheet(bg: Rgba<u8>, body: Rgba<u8>, ys: (u32, u32), half_w: u32) -> RgbaImage {
        fake_grid(bg, body, [ys; 3], half_w)
    }
    /// 시트의 첫 줄 → 칸
    fn cells_from_sheet(sheet: &RgbaImage, ref_rel: f64) -> Result<Cells, String> {
        cells_from_raw(rows_from_grid(sheet)?.remove(0), ref_rel)
    }

    /// 가짜 그림 AI 시트(초록 바탕 4칸 × 3줄, 칸마다 같은 크기 몸) → 줄마다 칸 4개, 높이 256, 발이 칸 아래
    #[test]
    fn cells_from_green_sheet() {
        let s = fake_sheet(Rgba([0, 255, 0, 255]), Rgba([200, 120, 60, 255]), (60, 320), 60);
        let c = cells_from_sheet(&s, 0.0).unwrap();
        assert_eq!(c.frames.len(), 4);
        assert!(c.frames.iter().all(|f| f.height() == CELL_H && f.width() == c.w));
        assert_eq!(c.w % 2, 0);
        let b = robust_box(&c.frames[0]).unwrap();
        assert!((CELL_H - (b.y + b.h)) as f64 / CELL_H as f64 <= 0.03, "{b:?}");
        assert!(c.frames[0].pixels().all(|p| p[3] == 0 || p[1] < 200), "초록이 남음");
        // 쉬기 비율을 주면 같은 크기
        let c2 = cells_from_sheet(&s, c.rel).unwrap();
        assert_eq!(c2.w, c.w);
        // 앉은 자세(몸이 낮음)는 쉬기 비율로 잘라 칸 안에서 작게(크기가 같게)
        let low = fake_sheet(Rgba([0, 255, 0, 255]), Rgba([200, 120, 60, 255]), (190, 320), 60);
        let c3 = cells_from_sheet(&low, c.rel).unwrap();
        let b3 = robust_box(&c3.frames[0]).unwrap();
        assert!(b3.h < b.h * 6 / 10, "앉은 몸 {} 서기 {}", b3.h, b.h);
    }

    #[test]
    fn white_background_cut() {
        let s = fake_sheet(Rgba([250, 250, 250, 255]), Rgba([30, 30, 30, 255]), (70, 315), 50);
        let c = cells_from_sheet(&s, 0.0).unwrap();
        assert_eq!(c.frames.len(), 4);
        assert_eq!(c.frames[0].get_pixel(1, 1)[3], 0);
    }

    #[test]
    fn rejects_wrong_shape_and_cut_bodies() {
        let s = RgbaImage::from_pixel(1024, 1024 * 3, Rgba([0, 255, 0, 255]));
        assert!(cells_from_sheet(&s, 0.0).is_err());
        let s = fake_sheet(Rgba([0, 255, 0, 255]), Rgba([30, 30, 30, 255]), (0, 341), 60);
        assert!(cells_from_sheet(&s, 0.0).unwrap_err().contains("잘린"));
        // 옆 칸으로 넘쳐 옆 칸 몸과 붙은 몸(사이 빈 띠 없음)도 다시
        let mut s = RgbaImage::from_pixel(SHEET_W, SHEET_H, Rgba([0, 255, 0, 255]));
        for c in 0..GRID_COLS {
            for y in 60..320 {
                for x in c * 384 + 40..(c * 384 + 424).min(SHEET_W) {
                    s.put_pixel(x, y, Rgba([30, 30, 30, 255]));
                }
            }
        }
        assert!(cells_from_sheet(&s, 0.0).unwrap_err().contains("잘린"));
    }

    /// 발끝이 칸 선을 조금 넘어도(AI 가 선에 붙여 그림) 아래 줄과 사이에 빈 띠가 있으면 자르지 않음 — 몸 전체가 칸에 들어옴
    #[test]
    fn body_on_grid_line_not_cut() {
        let s = fake_grid(Rgba([0, 255, 0, 255]), Rgba([30, 30, 30, 255]), [(40, 346), (80, 300), (60, 320)], 60);
        let raw = rows_from_grid(&s).unwrap();
        let c = cells_from_raw(raw[0].clone(), 0.0).unwrap();
        assert_eq!(c.frames.len(), 4);
        // 몸 높이 306 이 그대로(예전엔 칸 끝 1.5% 를 깎아 발끝이 잘림 → '잘린 칸')
        let unit = raw[0][0].unit as f64;
        assert!((c.rel - 306.0 / unit).abs() < 0.01, "rel {} 기대 {}", c.rel, 306.0 / unit);
        // 다음 줄은 윗줄 발끝이 섞이지 않음
        let below = cells_from_raw(raw[1].clone(), c.rel).unwrap();
        assert!((below.rel - 220.0 / unit).abs() < 0.01, "아랫줄 rel {}", below.rel);
        // AI 가 그린 칸 선(가로·세로)은 지워져 몸으로 세지 않음
        let mut lined = s.clone();
        for x in 0..SHEET_W {
            lined.put_pixel(x, 341 + 30, Rgba([0, 0, 0, 255]));
        }
        for y in 0..SHEET_H {
            lined.put_pixel(384, y, Rgba([0, 0, 0, 255]));
        }
        let raw2 = rows_from_grid(&lined).unwrap();
        let c2 = cells_from_raw(raw2[0].clone(), 0.0).unwrap();
        assert!((c2.rel - c.rel).abs() < 0.01, "선 있을 때 rel {} 없을 때 {}", c2.rel, c.rel);
    }

    /// 한 장에 동작 셋: 쉬기 줄이 크기 기준(쉬기가 가운데 줄이어도), 같은 동작 두 줄이면 된 줄, 쉬기가 없으면 기준이 없어 다시
    #[test]
    fn rows_share_idle_size() {
        let dir = std::env::temp_dir().join(format!("mypet-rows-{}", std::process::id()));
        let green = Rgba([0, 255, 0, 255]);
        let s = fake_grid(green, Rgba([200, 120, 60, 255]), [(190, 320), (60, 320), (0, 0)], 60);
        let rows = [motion("sleep").unwrap(), &MOTIONS[0], motion("sleep").unwrap()];
        let out = pick_rows(&dir, &rows, rows_from_grid(&s).unwrap(), 0.0);
        let ids: Vec<&str> = out.iter().map(|(m, _)| m.id).collect();
        assert_eq!(ids, ["sleep", "idle"]);
        let idle = out[1].1.as_ref().unwrap();
        let sleep = out[0].1.as_ref().unwrap();
        let (bi, bs) = (robust_box(&idle.frames[0]).unwrap(), robust_box(&sleep.frames[0]).unwrap());
        assert!(bs.h < bi.h * 6 / 10, "잠 {} 쉬기 {} — 쉬기 크기에 맞춰 작게", bs.h, bi.h);
        assert!(dir.join("idle").join("cells.json").is_file() && dir.join("sleep").join("cells.json").is_file());
        // 쉬기 줄이 비면 다른 줄도 다시
        let s = fake_grid(green, Rgba([200, 120, 60, 255]), [(0, 0), (60, 320), (60, 320)], 60);
        let out = pick_rows(&dir, &[&MOTIONS[0], motion("think").unwrap(), motion("work").unwrap()], rows_from_grid(&s).unwrap(), 0.0);
        assert!(out.iter().all(|(_, r)| r.is_err()));
        assert!(out[1].1.as_ref().unwrap_err().contains("쉬기"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 진짜 끝까지(그 사람의 Gemini·Claude 구독을 씀 — 12동작 그림 한도가 듦):
    /// MYPET_DATA_DIR=/tmp/x MYPET_MAKE_PHOTO=사진 [MYPET_MAKE_PAINTER=gemini|codex] [MYPET_MAKE_RESUME=작업폴더] cargo test make_end_to_end -- --ignored --nocapture
    #[test]
    #[ignore]
    fn make_end_to_end() {
        let photo = PathBuf::from(std::env::var("MYPET_MAKE_PHOTO").expect("MYPET_MAKE_PHOTO"));
        assert!(std::env::var("MYPET_DATA_DIR").is_ok(), "운영 데이터 폴더를 건드리지 않게 MYPET_DATA_DIR 를 정해 주세요");
        let painter = Painter::from_id(&std::env::var("MYPET_MAKE_PAINTER").unwrap_or_else(|_| "gemini".into())).unwrap();
        let painter_path = painter.find().expect("그림 AI 가 없음");
        let planner = agent::find(agent::Provider::Claude).map(Planner::Claude);
        let resume = std::env::var("MYPET_MAKE_RESUME").ok().map(PathBuf::from);
        let req = Request { photo, name: String::new(), painter, painter_path, planner, body: None, resume, taken: Vec::new() };
        let (tx, rx) = std::sync::mpsc::channel::<Ev>();
        let tx = std::sync::Mutex::new(tx);
        let t0 = Instant::now();
        let _h = start(req, move |e| {
            let _ = tx.lock().unwrap().send(e);
        });
        loop {
            match rx.recv_timeout(Duration::from_secs(90 * 60)).expect("90분 넘음") {
                Ev::Json(mut v) => {
                    for k in ["preview", "sheet", "guide"] {
                        if v.get(k).is_some() {
                            v[k] = json!("(그림)");
                        }
                    }
                    println!("[{:>5.0}초] {v}", t0.elapsed().as_secs_f64());
                }
                Ev::Done(r) => {
                    println!("[{:>5.0}초] 끝: {r:?}", t0.elapsed().as_secs_f64());
                    let m = r.expect("만들기 실패");
                    assert!(crate::pack::exists(&m.char_id));
                    break;
                }
            }
        }
    }

    #[test]
    fn wide_body_is_shrunk_not_cut() {
        // 칸마다 가로로 아주 긴 몸(높이의 4배) — 512 를 넘으면 잘라 내지 말고 줄여야 함
        let s = fake_grid(Rgba([0, 255, 0, 255]), Rgba([30, 30, 30, 255]), [(240, 320); 3], 160);
        let c = cells_from_sheet(&s, 0.0).unwrap();
        assert!(c.w <= 512);
        for f in &c.frames {
            let (w, _) = f.dimensions();
            let edge = (0..CELL_H).any(|y| f.get_pixel(0, y)[3] > 0 || f.get_pixel(w - 1, y)[3] > 0);
            assert!(!edge, "몸이 칸 양끝에 닿아 잘림");
        }
        assert!(rows_from_grid(&RgbaImage::from_pixel(6, 4, Rgba([0, 255, 0, 255]))).is_err());
        assert!(cells_from_raw(vec![RawCell { img: RgbaImage::from_pixel(6, 4, Rgba([0, 255, 0, 255])), area: BoxI { x: 0, y: 0, w: 6, h: 4 }, unit: 4 }; 4], 0.0).is_err());
    }

    #[test]
    fn reference_copies_are_not_results() {
        let d = std::env::temp_dir().join(format!("mypet-refcopy-{}", std::process::id()));
        std::fs::create_dir_all(d.join("brain")).unwrap();
        std::fs::write(d.join("guide.png"), b"GUIDE").unwrap();
        std::fs::write(d.join("photo.png"), b"PHOTO").unwrap();
        let since = SystemTime::now() - Duration::from_secs(5);
        std::fs::write(d.join("brain/media_1.png"), b"GUIDE").unwrap(); // 복사본
        assert!(newest_image(&d.join("brain"), since, &d).is_none());
        std::fs::write(d.join("brain/out_walk_1.jpg"), b"NEW").unwrap();
        assert_eq!(newest_image(&d.join("brain"), since, &d).unwrap().file_name().unwrap(), "out_walk_1.jpg");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn no_legs_motions_never_ask_for_legs() {
        for m in MOTIONS.iter() {
            let t = motion_en(Body::NoLegs, m).to_ascii_lowercase();
            assert!(!t.contains("stride") && !t.contains("hands and feet") && !t.contains("raises one hand"), "{}: {t}", m.id);
        }
        assert_eq!(motion_alt(Body::NoLegs, "walk"), Some("통통 튀기"));
        assert_eq!(motion_alt(Body::Two, "walk"), None);
    }

    #[test]
    fn reset_times() {
        assert_eq!(reset_secs("429 Individual quota reached. Resets in 1m31s."), Some(91));
        assert_eq!(reset_secs("Resets in 45s"), Some(45));
        assert_eq!(reset_secs("Resets in 2h3m"), Some(7380));
        assert_eq!(reset_secs("no time"), None);
        assert_eq!(reset_secs("RESOURCE_EXHAUSTED: You have exhausted your capacity on this model. Your quota will reset after 23s."), Some(23));
        assert_eq!(gemini_why("429 Individual quota reached. Resets in 1m31s.").as_deref(), Some("한도: Gemini 사용 한도가 찼어요(1분 31초 뒤 풀려요)"));
        assert_eq!(gemini_why("Your quota will reset after 4h10m51s.").as_deref(), Some("한도: Gemini 사용 한도가 찼어요(4시간 10분 뒤 풀려요)"));
    }

    #[test]
    fn plan_text_from_each_ai() {
        assert_eq!(plan_text(r#"{"result":"{\"body\":\"four\"}"}"#), r#"{"body":"four"}"#);
        let oc = "{\"type\":\"step_start\",\"part\":{}}\n{\"type\":\"text\",\"part\":{\"text\":\"{\\\"body\\\":\\\"two\\\",\"}}\n{\"type\":\"text\",\"part\":{\"text\":\"\\\"name\\\":\\\"콩이\\\",\\\"look\\\":\\\"\\\"}\"}}\n";
        let t = plan_text(oc);
        assert_eq!(parse_plan(&t).map(|p| (p.0, p.1)), Some((Body::Two, "콩이".to_string())), "{t}");
    }

    #[test]
    fn base64_and_names() {
        let raw: Vec<u8> = (0u8..=255).collect();
        let enc = crate::voice::base64(&raw);
        assert_eq!(b64_decode(&enc).unwrap(), raw);
        assert_eq!(b64_decode("aGk=").unwrap(), b"hi");
        assert!(b64_decode("a*b=").is_none());
        let taken = vec!["콩이".to_string(), "콩이 2".to_string()];
        assert_eq!(unique_name("콩이", &taken), "콩이 3");
        assert_eq!(unique_name("몽실", &taken), "몽실");
    }

    #[test]
    fn sample_indices() {
        assert_eq!(sample_idx(24, 8, true), vec![0, 3, 6, 9, 12, 15, 18, 21]);
        assert_eq!(sample_idx(24, 8, false).last(), Some(&23));
        assert_eq!(sample_idx(1, 8, true), vec![0; 8]);
    }

    /// 묶음 쓰기 → 앱 넣기 검사와 같은 규칙(꼭 8개)을 넘는지: 쉬기만 만들고 나머지 꼭 동작은 쉬기로 대신
    #[test]
    fn pack_with_stand_ins() {
        let s = fake_sheet(Rgba([0, 255, 0, 255]), Rgba([200, 120, 60, 255]), (60, 320), 60);
        let c = cells_from_sheet(&s, 0.0).unwrap();
        let dir = std::env::temp_dir().join(format!("mypet-make-pack-{}", std::process::id()));
        let stand: Vec<String> = MOTIONS.iter().filter(|m| m.need && m.id != "idle").map(|m| m.id.to_owned()).collect();
        write_pack(&dir, "시험", Body::Two, &[("idle", c)], &stand).unwrap();
        let man: Value = serde_json::from_slice(&std::fs::read(dir.join("pet.json")).unwrap()).unwrap();
        for id in ["idle", "walk", "think", "work", "sleep", "hello", "cheer", "sad"] {
            assert!(man["motions"][id]["file"].is_string(), "{id}");
            assert!(dir.join(man["motions"][id]["file"].as_str().unwrap()).is_file());
        }
        assert_eq!(crate::ours::unlisted_data(&dir, &["만든 펫", "1215-093012-시험", "pack"]), Vec::<PathBuf>::new(), "지우는 목록에 없는 파일을 만듦");
        assert_eq!(man["motions"]["idle"]["frames"], 4);
        assert_eq!(man["motions"]["idle"]["fps"], 4);
        assert_eq!(man["character"]["base"]["body"], "two");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 뼈대 시트 보기: MYPET_GUIDE_OUT=<폴더> cargo test guide_grids_out -- --ignored
    #[test]
    #[ignore]
    fn guide_grids_out() {
        let Some(out) = std::env::var_os("MYPET_GUIDE_OUT").map(PathBuf::from) else { return };
        std::fs::create_dir_all(&out).unwrap();
        for body in [Body::Two, Body::Four] {
            for (i, g) in GROUPS.iter().enumerate() {
                let rows: Vec<&Motion> = g.iter().map(|id| motion(id).unwrap()).collect();
                guide_grid(body, &rows).unwrap().save(out.join(format!("{}-{}.png", body.guide(), i + 1))).unwrap();
            }
        }
    }

    /// 실제 그림 AI 시트로(있을 때만): MYPET_MAKE_SHEET=<받은 그림> cargo test make_real_sheet -- --ignored --nocapture
    #[test]
    #[ignore]
    fn make_real_sheet() {
        let Some(p) = std::env::var_os("MYPET_MAKE_SHEET") else { return };
        let img = image::open(PathBuf::from(p)).unwrap().to_rgba8();
        // 쉬기 기준(MYPET_MAKE_REF, 없으면 줄마다 따로) — 실제 만들기와 같은 크기로 보려면 쉬기 rel 을 넣음
        let ref_rel: f64 = std::env::var("MYPET_MAKE_REF").ok().and_then(|v| v.parse().ok()).unwrap_or(0.0);
        for (r, raw) in rows_from_grid(&img).unwrap().into_iter().enumerate() {
            match cells_from_raw(raw, ref_rel) {
                Ok(c) => {
                    let out = std::env::temp_dir().join(format!("mypet-make-cells-{r}.png"));
                    c.sheet().save(&out).unwrap();
                    println!("줄 {r}: 칸 {} · 너비 {} · rel {:.3} · foot {:.4} → {}", c.frames.len(), c.w, c.rel, c.foot, out.display());
                }
                Err(e) => println!("줄 {r}: {e}"),
            }
        }
    }
}
