//! 기본 펫(복댕이·루키·냥키·멍키) = 아이콘펫 펫갤러리 공식 펫 최신판 그대로(앱 안에 든 예전 그림보다 늘 새것).
//!
//! 앱이 켠 뒤 뒷일로:
//!  1. 펫갤러리 목록(iconpet.co.kr/api/gallery 의 reference — 공식 펫마다 code·판·묶음 크기)만 가볍게 봄.
//!  2. 이 PC 의 그 공식 펫(char.json official.version)과 판이 다르면 펫갤러리 [펫 받기 .zip] 과 같은 파일(/api/gallery/<code>/pack.zip?v=<판> —
//!     클라우드플레어가 오래 기억하는 주소)을 받아, 사람이 [묶음 넣기]할 때와 똑같은 길(pack::import)로 넣음. 다시 묶기·WebP·크기 줄이기 없음(원본 PNG 그대로).
//!     넣은 뒤 char.json 에 공식 표시(번호·판)만 적음. 같은 이름 번호에 덮어써 공식 펫은 이름마다 하나.
//!  3. 처음 한 번은 작은 창으로 물음(받을 양 MB). [시작] 뒤로는 판이 바뀌어도 묻지 않고 저절로, [나중에]는 다음 켤 때 한 번만 더.
//!  4. 받기는 한 번에 한 마리·초당 4MB 까지, 끊기면 이어 받음. 받은 펫부터 바로 씀(앱 안 예전 그림을 쓰던 펫도 받은 공식 펫으로 — main.rs adopt_official).
//!  - 사람이 지운 공식 펫은 다시 넣지 않음(기록 removed). 펫갤러리에서 손으로 다시 넣으면 그때부터 다시 최신으로 이어 감.
//!  - 0.9.79~0.9.80 이 넣은 공식 펫(동작마다 WebP 로 줄여 기본 펫 자리 번호에 넣은 것)은 새 것을 넣은 뒤 아주 지우고, 그것을 쓰던 펫은 새 것으로.
//!  - 사람이 만든 펫은 건드리지 않음. 공식 이름과 같은 번호에 사람이 넣은 묶음이 있으면 넣기 전 '지운 그림'에 옮겨 두고,
//!    넣은 그림과 같으면(펫갤러리 묶음을 손으로 넣은 것) 옮겨 둔 것은 지움.
//!  - MYPET_OFFICIAL_URL=<주소> 면 시험용으로 그 서버(<주소>/api/gallery …)만 봄.

use crate::config::{data_dir, log};
use crate::pack::{self, Custom};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

/// 펫갤러리 서버(시험: MYPET_OFFICIAL_URL)
const SERVER: &str = "https://iconpet.co.kr";
/// 묶음 하나 크기 상한(pack.rs MAX_ZIP 과 같음 — 넘으면 넣을 수 없음)
const MAX_PACK: u64 = 200 * 1024 * 1024;

// ---------------------------------------------------------------- 공식 펫

/// 앱이 아는 공식 펫(목록 차례 = 펫갤러리 차례). gid = 기록·char.json 에 적는 번호(0.9.79 부터 같은 것), code = 펫갤러리 번호,
/// base = 받기 전까지 대신 보이던 앱 안 기본 그림(복댕이는 없음), lead = 목록 맨 앞
pub struct Ref {
    pub gid: &'static str,
    pub code: &'static str,
    pub name: &'static str,
    pub base: Option<&'static str>,
    pub lead: bool,
}

pub const REFS: [Ref; 4] = [
    Ref { gid: "refbok", code: "ref-bok", name: "복댕이", base: None, lead: true },
    Ref { gid: "refrooki", code: "ref-rooki", name: "루키", base: Some("rooki"), lead: false },
    Ref { gid: "refnyangky", code: "ref-nyangky", name: "냥키", base: Some("nyangky"), lead: false },
    Ref { gid: "refmungky", code: "ref-mungky", name: "멍키", base: Some("mungky"), lead: false },
];

/// 펫갤러리 목록의 공식 펫 하나
#[derive(Debug, Clone, PartialEq)]
pub struct Remote {
    pub gid: &'static str,
    pub code: &'static str,
    pub name: String,
    pub version: String,
    pub size: u64,
    pub lead: bool,
    /// 서버 펫갤러리가 알려 주는 동작 수(없으면 0) — 받은 공식 펫의 동작 수가 이보다 모자라면 다시 채움
    pub motion_count: usize,
}

fn server() -> String {
    std::env::var("MYPET_OFFICIAL_URL").ok().map(|s| s.trim().trim_end_matches('/').to_owned()).filter(|s| !s.is_empty()).unwrap_or_else(|| SERVER.to_owned())
}

/// 펫갤러리 목록(/api/gallery)에서 공식 펫(reference)만 — 앱이 아는 것만, 그 차례로
fn parse_list(b: &[u8]) -> Result<Vec<Remote>, String> {
    let v: Value = serde_json::from_slice(b).map_err(|e| format!("펫갤러리 목록을 읽지 못함: {e}"))?;
    let refs = v["reference"].as_array().ok_or("펫갤러리 목록에 공식 펫이 없어요")?;
    let mut out = Vec::new();
    for r in &REFS {
        // 서버에 아직 묶음이 없는 펫은 건너뜀
        let Some(x) = refs.iter().find(|x| x["code"] == r.code) else { continue };
        let version = x["version"].as_str().unwrap_or("");
        let size = x["pack_size"].as_u64().unwrap_or(0);
        let motion_count = x["motion_count"].as_u64().unwrap_or(0) as usize;
        let name: String = x["name"].as_str().unwrap_or("").trim().to_owned();
        if version.is_empty() || version.len() > 40 || !version.chars().all(|c| c.is_ascii_hexdigit()) || size == 0 || size > MAX_PACK || name.is_empty() || name.chars().count() > 24 {
            return Err(format!("펫갤러리 목록 모양이 이상해요({})", r.code));
        }
        out.push(Remote { gid: r.gid, code: r.code, name, version: version.to_owned(), size, lead: r.lead, motion_count });
    }
    if out.is_empty() {
        return Err("펫갤러리 목록에 공식 펫이 없어요".into());
    }
    Ok(out)
}

fn fetch_list() -> Result<Vec<Remote>, String> {
    let url = format!("{}/api/gallery", server());
    crate::update::run_curl(&["--max-time", "30", &url]).map_err(|e| format!("{url}: {e}")).and_then(|b| parse_list(&b))
}

// ---------------------------------------------------------------- 기억(앱 자료/official-pets.json)

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
struct PetState {
    /// 넣은 판(펫갤러리 판 해시)
    #[serde(default)]
    got: String,
    /// 사람이 지움 — 다시 넣지 않음(펫갤러리에서 손으로 다시 넣으면 풀림)
    #[serde(default)]
    removed: bool,
    /// 넣다가 안 된 판(묶음이 깨짐 등) — 같은 판은 다시 받지 않음
    #[serde(default)]
    bad: String,
    /// 빠진 동작을 채우려고 한 번 다시 받아 본 판 — 서버 묶음 자체가 motion_count 보다 적게 나와도 무한 반복하지 않게
    #[serde(default)]
    repaired: String,
    /// 0.9.79~0.9.80 기록: 이 PC 에 한 번 넣었음(지금 없으면 그때 사람이 지운 것)
    #[serde(default)]
    created: bool,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
struct State {
    /// [시작]을 눌렀음 — 다시 묻지 않고 저절로 받음
    #[serde(default)]
    go: bool,
    /// [나중에] 횟수(같은 판들에서). 2번이면 더 묻지 않음
    #[serde(default)]
    later: u32,
    #[serde(default)]
    asked_key: String,
    #[serde(default)]
    pets: BTreeMap<String, PetState>,
    /// 목록에서 뺀 앱 안 기본 그림(rooki·nyangky·mungky) — 사람이 그 기본 펫 자리를 대신하던 펫을 지움(되돌리지 않음)
    #[serde(default)]
    hide: Vec<String>,
}

/// 기록 읽고 쓰기는 하나씩(받는 실과 앱이 함께 씀)
static STATE_ONE: Mutex<()> = Mutex::new(());

fn state_path() -> PathBuf {
    data_dir().join("official-pets.json")
}

fn load() -> State {
    std::fs::read(state_path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// 기록을 읽어 고쳐 씀(한 번에 하나)
fn update<T>(f: impl FnOnce(&mut State) -> T) -> T {
    let _one = STATE_ONE.lock().unwrap_or_else(|e| e.into_inner());
    let mut s = load();
    let r = f(&mut s);
    let tmp = data_dir().join("official-pets.json.tmp");
    if let Err(e) = std::fs::write(&tmp, serde_json::to_vec_pretty(&s).unwrap_or_default()).and_then(|_| std::fs::rename(&tmp, state_path())) {
        log(format!("기본 펫 기록을 못 썼어요: {e}"));
    }
    r
}

// ---------------------------------------------------------------- 앱이 묻는 것(목록·펫 고르기·지우기)

/// 사람이 공식 펫을 지움 → 다시 넣지 않음(main.rs char_delete)
pub fn forget(gid: &str) {
    update(|s| {
        let p = s.pets.entry(gid.to_owned()).or_default();
        p.removed = true;
        p.got.clear();
    });
    log(format!("공식 펫 지움 기억: {gid} — 다시 받지 않음"));
}

/// 기본 펫 자리를 대신하던 펫을 지움 → 앱 안 기본 그림도 목록에서 뺌(main.rs char_delete)
pub fn hide_builtin(b: &str) {
    update(|s| {
        if !s.hide.iter().any(|h| h == b) {
            s.hide.push(b.to_owned());
        }
    });
}

/// 앱 안 기본 그림(rooki 등)을 목록에서 뺄까 — 그 기본 펫의 공식 펫이 있거나·받은 적 있거나·사람이 지웠으면.
/// 아직 못 받은 PC(처음 켠 뒤 받기 전)만 앱 안 그림이 자리를 지킴
pub fn builtin_hidden(b: &str, list: &[Custom]) -> bool {
    let st = load();
    st.hide.iter().any(|h| h == b)
        || REFS.iter().filter(|r| r.base == Some(b)).any(|r| {
            list.iter().any(|c| c.official.as_deref() == Some(r.gid)) || st.pets.get(r.gid).is_some_and(|p| p.removed || !p.got.is_empty())
        })
}

/// 앱 안 기본 그림(rooki 등)을 쓰던 펫이 옮겨 갈 공식 펫 번호
pub fn for_builtin(b: &str, list: &[Custom]) -> Option<String> {
    let r = REFS.iter().find(|r| r.base == Some(b))?;
    best_of(r, list).map(|c| c.id.clone())
}

/// 목록 차례(공식 펫 = 복댕이·루키·냥키·멍키 차례로 맨 앞, 나머지는 뒤)
pub fn rank(c: &Custom) -> usize {
    c.official.as_deref().and_then(|g| REFS.iter().position(|r| r.gid == g)).unwrap_or(REFS.len())
}

// ---------------------------------------------------------------- 할 일 정하기(순수)

#[derive(Debug, PartialEq)]
enum Plan {
    /// 이미 그 판
    Fresh,
    /// 받을 것
    Get,
    /// 받지 않음(사람이 지움·넣다가 안 된 판)
    Skip,
}

/// 같은 공식 펫이 여럿일 때 남길 것: 이름 번호(손으로 넣을 때와 같은 번호) → 기본 펫 자리 아님 → 나중에 넣은 것
fn best_of<'a>(r: &Ref, list: &'a [Custom]) -> Option<&'a Custom> {
    let n = pack::id_for_name(r.name);
    list.iter().filter(|c| c.official.as_deref() == Some(r.gid)).max_by_key(|c| (c.id == n, c.over.is_none(), c.ver))
}

fn plan(r: &Remote, installed: &[Custom], st: Option<&PetState>) -> Plan {
    let st = st.cloned().unwrap_or_default();
    let n = pack::id_for_name(&r.name);
    let have = installed.iter().find(|c| c.id == n);
    if let Some(c) = have.filter(|c| c.official.as_deref() == Some(r.gid) && c.official_v == r.version) {
        // 같은 판이어도 디스크의 모션 파일이 빠졌거나 깨졌으면(또는 서버 동작 수보다 모자라면 한 번) 최신판으로 다시 채움
        let needs_fill = !c.broken.is_empty()
            || c.moves.is_empty()
            || (r.motion_count > 0 && c.pack_motion_count() < r.motion_count && st.repaired != r.version);
        if !needs_fill {
            return Plan::Fresh;
        }
        return if st.bad == r.version { Plan::Skip } else { Plan::Get };
    }
    if st.bad == r.version {
        return Plan::Skip;
    }
    if have.is_some() {
        // 같은 이름 번호에 예전 판·손으로 넣은 묶음 → 최신판으로(손으로 다시 넣었으면 지운 기억도 풀림)
        return Plan::Get;
    }
    if st.removed {
        return Plan::Skip;
    }
    // 0.9.79~0.9.80 이 넣었다가 그때 사람이 지운 것(공식 표시 펫도, 그 기본 펫 자리를 대신하는 펫도 없음)
    let base = REFS.iter().find(|x| x.gid == r.gid).and_then(|x| x.base);
    let any_official = installed.iter().any(|c| c.official.as_deref() == Some(r.gid));
    let any_over = base.is_some_and(|b| installed.iter().any(|c| c.over == Some(b)));
    if st.created && st.got.is_empty() && !any_official && !any_over {
        return Plan::Skip;
    }
    Plan::Get
}

// ---------------------------------------------------------------- 진행 상태(설정 화면·트레이)

#[derive(Debug, Clone, Default)]
pub struct Status {
    /// none · asking · downloading · paused(나중에) · done · error
    pub phase: &'static str,
    /// 다 넣은 펫 수 / 받을 펫 수
    pub done_files: usize,
    pub total_files: usize,
    pub done_bytes: u64,
    pub total_bytes: u64,
    pub current: String,
    pub error: String,
}

static STATUS: Mutex<Status> = Mutex::new(Status { phase: "none", done_files: 0, total_files: 0, done_bytes: 0, total_bytes: 0, current: String::new(), error: String::new() });

pub fn status_json() -> Value {
    let s = STATUS.lock().map(|g| g.clone()).unwrap_or_default();
    json!({ "phase": if s.phase.is_empty() { "none" } else { s.phase }, "done": s.done_files, "total": s.total_files,
            "done_mb": s.done_bytes / 1_000_000, "total_mb": s.total_bytes.div_ceil(1_000_000), "current": s.current, "error": s.error })
}

/// 트레이에 작게 보일 한 줄(없으면 None)
pub fn tray_text() -> Option<String> {
    let s = STATUS.lock().ok()?.clone();
    (s.phase == "downloading").then(|| crate::lang::tf("기본 펫 받는 중 {done}/{total} · {name}", &[("done", &s.done_files), ("total", &s.total_files), ("name", &s.current)]))
}

fn set_status(f: impl FnOnce(&mut Status)) {
    if let Ok(mut g) = STATUS.lock() {
        f(&mut g);
    }
}

// ---------------------------------------------------------------- 앱과 주고받기

/// 받는 실 → 앱(이벤트 루프)
#[derive(Debug)]
pub enum Ev {
    /// 시작할까요? 창 띄우기(받을 양 MB)
    Ask(u64),
    /// 진행이 바뀜(설정 화면·트레이 갱신)
    Progress,
    /// 공식 펫을 넣음 → (번호, 이름, 지운 예전 번호 → 새 번호) — 펫 화면·목록 새로 그림, 예전 것·앱 안 그림을 쓰던 펫은 새 것으로
    Changed(String, String, Vec<(String, String)>),
}

static ANSWER: Mutex<Option<bool>> = Mutex::new(None);
static ANSWER_CV: Condvar = Condvar::new();

/// 창의 [시작]·[나중에]
pub fn answer(yes: bool) {
    if let Ok(mut g) = ANSWER.lock() {
        *g = Some(yes);
        ANSWER_CV.notify_all();
    }
}

fn wait_answer() -> bool {
    let mut g = ANSWER.lock().unwrap_or_else(|e| e.into_inner());
    *g = None;
    loop {
        if let Some(v) = *g {
            return v;
        }
        g = ANSWER_CV.wait(g).unwrap_or_else(|e| e.into_inner());
    }
}

/// 설정의 [지금 받기] — 받기가 멈춰 있으면(나중에·끊김·완료 후 재확인) 바로 다시 해 보라고 깨움
static KICK: Mutex<bool> = Mutex::new(false);
static KICK_CV: Condvar = Condvar::new();
pub fn kick() {
    update(|s| {
        for p in s.pets.values_mut() {
            p.bad.clear();
            p.repaired.clear();
        }
    });
    if let Ok(mut g) = KICK.lock() {
        *g = true;
        KICK_CV.notify_all();
    }
}
fn wait_kick(limit: Option<Duration>) {
    let mut g = KICK.lock().unwrap_or_else(|e| e.into_inner());
    if *g {
        *g = false;
        return;
    }
    match limit {
        Some(dur) => {
            let end = Instant::now() + dur;
            while !*g {
                let Some(rem) = end.checked_duration_since(Instant::now()) else { break };
                let (ng, res) = KICK_CV.wait_timeout(g, rem).unwrap_or_else(|e| e.into_inner());
                g = ng;
                if res.timed_out() {
                    break;
                }
            }
            *g = false;
        }
        None => {
            while !*g {
                g = KICK_CV.wait(g).unwrap_or_else(|e| e.into_inner());
            }
            *g = false;
        }
    }
}

/// 디스크 잠금·쓰기 실패처럼 잠깐 뒤 다시 시도할 일인지(묶음 자체가 깨진 것과 구분 — 앱 언어 ko·en 모두 대응)
fn is_transient_put_err(e: &str) -> bool {
    const KEYS: [&str; 4] = [
        "저장하지 못했어요: {e}",
        "저장할 폴더를 못 만들었어요: {e}",
        "옮길 폴더를 못 만들었어요: {e}",
        "지우지 못했어요: {e}",
    ];
    e.contains("char.json 을 못 썼어요")
        || KEYS.iter().any(|k| {
            let p = crate::lang::t(k);
            let head = p.split("{e}").next().unwrap_or(p);
            !head.is_empty() && e.contains(head)
        })
}

// ---------------------------------------------------------------- 받기·넣기

fn dl_root() -> PathBuf {
    data_dir().join("공식 펫 받기")
}

fn size_of(p: &Path) -> Option<u64> {
    std::fs::metadata(p).ok().map(|m| m.len())
}

/// 펫갤러리 묶음 하나 받기(이어 받기): 이미 다 받아 두었으면 그대로. 끊기면 .part 에서 이어서, 크기가 목록과 같으면 이름 바꿈.
/// on_bytes = 받은 양(진행 표시)
fn fetch_pack(r: &Remote, on_bytes: &(dyn Fn(u64) + Sync)) -> Result<PathBuf, String> {
    let dir = dl_root();
    crate::config::make_dir(&dir).map_err(|e| format!("받는 폴더를 못 만들었어요: {e}"))?;
    let dest = dir.join(format!("{}-{}.zip", r.code, r.version));
    let part = dest.with_extension("part");
    // 지난 판 받던 것·0.9.79~0.9.80 이 받던 동작 그림 폴더는 지움
    for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        if p != dest && p != part && (name.starts_with(&format!("{}-", r.code)) || name.starts_with(&format!("{}-", r.gid))) {
            let _ = if p.is_dir() { std::fs::remove_dir_all(&p) } else { std::fs::remove_file(&p) };
        }
    }
    if size_of(&dest) == Some(r.size) {
        return Ok(dest);
    }
    let url = format!("{}/api/gallery/{}/pack.zip?v={}", server(), r.code, r.version);
    let mut last = String::new();
    for _ in 0..2 {
        if size_of(&part).is_some_and(|n| n > r.size) {
            let _ = std::fs::remove_file(&part);
        }
        if size_of(&part) != Some(r.size) {
            // 한 번에 하나, 느긋하게(펫·대화가 버벅이지 않게 초당 4MB 까지만). 90초 동안 거의 안 오면 끊고 다음에 이어서
            let go = |resume: bool| {
                let o = part.to_string_lossy().into_owned();
                let mut a = vec!["--limit-rate", "4m", "--speed-limit", "2048", "--speed-time", "90"];
                if resume {
                    a.extend(["-C", "-"]);
                }
                a.extend(["-o", &o, &url]);
                crate::update::run_curl(&a)
            };
            // 받는 동안 .part 크기로 진행 표시
            let busy = AtomicBool::new(true);
            let got = std::thread::scope(|sc| {
                sc.spawn(|| {
                    while busy.load(Ordering::Relaxed) {
                        on_bytes(size_of(&part).unwrap_or(0));
                        std::thread::sleep(Duration::from_secs(2));
                    }
                });
                // 이어 받기를 못 하는 서버(curl 33)면 받던 것을 버리고 처음부터
                let got = go(true).or_else(|e| {
                    if e.contains("(33)") || e.contains("resume") {
                        let _ = std::fs::remove_file(&part);
                        go(false)
                    } else {
                        Err(e)
                    }
                });
                busy.store(false, Ordering::Relaxed);
                got
            });
            if let Err(e) = got {
                return Err(format!("{url}: {e}"));
            }
        }
        let n = size_of(&part).unwrap_or(0);
        if n == r.size {
            std::fs::rename(&part, &dest).map_err(|e| format!("{e}"))?;
            on_bytes(r.size);
            return Ok(dest);
        }
        // 크기가 다르면(넘침·덜 옴) 처음부터 한 번 더
        last = format!("받은 묶음 크기가 목록과 달라요({n} B ≠ {} B)", r.size);
        let _ = std::fs::remove_file(&part);
    }
    Err(format!("{}: {last}", r.name))
}

/// 같은 공식 펫의 다른 번호(예전 판이 넣은 것)를 아주 지움 → (지운 번호, 남긴 번호)
fn tidy_one(gid: &str, keep: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for c in pack::list().into_iter().filter(|c| c.official.as_deref() == Some(gid) && c.id != keep) {
        match pack::purge(&c.id) {
            Ok(_) => {
                log(format!("예전 공식 펫 정리: {} ({}, 판 {}) → {keep}", c.name, c.id, if c.official_v.is_empty() { "-" } else { &c.official_v }));
                out.push((c.id, keep.to_owned()));
            }
            Err(e) => log(format!("예전 공식 펫을 못 지웠어요({}): {e}", c.id)),
        }
    }
    out
}

/// 켤 때(망 없이): 같은 공식 펫이 여럿이면 하나로 — 이름 번호(손으로 넣을 때와 같은 번호)를 남기고 예전 판이 기본 펫 자리에 넣은 것은 지움.
/// 돌려줌: (지운 번호, 남긴 번호) — 그것을 쓰던 펫은 남긴 것으로(main.rs)
pub fn tidy() -> Vec<(String, String)> {
    let list = pack::reload();
    let mut out = Vec::new();
    for r in &REFS {
        if list.iter().filter(|c| c.official.as_deref() == Some(r.gid)).count() < 2 {
            continue;
        }
        if let Some(keep) = best_of(r, &list) {
            out.extend(tidy_one(r.gid, &keep.id));
            pack::settle_dir(&keep.id);
        }
    }
    out
}

/// 받은 묶음을 손으로 [묶음 넣기]할 때와 똑같이 넣고 공식 표시만 적음 → (번호, 이름, 지운 예전 번호 → 새 번호)
fn put(r: &Remote, zip: &Path) -> Result<(String, String, Vec<(String, String)>), String> {
    let n = pack::id_for_name(&r.name);
    let installed = pack::reload();
    // 같은 번호에 사람이 넣은 묶음(공식 표시 없음)은 '지운 그림'에 옮겨 둠 — 넣은 그림과 같으면(펫갤러리 묶음을 손으로 넣은 것) 뒤에 지움
    let aside = match installed.iter().find(|c| c.id == n && c.official.is_none()) {
        Some(h) => {
            let d0 = pack::digest_dir(&h.dir);
            let (_, to) = pack::remove_to(&h.id)?;
            Some((h.dir.clone(), to, d0))
        }
        None => None,
    };
    let c = match pack::import(zip) {
        Ok(c) => c,
        Err(e) => {
            // 못 넣었으면 옮겨 둔 것을 제자리로
            if let Some((back, to, _)) = &aside {
                if std::fs::rename(to, back).is_ok() {
                    pack::reload();
                }
            }
            return Err(format!("{}: {e}", r.name));
        }
    };
    pack::mark_official(&c.id, r.gid, &r.version, r.lead)?;
    if let Some((_, to, d0)) = aside {
        if d0.is_some() && pack::art_digest(&c.id) == d0 {
            let _ = std::fs::remove_dir_all(&to);
            log(format!("손으로 넣어 둔 {} 는 받은 공식 판과 같아 하나로 합침", r.name));
        } else {
            log(format!("같은 이름으로 넣어 둔 {} 는 '지운 그림'에 남김: {}", r.name, to.display()));
        }
    }
    let replaced = tidy_one(r.gid, &c.id);
    if !replaced.is_empty() {
        pack::settle_dir(&c.id); // 예전 것이 쓰던 이름 폴더가 비었으면 '루키 2' → '루키'
    }
    log(format!("공식 펫 넣음: {} ({}, 펫갤러리 판 {}) 동작 {}개", c.name, c.id, r.version, c.moves.len()));
    Ok((c.id, c.name, replaced))
}

/// 켠 뒤 뒷일로 한 번 돎. 받을 게 있으면 묻고(처음 한 번) 한 마리씩 받음. 못 받으면(망 끊김) 15분 뒤 다시.
/// 끝난 뒤에도 실을 종료하지 않고 [지금 받기]를 기다려 나중에 빠진 공식 펫을 바로 다시 채울 수 있게 함
pub fn run<N: Fn(Ev) + Sync>(notify: N) {
    loop {
        match run_once(&notify) {
            Ok(_) => wait_kick(None),
            Err(e) => {
                log(format!("기본 펫 받기 멈춤: {e}"));
                set_status(|s| {
                    s.phase = "error";
                    s.error = e.chars().take(160).collect();
                });
                notify(Ev::Progress);
                // 15분 뒤 다시(설정 [지금 받기]를 누르면 바로)
                wait_kick(Some(Duration::from_secs(900)));
            }
        }
    }
}

/// Ok(true) = 받을 것을 다 받음 · Ok(false) = 받을 게 없음 · Err = 망·파일 문제(다시 해 볼 것)
fn run_once<N: Fn(Ev) + Sync>(notify: &N) -> Result<bool, String> {
    let list = fetch_list()?;
    let installed = pack::reload();
    let st = load();
    let todo: Vec<&Remote> = list.iter().filter(|r| plan(r, &installed, st.pets.get(r.gid)) == Plan::Get).collect();
    // 이미 최신인 펫: 기록만 맞춤 + 남은 예전 판 정리
    for r in list.iter().filter(|r| plan(r, &installed, st.pets.get(r.gid)) == Plan::Fresh) {
        if st.pets.get(r.gid).is_none_or(|p| p.got != r.version) {
            update(|s| s.pets.entry(r.gid.to_owned()).or_default().got = r.version.clone());
        }
        let n = pack::id_for_name(&r.name);
        let replaced = tidy_one(r.gid, &n);
        if !replaced.is_empty() {
            pack::settle_dir(&n);
            notify(Ev::Changed(n, r.name.clone(), replaced));
        }
    }
    let total_files = todo.len();
    let total_bytes: u64 = todo.iter().map(|r| r.size).sum();
    if total_files == 0 {
        set_status(|s| s.phase = "none");
        notify(Ev::Progress);
        return Ok(false);
    }
    let repair_only = !todo.is_empty() && todo.iter().all(|r| installed.iter().any(|c| c.official.as_deref() == Some(r.gid)));
    if !st.go && !repair_only {
        let key = todo.iter().map(|r| format!("{}:{}", r.gid, r.version)).collect::<Vec<_>>().join(",");
        let later = if st.asked_key != key { 0 } else { st.later };
        if later >= 2 {
            set_status(|s| {
                s.phase = "paused";
                s.total_files = total_files;
                s.total_bytes = total_bytes;
            });
            notify(Ev::Progress);
            // 설정의 [지금 받기]를 누르면 그때 시작
            wait_kick(None);
        } else {
            set_status(|s| s.phase = "asking");
            notify(Ev::Ask(total_bytes.div_ceil(1_000_000)));
            let yes = wait_answer();
            update(|s| {
                s.asked_key = key.clone();
                s.later = if yes { later } else { later + 1 };
            });
            if !yes {
                set_status(|s| {
                    s.phase = "paused";
                    s.total_files = total_files;
                    s.total_bytes = total_bytes;
                });
                notify(Ev::Progress);
                log(format!("기본 펫 업데이트: 나중에({}번째) — 받을 양 {} MB", later + 1, total_bytes / 1_000_000));
                // 설정의 [지금 받기]를 누르면 그때 시작(안 누르면 다음에 켤 때 다시 물음)
                wait_kick(None);
            }
        }
        update(|s| s.go = true);
    }
    log(format!(
        "기본 펫 받기 시작(펫갤러리 묶음 그대로): {} · {} MB",
        todo.iter().map(|r| format!("{} {}", r.name, r.version)).collect::<Vec<_>>().join("·"),
        total_bytes / 1_000_000
    ));
    set_status(|s| {
        *s = Status { phase: "downloading", total_files, total_bytes, ..Status::default() };
    });
    notify(Ev::Progress);
    let mut before = 0u64;
    let last_note = Mutex::new(Instant::now());
    for r in todo {
        set_status(|s| s.current = r.name.clone());
        let on_bytes = |n: u64| {
            set_status(|s| s.done_bytes = before + n.min(r.size));
            // 진행 알림은 3초에 한 번만(설정 화면을 너무 자주 새로 그리지 않게)
            if let Ok(mut t) = last_note.lock() {
                if t.elapsed() >= Duration::from_secs(3) {
                    *t = Instant::now();
                    notify(Ev::Progress);
                }
            }
        };
        let zip = fetch_pack(r, &on_bytes)?;
        let sha = std::fs::read(&zip).map(|b| crate::update::sha256_hex(&b)).unwrap_or_default();
        log(format!("공식 펫 묶음 받음: {} 판 {} · {} B · sha256 {sha}", r.name, r.version, r.size));
        match put(r, &zip) {
            Ok((id, name, replaced)) => {
                update(|s| {
                    let p = s.pets.entry(r.gid.to_owned()).or_default();
                    p.got = r.version.clone();
                    p.repaired = r.version.clone();
                    p.removed = false;
                    p.bad.clear();
                    p.created = true;
                });
                notify(Ev::Changed(id, name, replaced));
            }
            Err(e) if is_transient_put_err(&e) => {
                // 디스크 잠금·쓰기 실패는 일시 문제 — bad 로 영구 건너뛰지 않고 다음 주기에 다시 시도
                log(format!("공식 펫 넣기 일시 실패(다시 시도): {e}"));
                return Err(e);
            }
            Err(e) => {
                // 묶음이 깨졌거나 넣을 수 없음 — 이 판은 다시 받지 않음(다음 판에서 다시)
                log(format!("공식 펫을 넣지 못했어요: {e}"));
                update(|s| s.pets.entry(r.gid.to_owned()).or_default().bad = r.version.clone());
            }
        }
        let _ = std::fs::remove_file(&zip);
        before += r.size;
        set_status(|s| {
            s.done_files += 1;
            s.done_bytes = before;
        });
        notify(Ev::Progress);
    }
    set_status(|s| {
        s.phase = "done";
        s.done_files = s.total_files;
        s.current.clear();
    });
    notify(Ev::Progress);
    log("기본 펫 받기 끝");
    Ok(true)
}

// ---------------------------------------------------------------- 시험

#[cfg(test)]
mod tests {
    use super::*;

    fn remote(gid: &'static str, name: &str, version: &str) -> Remote {
        Remote { gid, code: "ref-x", name: name.into(), version: version.into(), size: 10, lead: false, motion_count: 0 }
    }

    fn have(id: &str, name: &str, over: Option<&'static str>, official: Option<(&str, &str)>) -> Custom {
        Custom {
            id: id.into(), name: name.into(), from: "rooki", moves: vec!["idle".into()], ver: 1,
            fit: json!({}), once: vec![], turn_ms: 0, pace: 0.0, tidy: 0, labels: json!({}), views: json!({}),
            over, adjust: Value::Null, official: official.map(|(g, _)| g.to_owned()), official_v: official.map_or(String::new(), |(_, v)| v.to_owned()),
            missing: vec![], broken: vec![],
            dir: Default::default(),
        }
    }

    #[test]
    fn 받을지_정하기() {
        let r = remote("refrooki", "루키", "bcfb");
        let n = pack::id_for_name("루키");
        // 처음 깐 PC
        assert_eq!(plan(&r, &[], None), Plan::Get);
        // 같은 판이 이미 있음
        assert_eq!(plan(&r, &[have(&n, "루키", None, Some(("refrooki", "bcfb")))], None), Plan::Fresh);
        // 판이 바뀜 → 새로
        assert_eq!(plan(&r, &[have(&n, "루키", None, Some(("refrooki", "aaaa")))], None), Plan::Get);
        // 0.9.79~0.9.80 이 기본 펫 자리에 넣은 WebP 판만 있음 → 받아서(넣은 뒤 그것은 지움)
        let made = PetState { created: true, ..Default::default() };
        assert_eq!(plan(&r, &[have("u00000000ab", "루키", Some("rooki"), Some(("refrooki", "bcfb")))], Some(&made)), Plan::Get);
        // 0.9.79~0.9.80 이 이름 번호로 넣은 WebP 판(복댕이 — 판 번호는 같아도 묶음 그대로가 아님: pack 표시 없어 판이 빈 글) → 받음
        assert_eq!(plan(&remote("refbok", "복댕이", "2f61"), &[have(&pack::id_for_name("복댕이"), "복댕이", None, Some(("refbok", "")))], Some(&made)), Plan::Get);
        // 펫갤러리 묶음을 손으로 넣은 것(공식 표시 없음) → 최신판으로 합침
        assert_eq!(plan(&r, &[have(&n, "루키", None, None)], None), Plan::Get);
        // 사람이 지움 → 다시 안 넣음. 손으로 다시 넣으면 그때부터 다시
        let rm = PetState { removed: true, ..Default::default() };
        assert_eq!(plan(&r, &[], Some(&rm)), Plan::Skip);
        assert_eq!(plan(&r, &[have(&n, "루키", None, None)], Some(&rm)), Plan::Get);
        // 0.9.80 에서 사람이 지운 것(넣은 기록은 있는데 공식 펫도 그 자리 펫도 없음)
        assert_eq!(plan(&r, &[], Some(&made)), Plan::Skip);
        // 0.9.79 가 사람이 만든 기본 자리 펫에 동작만 채운 PC(공식 표시 없음) → 공식 루키는 받음(사람 펫은 그대로 둠)
        assert_eq!(plan(&r, &[have("u00000000ab", "루키", Some("rooki"), None)], Some(&made)), Plan::Get);
        // 넣다가 안 된 판은 그 판에선 다시 안 받음
        let bad = PetState { bad: "bcfb".into(), ..Default::default() };
        assert_eq!(plan(&r, &[], Some(&bad)), Plan::Skip);
        assert_eq!(plan(&remote("refrooki", "루키", "cccc"), &[], Some(&bad)), Plan::Get);
    }

    #[test]
    fn 공식_펫_빠진_모션_채우기_판정() {
        let mut r = remote("refbok", "복댕이", "2f61");
        r.motion_count = 26;
        let n = pack::id_for_name("복댕이");
        // 디스크 파일이 깨졌거나 빠짐(broken) → 같은 판이라도 다시 받음
        let mut broken = have(&n, "복댕이", None, Some(("refbok", "2f61")));
        broken.broken = vec!["walk".into()];
        assert_eq!(plan(&r, &[broken], None), Plan::Get);
        // 움직이는 동작이 아예 없음(moves 비어 있음) → 같은 판이라도 다시 받음
        let mut empty = have(&n, "복댕이", None, Some(("refbok", "2f61")));
        empty.moves.clear();
        assert_eq!(plan(&r, &[empty], None), Plan::Get);
        // 서버 motion_count(26) 보다 모자람 → 한 번 다시 받음, 같은 판을 이미 채워 봤으면(repaired) 반복 안 함
        let short = have(&n, "복댕이", None, Some(("refbok", "2f61")));
        assert_eq!(plan(&r, &[short.clone()], None), Plan::Get);
        let done = PetState { repaired: "2f61".into(), ..Default::default() };
        assert_eq!(plan(&r, &[short], Some(&done)), Plan::Fresh);
        // 동작 수가 서버 motion_count 이상이면(자동 생성 turnin·turnout 제외하고 셈) → 최신 그대로
        let mut full = have(&n, "복댕이", None, Some(("refbok", "2f61")));
        full.moves = (0..26).map(|i| format!("m{i}")).chain(["turnin".into(), "turnout".into()]).collect();
        assert_eq!(plan(&r, &[full], None), Plan::Fresh);
        // 일시 디스크 오류 vs 깨진 묶음 오류 구분
        assert!(is_transient_put_err("루키: 저장하지 못했어요: access denied"));
        assert!(!is_transient_put_err("루키: zip 파일이 아니거나 깨졌어요"));
    }

    #[test]
    fn 같은_공식_펫이_여럿이면_이름_번호를_남김() {
        let n = pack::id_for_name("냥키");
        let old = have("u00000000ab", "냥키", Some("nyangky"), Some(("refnyangky", "0043")));
        let mut new = have(&n, "냥키", None, Some(("refnyangky", "0043")));
        new.ver = 0; // 넣은 때가 앞서도 이름 번호가 남음
        let list = [old, new];
        assert_eq!(best_of(&REFS[2], &list).map(|c| c.id.as_str()), Some(n.as_str()));
        assert_eq!(for_builtin("nyangky", &list).as_deref(), Some(n.as_str()));
        assert_eq!(for_builtin("rooki", &list), None);
        assert_eq!(rank(&list[1]), 2);
        assert_eq!(rank(&have("u1", "콩이", None, None)), REFS.len());
    }

    #[test]
    fn 목록_읽기() {
        let ok = json!({ "pets": [], "reference": [
            { "code": "ref-bok", "name": "복댕이", "version": "2f6161d1be", "pack_size": 98609870 },
            { "code": "ref-rooki", "name": "루키", "version": "bcfbb142b1", "pack_size": 87810971 },
            { "code": "ref-zzz", "name": "모르는", "version": "ab", "pack_size": 1 } ] });
        let l = parse_list(ok.to_string().as_bytes()).unwrap();
        assert_eq!(l.iter().map(|r| (r.gid, r.version.as_str(), r.lead)).collect::<Vec<_>>(), [("refbok", "2f6161d1be", true), ("refrooki", "bcfbb142b1", false)]);
        for (k, v) in [("version", json!("../x")), ("version", json!("")), ("pack_size", json!(0)), ("pack_size", json!(300_000_000u64)), ("name", json!(""))] {
            let mut bad = ok.clone();
            bad["reference"][1][k] = v.clone();
            assert!(parse_list(bad.to_string().as_bytes()).is_err(), "{k} = {v}");
        }
        assert!(parse_list(br#"{"pets":[]}"#).is_err());
        assert!(parse_list(br#"{"reference":[]}"#).is_err());
    }

    /// 손으로 넣은 그림 해시(수동: MYPET_GALLERY_DIR=<ref-*.zip 폴더> MYPET_HAND_OUT=<적을 파일> cargo test --release 손으로_넣은_그림_해시 -- --ignored)
    /// — 다른 PC(가상 윈도우)가 자동으로 받은 공식 펫 그림과 견줄 기준. 줄마다 "이름 파일 sha256"
    #[test]
    #[ignore]
    fn 손으로_넣은_그림_해시() {
        let src = PathBuf::from(std::env::var("MYPET_GALLERY_DIR").expect("MYPET_GALLERY_DIR"));
        let out = PathBuf::from(std::env::var("MYPET_HAND_OUT").expect("MYPET_HAND_OUT"));
        let hand = std::env::temp_dir().join(format!("iconpet-hand-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&hand);
        let mut lines = Vec::new();
        for r in REFS {
            let z = src.join(format!("{}.zip", r.code));
            if !z.exists() {
                continue;
            }
            let (c, _) = pack::import_to(&hand, &z).unwrap();
            let mut v: Vec<(String, String)> = std::fs::read_dir(&c.dir).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().ends_with(".png"))
                .map(|e| (e.file_name().to_string_lossy().into_owned(), crate::update::sha256_hex(&std::fs::read(e.path()).unwrap()))).collect();
            v.sort();
            lines.extend(v.into_iter().map(|(f, h)| format!("{} {f} {h}", c.name)));
        }
        let _ = std::fs::remove_dir_all(&hand);
        std::fs::write(&out, lines.join("\n") + "\n").unwrap();
        println!("{}줄 → {}", lines.len(), out.display());
    }

    /// 실제 받기 끝까지(수동: MYPET_GALLERY_DIR=<펫갤러리 공식 묶음 zip 폴더 — ref-bok.zip·ref-rooki.zip 꼴> cargo test e2e_받기 -- --ignored --nocapture).
    /// 그 폴더로 시험 펫갤러리(127.0.0.1, scripts/test/gallery-server.mjs)를 열고, 예전 판(0.9.80)처럼 기본 펫 자리에 공식 표시 펫이 든 자료 폴더에서
    ///  ① 공식 펫이 이름마다 하나 · 넣은 그림 = 같은 zip 을 손으로 넣은 그림(파일마다 sha256 같음) · 예전 번호는 지움 · 이름 번호·같은 판이라도 pack 표시 없는 예전 WebP 판(복댕이)은 다시 받음
    ///  ② 두 번째는 받을 게 없음 ③ 서버 판이 바뀌면(묶음 파일의 바뀐 때를 바꿈) 그 펫만 새로 받음 ④ 사람이 지우면 다시 안 받음
    #[test]
    #[ignore]
    fn e2e_받기() {
        let src = PathBuf::from(std::env::var("MYPET_GALLERY_DIR").expect("MYPET_GALLERY_DIR"));
        let data = std::env::temp_dir().join(format!("iconpet-e2e-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        std::fs::create_dir_all(&data).unwrap();
        unsafe {
            std::env::set_var("MYPET_DATA_DIR", &data);
            std::env::set_var("MYPET_OFFICIAL_URL", "http://127.0.0.1:18792");
        }
        crate::home::dev_setup();
        std::fs::create_dir_all(data_dir()).unwrap();
        // 시험이 중간에 실패해도 시험 서버를 끄고 임시 자료를 지움
        struct Off(std::process::Child, PathBuf);
        impl Drop for Off {
            fn drop(&mut self) {
                let _ = self.0.kill();
                let _ = self.0.wait();
                let _ = std::fs::remove_dir_all(&self.1);
            }
        }
        let _srv = Off(std::process::Command::new("node").arg(concat!(env!("CARGO_MANIFEST_DIR"), "/scripts/test/gallery-server.mjs")).arg(&src).arg("18792")
            .stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().expect("node gallery-server"), data.clone());
        std::thread::sleep(Duration::from_millis(1500));
        let list = fetch_list().expect("목록");
        // 예전 판(0.9.80) 꼴: 기본 자리가 있는 공식 펫 하나를 기본 펫 자리 번호에 공식 표시(예전 판)로 넣어 둠
        let first = list.iter().find(|x| REFS.iter().any(|r| r.gid == x.gid && r.base.is_some())).expect("기본 자리 공식 펫");
        let (old, _) = pack::import_as(&src.join(format!("{}.zip", first.code)), None, REFS.iter().find(|x| x.gid == first.gid).and_then(|x| x.base)).expect("예전 꼴 넣기");
        pack::mark_official(&old.id, first.gid, "0000000000", false).unwrap();
        assert_ne!(old.id, pack::id_for_name(&first.name));
        // 0.9.80 꼴 둘째: 기본 자리 없는 공식 펫(복댕이)은 이름 번호·같은 판으로 들어 있지만 WebP 로 다시 만든 것(pack 표시 없음) → 다시 받아야 함
        let lead = list.iter().find(|x| REFS.iter().any(|r| r.gid == x.gid && r.lead)).expect("맨 앞 공식 펫");
        let (lc, _) = pack::import_as(&src.join(format!("{}.zip", lead.code)), None, None).expect("예전 꼴 넣기 2");
        pack::mark_official(&lc.id, lead.gid, &lead.version, true).unwrap();
        let cj = lc.dir.join("char.json");
        let mut v: Value = serde_json::from_slice(&std::fs::read(&cj).unwrap()).unwrap();
        v["official"].as_object_mut().unwrap().remove("pack");
        std::fs::write(&cj, v.to_string()).unwrap();
        pack::reload();
        assert_eq!(pack::find(&lc.id).map(|c| c.official_v), Some(String::new()), "pack 표시 없는 예전 판은 판을 빈 글로");
        update(|s| s.go = true);
        let events = Mutex::new(Vec::new());
        let t0 = Instant::now();
        assert_eq!(run_once(&|ev| events.lock().unwrap().push(format!("{ev:?}"))), Ok(true));
        println!("받아 넣기 {}마리 {:.1}초", list.len(), t0.elapsed().as_secs_f64());
        assert!(events.lock().unwrap().iter().any(|e| e.contains(&lead.name)), "pack 표시 없는 예전 {} 도 다시 받음", lead.name);
        let mine = pack::reload();
        let hand = data.join("손으로 넣기");
        std::fs::create_dir_all(&hand).unwrap();
        for x in &list {
            let all: Vec<&Custom> = mine.iter().filter(|c| c.official.as_deref() == Some(x.gid)).collect();
            assert_eq!(all.len(), 1, "{} 는 하나만", x.name);
            let c = all[0];
            assert_eq!((c.id.clone(), c.official_v.as_str()), (pack::id_for_name(&x.name), x.version.as_str()));
            // 같은 zip 을 손으로 넣은 결과와 그림 파일마다 같음
            let (h, _) = pack::import_to(&hand, &src.join(format!("{}.zip", x.code))).unwrap();
            let files = |d: &Path| {
                let mut v: Vec<(String, String)> = std::fs::read_dir(d).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().ends_with(".png"))
                    .map(|e| (e.file_name().to_string_lossy().into_owned(), crate::update::sha256_hex(&std::fs::read(e.path()).unwrap()))).collect();
                v.sort();
                v
            };
            let (a, b) = (files(&c.dir), files(&h.dir));
            let same = a.iter().filter(|f| b.contains(f)).count();
            println!("{}: 판 {} · 그림 {}개 중 손으로 넣은 것과 같음 {}개", x.name, x.version, a.len(), same);
            assert!(!a.is_empty() && a == b, "{} 그림이 손으로 넣은 것과 달라요", x.name);
        }
        assert!(!mine.iter().any(|c| c.id == old.id), "예전 기본 자리 공식 펫은 지움");
        assert!(mine.iter().filter(|c| c.official.is_some()).all(|c| c.dir.file_name().is_some_and(|f| f.to_string_lossy() == c.name)), "폴더 이름 = 펫 이름('루키 2' 아님)");
        assert!(events.lock().unwrap().iter().any(|e| e.contains(&old.id)), "예전 번호 → 새 번호 알림");
        // 두 번째: 받을 게 없음
        assert_eq!(run_once(&|_| {}), Ok(false), "두 번째는 받을 게 없어야");
        // 서버 판이 바뀜(시험 서버는 묶음 파일의 크기·바뀐 때로 판을 만듦 — 운영과 같은 셈) → 그 펫만 새로
        let z = src.join(format!("{}.zip", list[0].code));
        std::fs::File::options().append(true).open(&z).unwrap().set_modified(std::time::SystemTime::now()).unwrap();
        let list2 = fetch_list().unwrap();
        assert_ne!(list2[0].version, list[0].version, "판이 바뀌어야");
        let got = Mutex::new(Vec::new());
        assert_eq!(run_once(&|ev| if let Ev::Changed(_, n, _) = ev { got.lock().unwrap().push(n) }), Ok(true));
        assert_eq!(*got.lock().unwrap(), [list[0].name.clone()], "바뀐 펫만 새로 받음");
        let now = pack::reload();
        assert_eq!(now.iter().filter(|c| c.official.as_deref() == Some(list[0].gid)).map(|c| c.official_v.clone()).collect::<Vec<_>>(), [list2[0].version.clone()]);
        // 사람이 지움 → 다시 안 받음
        let c = now.into_iter().find(|c| c.official.as_deref() == Some(list[0].gid)).unwrap();
        pack::purge(&c.id).unwrap();
        forget(list[0].gid);
        assert_eq!(run_once(&|_| {}), Ok(false), "지운 공식 펫은 다시 안 받음");
    }
}
