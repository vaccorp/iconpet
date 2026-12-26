//! 설정·대화 기록·기록 파일.
//!
//! 사람에게 묻지 않는다: 작업 폴더는 `문서/mypet 작업` 으로 채우고, 고르고 싶을 때만 대화창 설정에서 바꾼다.
//! 로그인 정보·키는 여기 두지 않는다(각 프로그램 — Claude Code·Codex — 이 자기 자리에 둠).
//!
//! 폴더: 아이콘펫 폴더 하나(home.rs) —
//! 윈도우는 설치할 때 고른 곳(기본 C:\아이콘펫), 맥은 문서/아이콘펫. 예전 자리(%LOCALAPPDATA%\mypet · ~/Library/Application Support/mypet)는 켤 때 옮김
//!  - Data/settings.json  앱이 기억하는 것(펫들 — 이름·성격·AI·모델·이어 말하기 번호·예약 —, 작업 폴더, 펫 자리, 펫 자료 위치)
//!  - 펫/<펫 이름>/          그 펫의 대화 기록·기억(memory.md)·회고 — 속 번호는 pet.json
//!  - 펫/지운 펫/            보낸 펫 폴더(지우지 않고 옮겨 둠)
//!  - Data/iconpet.log    기록(512KB 넘으면 .1 로 넘김). 사람이 한 말·AI 답은 적지 않는다(길이만)
//!  - Data/webview/       윈도우 웹뷰2 자료(이 앱만)

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// 속 이름 — 데이터 폴더·로그인할 때 켜기·새 판 받는 곳이 이 이름이라 바꾸지 않음(바꾸면 깔린 앱이 새 판을 못 받음)
pub const APP_NAME: &str = "mypet";
/// 사람에게 보이는 이름
pub const DISPLAY_NAME: &str = "아이콘펫";
/// 작업 폴더 기본 이름(영어). `문서/mypet` 은 소스 저장소 폴더와 겹칠 수 있어 이름이 따로
pub const WORK_DIR_NAME: &str = "IconPet Work";
/// 예전 기본 이름 — 켤 때 한 번 WORK_DIR_NAME 으로 바꿈(home::upgrade_names). 못 바꾸면 그대로 씀
pub const OLD_WORK_DIR_NAMES: [&str; 2] = ["아이콘펫 작업", "mypet 작업"];
/// 펫 캐릭터(assets/characters/<id>) — 기본 펫 루키·냥키·멍키
pub const CHARACTERS: [(&str, &str); 3] = [("rooki", "루키"), ("nyangky", "냥키"), ("mungky", "멍키")];
/// 맥 번들 ID(로그인할 때 켜기 LaunchAgent 이름). 윈도우는 레지스트리 Run 값 이름으로 APP_NAME 을 씀
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub const BUNDLE_ID: &str = "kr.co.vaccorp.mypet";

/// 앱에 보이는 회사 저작권 한 줄(설정 아래·윈도우 파일 속성(build.rs)·맥 앱 정보(build-mac.sh)와 같은 글)
pub const COPYRIGHT: &str = "© 2026 아이콘펫";
/// 함께 쓴 오픈소스와 라이선스(빌드 때 scripts/licenses.mjs 가 만듦 — 손으로 고치지 않음)
pub const NOTICES: &str = include_str!("../assets/THIRD-PARTY-NOTICES.txt");

/// 라이선스 고지를 앱 자료 폴더에도 파일로(THIRD-PARTY-NOTICES.txt) — 바뀌었을 때만 씀
pub fn write_notices() -> PathBuf {
    let p = data_dir().join("THIRD-PARTY-NOTICES.txt");
    if std::fs::read_to_string(&p).ok().as_deref() != Some(NOTICES) {
        if let Err(e) = std::fs::write(&p, NOTICES) {
            log(format!("라이선스 고지 파일을 못 썼어요: {e}"));
        }
    }
    p
}

/// 앱 자료 폴더(<아이콘펫 폴더>/Data — home.rs)
pub fn data_dir() -> PathBuf {
    crate::home::data_dir()
}

pub fn home() -> Option<PathBuf> {
    #[cfg(windows)]
    let h = std::env::var("USERPROFILE");
    #[cfg(not(windows))]
    let h = std::env::var("HOME");
    h.ok().filter(|s| !s.is_empty()).map(PathBuf::from)
}

/// 문서 폴더(윈도우는 알려진 폴더 — OneDrive 로 옮겼어도 맞게, 못 찾으면 집/Documents)
pub fn documents_dir() -> PathBuf {
    #[cfg(windows)]
    if let Some(d) = crate::platform::documents_dir() {
        return d;
    }
    home().map(|h| h.join("Documents")).unwrap_or_else(|| PathBuf::from("."))
}

/// 작업 폴더 기본 자리 — 문서/IconPet Work. 예전 기본(문서/아이콘펫 작업·mypet 작업)을 아직 못 바꿨으면 그 사람 파일이 든 곳이라 그대로 씀
pub fn default_work_dir() -> PathBuf {
    let docs = documents_dir();
    let new = docs.join(WORK_DIR_NAME);
    if new.exists() {
        return new;
    }
    OLD_WORK_DIR_NAMES.iter().map(|n| docs.join(n)).find(|p| p.is_dir()).unwrap_or(new)
}

// ---------- 기록 ----------

/// 앱 기록(앱 자료/iconpet.log, 넘치면 iconpet.log.1). 0.9.66 까지의 mypet.log 는 처음 한 번 새 이름으로 옮김
pub fn log_path() -> PathBuf {
    let d = data_dir();
    let p = d.join(LOG_NAME);
    if !p.exists() {
        for (a, b) in [("mypet.log", LOG_NAME), ("mypet.log.1", LOG_OLD)] {
            let _ = fs::rename(d.join(a), d.join(b));
        }
    }
    p
}
const LOG_NAME: &str = "iconpet.log";
const LOG_OLD: &str = "iconpet.log.1";

/// 아이콘펫 폴더를 정하기 전(설치·옮기기 창)의 기록 — 정한 뒤 그 폴더 기록에 붙임
static EARLY: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
/// 켤 때 아이콘펫 폴더를 정하는 중(정하기 전 기록은 모아 둠 — 엉뚱한 자리에 앱 자료를 만들지 않게)
pub static SETTING_UP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn log(msg: impl AsRef<str>) {
    let msg = msg.as_ref();
    let line = format!("{} {}\n", stamp(now_secs()), msg);
    if cfg!(debug_assertions) {
        eprint!("{line}");
    }
    // 시험(cargo test) 중에는 사람의 진짜 데이터 폴더에 기록을 남기지 않음
    if cfg!(test) {
        return;
    }
    // 정하는 동안은 다 모아 둠 — 정한 자리에 미리 쓰면 옮겨 오는 예전 기록과 둘로 갈림(0.9.66 VM: 'mypet.log (새로 생김 …)')
    if SETTING_UP.load(std::sync::atomic::Ordering::Relaxed) {
        if let Ok(mut g) = EARLY.lock() {
            g.push(line);
        }
        return;
    }
    let early: Vec<String> = EARLY.lock().map(|mut g| std::mem::take(&mut *g)).unwrap_or_default();
    let line = early.concat() + &line;
    if gone(&data_dir()) {
        return;
    }
    let path = log_path();
    if fs::metadata(&path).map(|m| m.len() > 512 * 1024).unwrap_or(false) {
        let _ = fs::rename(&path, data_dir().join(LOG_OLD));
    }
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = f.write_all(line.as_bytes());
    }
}

/// 아이콘펫 폴더를 다 정함 — 모아 둔 기록을 그 폴더 기록에 붙임
pub fn setup_done() {
    SETTING_UP.store(false, std::sync::atomic::Ordering::SeqCst);
    if EARLY.lock().is_ok_and(|g| !g.is_empty()) && crate::home::root_known() {
        log("아이콘펫 폴더: ".to_owned() + &crate::home::root().display().to_string());
    }
}

pub fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// UTC 시각 글자(YYYY-MM-DD HH:MM:SS) — 시간 크레이트 없이
pub fn stamp_utc(secs: u64) -> String {
    stamp(secs)
}

fn stamp(secs: u64) -> String {
    let days = (secs / 86400) as i64;
    let rem = secs % 86400;
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}Z", rem / 3600, (rem % 3600) / 60, rem % 60)
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

// ---------- 펫(하나 = AI 세션 하나) ----------

/// 펫 성격 기본값(사람이 안 적으면) — 대화창 "다정한 비서"와 같은 말
pub const DEFAULT_PERSONA: &str = "다정하고 밝은 비서. 반말로 짧고 친근하게 말하고, 맡은 일은 꼼꼼하게 챙겨.";

/// 맞았을 때 반응 갈래(Pet::temper). 앞에 있는 갈래가 먼저 — "겁 많지만 용감한" 같은 글은 반격.
pub fn temper_of(persona: &str, id: &str) -> &'static str {
    const KEYS: [(&str, &[&str]); 4] = [
        // 한두 글자 줄기는 다른 낱말 속에 들어 있어(즐겁 ⊃ 겁, 도착한 ⊃ 착한, 사나이 ⊃ 사나, 단순한 ⊃ 순한) 길게 적음
        ("fight", &["용감", "씩씩", "당당", "대담", "터프", "까칠", "사나운", "사납", "츤데레", "다혈질", "승부욕", "장난꾸러기", "건방"]),
        ("cry", &["울보", "여린", "여려", "눈물", "감성적", "예민", "응석"]),
        ("hide", &["소심", "겁이 많", "겁 많", "겁많", "겁쟁이", "수줍", "부끄럼", "내성적", "조용한", "낯가림", "낯을 가"]),
        ("flee", &["느긋", "평화주의", "순둥", "얌전"]),
    ];
    let p = persona.trim();
    if !p.is_empty() && p != DEFAULT_PERSONA {
        for (kind, words) in KEYS {
            if words.iter().any(|w| p.contains(w)) {
                return kind;
            }
        }
    }
    let h = id.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32));
    ["flee", "cry", "fight", "hide"][(h % 4) as usize]
}

/// 예약 — 정한 시각에 그 펫에게 말을 걸어 일을 시킴(메일 확인·일정 확인·회고 등)
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct Schedule {
    pub id: String,
    pub title: String,
    pub prompt: String,
    /// "HH:MM"(이 컴퓨터 시각)
    pub at: String,
    /// 요일(0=일 … 6=토). 비면 매일
    pub days: Vec<u8>,
    pub on: bool,
    /// "" 보통 · "retro" 회고
    pub kind: String,
    /// 마지막으로 돈 때(유닉스 초) — 만들거나 고칠 때 지금으로(이미 지난 시각이 바로 돌지 않게)
    pub last: u64,
}

impl Schedule {
    /// 새 펫에 기본으로 넣는 하루 회고(밤 9시, 그날 나눈 말이 없으면 건너뜀)
    pub fn daily_retro() -> Self {
        Self { id: "retro".into(), title: "하루 회고".into(), prompt: String::new(), at: "21:00".into(), days: Vec::new(), on: true, kind: "retro".into(), last: now_secs() }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Pet {
    pub id: String,
    /// 이름 — AI 에게도 이 이름으로 불림
    pub name: String,
    /// 그림: "rooki" · "nyangky" · "mungky" · 넣은 펫 묶음 번호("u…", pack.rs)
    pub character: String,
    /// 성격·말투(사람이 적은 글 그대로 AI 에게)
    pub persona: String,
    /// 이 펫의 AI: "claude" · "codex" · ""(아직 — 붙은 것 중 먼저)
    pub provider: String,
    /// AI 마다 고른 모델(없으면 그 프로그램 기본)
    pub models: BTreeMap<String, String>,
    /// AI 마다 고른 노력(생각 깊이: low·medium·high·xhigh·max…, 없으면 그 모델 기본)
    pub efforts: BTreeMap<String, String>,
    /// 이어 말하기: AI 마다 마지막 대화 번호(Claude session_id · Codex thread_id)
    pub sessions: BTreeMap<String, String>,
    /// AI 마다 그 대화가 본 마지막 말 번호(Msg.seq) — 다른 AI 로 나눈 말을 이어 붙여 주려고
    pub seen: BTreeMap<String, u64>,
    pub schedules: Vec<Schedule>,
    /// 마지막 회고(유닉스 초)
    pub retro_at: u64,
    pub created: u64,
    /// 아이콘 펫: 누르면 여는 프로그램·폴더·파일(비면 AI 펫)
    pub open: String,
    /// 펫마다 끄기 — 기본은 모두 켬
    pub care_off: bool,
    pub social_off: bool,
    /// 말로 시킨 일의 대답을 소리로 읽지 않음
    pub voice_off: bool,
    /// 이름을 불러도 듣지 않음(마이크는 앱 전체 설정)
    pub call_off: bool,
    /// 목소리(tts::VOICES 의 번호 · "system" 컴퓨터 목소리 · 비면 캐릭터마다 기본) — "목소리 붙여"
    pub voice: String,
    /// 아이콘 펫 옆 아이콘(여는 프로그램·바로가기 그림) — "아이콘(앱/바로가기)의 크기와 위치, 숨기기까지 설정할수 있게"
    /// 크기(%, 0 = 100) · 자리("" 걷는 방향 뒤 · left · right · top 머리 위) · 숨김(숨겨도 펫을 누르면 엶)
    pub icon_size: u32,
    pub icon_pos: String,
    pub icon_hidden: bool,
    /// 게임 모드에서 쓸 동작 {칸(GAME_SLOTS): 그 캐릭터의 동작 이름} — 없는 칸은 앱이 고름
    pub game: BTreeMap<String, String>,
    /// 게임 모드 '파이팅' 끄기 — 다른 펫과 겨루지 않음
    pub fight_off: bool,
    /// 이 펫 크기(%) — 0 이면 앱 전체 펫 크기를 따름
    pub size: u32,
    /// 말로 맡긴 움직임(order.rs — "오후 6시까지 달려" · "계속 날아다녀") — 없으면 평소대로. 앱을 다시 켜도 이어짐
    pub order: Option<crate::order::Order>,
}

/// 게임 모드 동작 칸: 서 있기·걷기·달리기(Shift)·점프(스페이스)·때리기(F)·벽 타기(W)·벽에 매달리기·쉬기(S)
pub const GAME_SLOTS: [&str; 8] = ["idle", "walk", "run", "jump", "attack", "climb", "cling", "rest"];

/// 동작 이름 모양(그림 파일 이름에 쓰임): 영어 소문자·숫자·'-'
pub fn valid_motion(m: &str) -> bool {
    !m.is_empty() && m.len() <= 64 && m.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') && !m.starts_with('-')
}

impl Pet {
    pub fn new(name: &str, character: &str, persona: &str, provider: &str) -> Self {
        let character = valid_character(character);
        let mut p = Self {
            id: new_id("p"),
            character,
            persona: persona.trim().to_owned(),
            provider: provider.to_owned(),
            schedules: vec![Schedule::daily_retro()],
            created: now_secs(),
            ..Default::default()
        };
        p.set_name(name);
        p
    }

    /// 이름 — 비면 캐릭터 이름, 20자까지
    pub fn set_name(&mut self, name: &str) {
        let n: String = name.trim().chars().take(20).collect();
        self.name = if n.is_empty() { character_name(&self.character) } else { n };
    }

    pub fn character(&self) -> &str {
        if known_character(&self.character) { &self.character } else { "rooki" }
    }

    pub fn persona(&self) -> &str {
        let p = self.persona.trim();
        if p.is_empty() { DEFAULT_PERSONA } else { p }
    }

    /// 게임 모드에서 다른 펫에게 여러 번 맞았을 때 하는 반응:
    /// 성격 글에서 고름 — fight 반격 · cry 울음 · hide 숨기 · flee 도망. 성격 글에 실마리가 없으면 펫 id 로 늘 같은 하나.
    pub fn temper(&self) -> &'static str {
        temper_of(&self.persona, &self.id)
    }

    pub fn model(&self, provider: &str) -> Option<String> {
        self.models.get(provider).map(|m| m.trim().to_owned()).filter(|m| !m.is_empty())
    }

    /// 아이콘 펫(누르면 여는 것이 있음)
    pub fn is_icon(&self) -> bool {
        !self.open.trim().is_empty()
    }

    pub fn effort(&self, provider: &str) -> Option<String> {
        self.efforts.get(provider).map(|m| m.trim().to_owned()).filter(|m| !m.is_empty())
    }
}

/// 쓸 수 있는 캐릭터(루키·냥키·멍키 또는 이 컴퓨터에 넣은 펫 묶음), 아니면 루키
pub fn valid_character(c: &str) -> String {
    if known_character(c) { c.to_owned() } else { "rooki".to_owned() }
}

pub fn known_character(c: &str) -> bool {
    CHARACTERS.iter().any(|(id, _)| *id == c) || crate::pack::exists(c)
}

pub fn character_name(c: &str) -> String {
    if let Some(x) = crate::pack::find(c) {
        return x.name;
    }
    CHARACTERS.iter().find(|(id, _)| *id == c).map_or("루키", |(_, name)| name).to_owned()
}

/// 실행 파일 안 캐릭터(트레이·창 아이콘, 기본 목소리) — 넣은 펫 묶음은 공방에서 시작한 캐릭터
pub fn base_character(c: &str) -> &'static str {
    if let Some(x) = crate::pack::find(c) {
        return x.from;
    }
    CHARACTERS.iter().find(|(id, _)| *id == c).map_or("rooki", |(id, _)| id)
}

/// 겹치지 않는 짧은 번호(펫·예약)
pub fn new_id(prefix: &str) -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}{:x}", (nanos / 1000) ^ (n << 40))
}

// ---------- 설정 ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// 펫들(하나 = AI 세션 하나). 늘 하나 이상
    pub pets: Vec<Pet>,
    /// 대화창에서 보고 있는 펫
    pub active: String,
    /// 작업 폴더(없으면 기본 `문서/mypet 작업`) — AI 가 일을 시작하는 자리. 막는 곳은 아님(평소 세션처럼 다 함)
    pub work_dir: Option<PathBuf>,
    /// 로그인할 때 켜기
    pub autostart: bool,
    /// 화면 판 위를 돌아다니기
    pub wander: bool,
    /// 펫 머리 위 이름 보이기
    pub names: bool,
    /// 다른 프로그램이 전체 화면(게임·영상·발표)일 때도 펫 보이기 — 끄면(기본) 그동안 숨음
    pub fullscreen_show: bool,
    /// 펫 크기(%, 60~300, 기본 100 = 96 CSS px) — "펫크기 키우는건 더 풀어도" 로 180 → 300
    pub pet_size: u32,
    /// 말로 부르기 — 마이크로 펫 이름을 부르면 그 펫에게 말이 감(켤 때 모델을 받으므로 기본 끔)
    pub voice: bool,
    /// 말로 부른 일의 대답을 소리로도 읽기
    pub voice_reply: bool,
    /// 펫끼리 어울리기 — 걷다 마주치면 인사하고 뛰어넘음(보여 주기만, AI 안 씀)
    pub social: bool,
    /// 펫이 먼저 말 걸기 — 오래 쉬지 않으면 쉬자고, 가끔 응원·놀아 달라고(보여 주기만, AI 안 씀)
    pub care: bool,
    /// 마우스 무시 — 펫 창이 클릭을 안 받아 아래 프로그램이 눌리고, 펫이 마우스를 쫓지도 않음
    pub mouse_ignore: bool,
    /// 대화창 여럿 동시에 — 켜면 다른 펫을 누를 때 그 펫 옆에 대화창이 하나 더,
    /// 끄면(기본) 대화창 하나가 누른 펫 옆으로 옮겨 감
    pub chat_many: bool,
    /// 화면 판을 깐 모니터(작업 영역 가운데, 화면 단위)
    pub board_at: Option<(f64, f64)>,
    /// 사람이 놓아 둔 펫 가로 자리(판 폭에 대한 비율, 펫마다)
    pub spots: BTreeMap<String, f64>,
    /// 이 판 번호에서 화면 판이 클릭을 먹었거나 안 보였음 → 작은 창으로(윈도우 안전장치)
    pub board_broken: Option<String>,
    /// 작은 창일 때 펫 발 자리(화면 단위: 가운데 x, 아래 y)
    pub pet_pos: Option<(f64, f64)>,
    /// 사람이 맞춘 대화창 크기(CSS px) — 다시 열어도 그 크기
    pub main_size: Option<(f64, f64)>,
    pub pet_hidden: bool,
    /// 처음 화면(연결·첫 펫 만들기)을 한 번이라도 지나갔는지
    pub setup_seen: bool,
    /// 사람이 [AI 연결]에서 [연결]한 AI(id) — 이 밖의 AI 는 이 컴퓨터에 로그인돼 있어도 앱이 쓰지 않음.
    /// None = 0.9.64 까지의 설정(처음엔 아무것도 연결 안 됨)
    pub ai_on: Option<Vec<String>>,
    /// ai_on 이 사람이 누른 것만 담고 있는지 — 0.9.65 는 펫 대화 기록으로 연결을 이어받았음(false), 0.9.66 이 한 번 걸러 true
    pub ai_hand: bool,
    /// 펫 자료 위치(사람이 설정에서 옮긴 곳). None = <아이콘펫 폴더>/펫
    pub pets_home: Option<PathBuf>,
    /// 다음에 켤 때 펫 자료를 옮길 곳(옮기는 동안 앱이 펫 자료를 쓰지 않게 켤 때 맨 먼저 함)
    pub pets_move_to: Option<PathBuf>,
    /// 지난번 옮기기가 안 된 까닭(설정에 보임 — 펫 자료는 예전 자리 그대로)
    pub pets_move_err: String,
    /// 말로 맡긴 알림(remind.rs). 앱을 껐다 켜도 남고, 꺼진 사이 지난 것은 켜자마자 한 번 울림
    pub reminders: Vec<crate::remind::Reminder>,
    /// 사람이 고른 언어("ko"·"en" …). 빈 값 = 운영체제 따라가기(기본 — 고른 적 없는 사람·처음 깐 사람). lang.rs
    pub lang: String,
}

/// 펫 크기 고르는 범위(%)
pub const PET_SIZE_MIN: u32 = 60;
pub const PET_SIZE_MAX: u32 = 300;

impl Settings {
    /// 펫 크기 배율(1.0 = 96 CSS px)
    pub fn pet_scale(&self) -> f64 {
        f64::from(self.pet_size.clamp(PET_SIZE_MIN, PET_SIZE_MAX)) / 100.0
    }
    /// 그 펫의 크기 배율 — 펫마다 정했으면 그것, 아니면 앱 전체
    pub fn scale_of(&self, p: &Pet) -> f64 {
        if p.size == 0 { self.pet_scale() } else { f64::from(p.size.clamp(PET_SIZE_MIN, PET_SIZE_MAX)) / 100.0 }
    }
    /// 가장 큰 펫의 배율(마우스가 바닥 가까운지 볼 때)
    pub fn biggest_scale(&self) -> f64 {
        self.pets.iter().map(|p| self.scale_of(p)).fold(self.pet_scale(), f64::max)
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            pets: Vec::new(),
            active: String::new(),
            work_dir: None,
            autostart: true,
            wander: true,
            names: true,
            fullscreen_show: false,
            pet_size: 100,
            voice: false,
            voice_reply: true,
            social: true,
            care: true,
            mouse_ignore: false,
            chat_many: false,
            board_at: None,
            spots: BTreeMap::new(),
            board_broken: None,
            pet_pos: None,
            main_size: None,
            pet_hidden: false,
            setup_seen: false,
            ai_on: None,
            ai_hand: false,
            pets_home: None,
            pets_move_to: None,
            pets_move_err: String::new(),
            reminders: Vec::new(),
            lang: String::new(),
        }
    }
}

impl Settings {
    fn path() -> PathBuf {
        data_dir().join("settings.json")
    }

    pub fn load() -> Self {
        let raw: serde_json::Value = fs::read_to_string(Self::path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        let mut s: Settings = serde_json::from_value(raw.clone()).unwrap_or_default();
        if s.pets.is_empty() {
            let p = migrate_first_pet(&raw);
            log(format!("펫이 없어 하나 만듦: {} ({})", p.name, p.character));
            s.active = p.id.clone();
            s.pets.push(p);
            s.save();
        }
        s.fix_active();
        // 사람이 [AI 연결]에서 [연결]을 누른 AI 만 씀.
        // 0.9.65 는 펫이 대화에 쓴 AI 를 연결로 이어받아, 누른 적 없는 Claude 가 공방 머리 줄·크레딧·에이전트에 나왔음 → 한 번 걸러
        // 0.9.65 를 쓰는 동안 사람이 실제로 누른 [연결]만 남김(앱 기록의 "AI 연결: <id>"·"AI 연결 끊음: <id>" 줄로)
        if !s.ai_hand {
            let before = s.ai_on.clone().unwrap_or_default();
            let now_log = log_path(); // 먼저 불러 예전 이름(mypet.log)을 옮겨 둠
            let mut log_text = fs::read_to_string(data_dir().join(LOG_OLD)).unwrap_or_default();
            log_text.push_str(&fs::read_to_string(now_log).unwrap_or_default());
            let kept = if s.ai_on.is_some() { pressed_after_move(&log_text) } else { Vec::new() };
            log(format!(
                "AI 연결: 사람이 [연결]을 누른 AI 만 씀 — {} (예전 설정에 있던 것: {})",
                if kept.is_empty() { "지금은 없음".to_owned() } else { kept.join(", ") },
                if before.is_empty() { "없음".to_owned() } else { before.join(", ") }
            ));
            s.ai_on = Some(kept);
            s.ai_hand = true;
            s.save();
        }
        // 앱 전체 끄기(0.4.0) → 펫마다 끄기로 옮김
        let mut moved = false;
        for (on, name) in [(&mut s.care, "먼저 말 걸기"), (&mut s.social, "펫끼리 어울리기"), (&mut s.voice_reply, "소리 대답")] {
            if !*on {
                *on = true;
                moved = true;
                log(format!("{name} 끔을 펫마다 끔으로 옮김"));
                for p in &mut s.pets {
                    match name {
                        "먼저 말 걸기" => p.care_off = true,
                        "펫끼리 어울리기" => p.social_off = true,
                        _ => p.voice_off = true,
                    }
                }
            }
        }
        if moved {
            s.save();
        }
        // 펫 폴더 = 펫 이름(예전 꼴 번호 폴더는 이름으로, 바뀐 이름은 따라감)
        crate::home::sync_pets(&s.pets.iter().map(|p| (p.id.clone(), p.name.clone())).collect::<Vec<_>>());
        s
    }

    pub fn save(&self) {
        if let Ok(s) = serde_json::to_string_pretty(self) {
            write_atomic(&Self::path(), s.as_bytes());
        }
    }

    pub fn fix_active(&mut self) {
        if !self.pets.iter().any(|p| p.id == self.active) {
            self.active = self.pets.first().map(|p| p.id.clone()).unwrap_or_default();
        }
    }

    pub fn work_dir(&self) -> PathBuf {
        self.work_dir.clone().unwrap_or_else(default_work_dir)
    }

    pub fn pet(&self, id: &str) -> Option<&Pet> {
        self.pets.iter().find(|p| p.id == id)
    }

    pub fn pet_mut(&mut self, id: &str) -> Option<&mut Pet> {
        self.pets.iter_mut().find(|p| p.id == id)
    }
}

/// 첫 펫 — 0.1 설정(provider·models·character·pet_name·sessions)과 history.json 이 있으면 그대로 옮김
fn migrate_first_pet(old: &serde_json::Value) -> Pet {
    let s = |k: &str| old.get(k).and_then(|v| v.as_str()).unwrap_or("").to_owned();
    let map = |k: &str| -> BTreeMap<String, String> { old.get(k).and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default() };
    let mut p = Pet::new(&s("pet_name"), &s("character"), "", &s("provider"));
    crate::home::note_pet(&p.id, &p.name);
    p.models = map("models");
    p.sessions = map("sessions");
    let old_hist = data_dir().join("history.json");
    if old_hist.is_file() {
        let _ = fs::create_dir_all(pet_dir(&p.id));
        let mut h: Vec<Msg> = fs::read_to_string(&old_hist).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        for (i, m) in h.iter_mut().enumerate() {
            m.seq = i as u64 + 1;
        }
        // 옛 대화는 이어 말하기 번호가 본 것으로
        let last = h.last().map_or(0, |m| m.seq);
        for k in p.sessions.keys().cloned().collect::<Vec<_>>() {
            p.seen.insert(k, last);
        }
        save_history(&p.id, &h);
        let _ = fs::remove_file(&old_hist);
    }
    p
}

// ---------- 펫 폴더(대화 기록·기억·회고) ----------
//  pets/<id>/history.json  대화(최근 300개)
//  pets/<id>/history-old.jsonl  그 앞 대화(켜 둔 동안 300개를 넘은 것) — [새 대화] 때 지난 대화/ 로 옮김
//  pets/<id>/memory.md     오래 가는 기억 — 펫(AI)이 직접 고침. AI·모델을 바꿔도 이걸로 이어짐
//  pets/<id>/회고/<날짜>.md  회고

/// 그 펫의 폴더 — <펫 자료>/<펫 이름>(속 번호는 pet.json · home.rs)
pub fn pet_dir(id: &str) -> PathBuf {
    crate::home::pet_dir(id)
}

pub fn history_path(id: &str) -> PathBuf {
    pet_dir(id).join("history.json")
}

pub fn memory_path(id: &str) -> PathBuf {
    pet_dir(id).join("memory.md")
}

pub fn retro_dir(id: &str) -> PathBuf {
    pet_dir(id).join("회고")
}

/// 펫을 보냄 — 지우지 않고 `<펫 자료>/지운 펫/<이름> <때>` 로 옮김(되살릴 수 있게)
pub fn retire_pet(id: &str) -> Option<PathBuf> {
    crate::home::retire_pet(id)
}

// ---------- 대화 기록 ----------

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Msg {
    /// 펫 안에서 늘어나는 번호(1부터)
    pub seq: u64,
    /// "user" · "ai" · "note"
    pub role: String,
    /// 답한 AI("claude"·"codex"), 사람 말은 보낸 곳
    pub provider: String,
    /// 답한 모델(알 때)
    pub model: String,
    /// 답(AI 는 마지막 답 글만 — 일하는 중에 한 말은 ctx 로)
    pub text: String,
    /// 일하는 동안 한 말("확인해 볼게요" 등) — "생각하는동안에 컨텍스트는 안보여주고 대답만". '한 일' 안에 접어 둠
    #[serde(skip_serializing_if = "String::is_empty")]
    pub ctx: String,
    /// 한 일(파일 읽음 등) — 답 안에 차례대로 보이는 줄. "!" 로 시작하면 알림
    pub steps: Vec<String>,
    pub ok: bool,
    /// 못 했을 때 까닭(멈췄어요·로그인이 필요해요 등)
    pub error: String,
    pub at: u64,
    /// "예약 · 아침 메일" · "회고" · ""
    pub tag: String,
}

pub const HISTORY_MAX: usize = 300;
/// 메모리에서 덜어 낸 앞 대화(한 줄에 한 마디) — [새 대화] 때 `지난 대화/` 로 같이 옮김
const HISTORY_OLD: &str = "history-old.jsonl";

pub fn load_history(id: &str) -> Vec<Msg> {
    fs::read_to_string(history_path(id)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

/// 휴지통으로 보낸 자리(앱 지우기) — 앱이 끝날 때까지 그 아래에는 폴더도 파일도 다시 만들지 않음
static GONE: std::sync::RwLock<Vec<(PathBuf, bool)>> = std::sync::RwLock::new(Vec::new());

/// 그 자리를 보냈다고 적어 둠(on) · 못 보냈으면 풂(off — 저장이 그대로 되게)
#[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
pub fn set_gone(p: &Path, on: bool) {
    let mut g = GONE.write().unwrap_or_else(|e| e.into_inner());
    g.retain(|(x, _)| x != p);
    g.push((p.to_owned(), on));
}

/// 휴지통으로 보낸 자리이거나 그 아래인가 — 보낸 폴더 안에 못 보낸 폴더가 있으면 가까운 쪽을 따름
pub fn gone(p: &Path) -> bool {
    GONE.read().unwrap_or_else(|e| e.into_inner()).iter().filter(|(g, _)| p.starts_with(g)).max_by_key(|(g, _)| g.components().count()).is_some_and(|(_, on)| *on)
}

/// 자료 폴더 만들기 — 휴지통으로 보낸 자리에는 만들지 않음
pub fn make_dir(p: &Path) -> std::io::Result<()> {
    if gone(p) {
        return Err(std::io::Error::other("휴지통으로 보낸 폴더"));
    }
    fs::create_dir_all(p)
}

pub fn save_history(id: &str, h: &[Msg]) {
    let _ = make_dir(&pet_dir(id));
    let start = h.len().saturating_sub(HISTORY_MAX);
    if let Ok(s) = serde_json::to_string_pretty(&h[start..]) {
        write_atomic(&history_path(id), s.as_bytes());
    }
}

/// 켜 둔 채 쌓인 대화를 최근 HISTORY_MAX 개만 메모리에 남김 — 앞부분은 펫 폴더 파일에 덧붙여 두고, 적었을 때만 덜어 냄(다 쥐고 있으면 쓴 만큼 늘어나 대화창 열기가 느려짐)
pub fn trim_history(id: &str, h: &mut Vec<Msg>) {
    trim_to(&pet_dir(id).join(HISTORY_OLD), h);
}

fn trim_to(file: &Path, h: &mut Vec<Msg>) {
    let cut = h.len().saturating_sub(HISTORY_MAX);
    if cut == 0 || gone(file) {
        return;
    }
    let mut out = String::from("\n"); // 앞서 쓰다 끊긴 줄이 있어도 새 줄부터
    for m in &h[..cut] {
        let Ok(line) = serde_json::to_string(m) else { return };
        out.push_str(&line);
        out.push('\n');
    }
    let wrote = fs::OpenOptions::new().create(true).append(true).open(file).and_then(|mut f| f.write_all(out.as_bytes()));
    if wrote.is_ok() {
        h.drain(..cut);
    }
}

/// 덜어 둔 앞 대화 + 지금 대화(차례대로, 겹친 말은 한 번만 — 번호 없는 옛 기록(seq 0)은 겹쳤는지 알 수 없어 모두 남김)
fn whole_from(file: &Path, h: Vec<Msg>) -> Vec<Msg> {
    whole_with(&fs::read(file).unwrap_or_default(), h)
}

fn whole_with(old: &[u8], h: Vec<Msg>) -> Vec<Msg> {
    let old = String::from_utf8_lossy(old);
    let mut seen = std::collections::HashSet::new();
    old.lines().filter_map(|l| serde_json::from_str::<Msg>(l).ok()).chain(h).filter(|m| m.seq == 0 || seen.insert((m.seq, m.at, m.role.clone(), m.text.clone()))).collect()
}

/// [새 대화] 때 지난 대화를 못 옮긴 까닭 — 화면에 짧게 알림
#[derive(Debug, PartialEq)]
pub enum ChatSaveFail {
    /// 디스크가 참
    Full,
    /// 쓸 권한이 없음
    Denied,
    /// `지난 대화` 이름 자리에 폴더 아닌 파일이 있음
    FileInPlace,
    Other(String),
}

impl ChatSaveFail {
    fn of(e: &std::io::Error) -> Self {
        use std::io::ErrorKind::*;
        match e.kind() {
            StorageFull | QuotaExceeded => Self::Full,
            PermissionDenied | ReadOnlyFilesystem => Self::Denied,
            AlreadyExists | NotADirectory => Self::FileInPlace,
            _ => Self::Other(e.to_string()),
        }
    }
}

/// 지난 대화를 `지난 대화/<때>.json` 으로 옮기고 **쓴 것을 확인한 뒤에만** 덜어 둔 앞 대화(history-old.jsonl)를 지움.
/// 어느 단계든 못 하면 Err — 부른 쪽은 지금 대화를 비우지 않아야 함
pub fn archive_chat(id: &str, h: &[Msg]) -> Result<(), ChatSaveFail> {
    archive_in(&pet_dir(id), h, now_secs())
}

fn archive_in(pet: &Path, h: &[Msg], stamp: u64) -> Result<(), ChatSaveFail> {
    let old_file = pet.join(HISTORY_OLD);
    // 덜어 둔 앞 대화를 읽지 못하면(없는 것과 다름) 그것만 빠진 채 옮기고 지워 버릴 수 있으니 여기서 멈춤
    let old = match fs::read(&old_file) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(ChatSaveFail::of(&e)),
    };
    let text = serde_json::to_string_pretty(&whole_with(&old, h.to_vec())).map_err(|e| ChatSaveFail::Other(e.to_string()))?;
    let dir = pet.join("지난 대화");
    if dir.is_file() {
        return Err(ChatSaveFail::FileInPlace);
    }
    fs::create_dir_all(&dir).map_err(|e| ChatSaveFail::of(&e))?;
    // 같은 초에 또 옮겨도 앞 것을 덮지 않게 빈 이름을 찾음
    let mut target = dir.join(format!("{stamp}.json"));
    let mut n = 2;
    while target.exists() {
        target = dir.join(format!("{stamp}-{n}.json"));
        n += 1;
    }
    let tmp = target.with_extension("tmp");
    let written = fs::write(&tmp, text.as_bytes()).and_then(|()| fs::rename(&tmp, &target)).and_then(|()| fs::metadata(&target)).and_then(|m| {
        if m.len() == text.len() as u64 { Ok(()) } else { Err(std::io::Error::new(std::io::ErrorKind::WriteZero, "쓴 크기가 다름")) }
    });
    if let Err(e) = written {
        let _ = fs::remove_file(&tmp);
        return Err(ChatSaveFail::of(&e));
    }
    // 여기부터는 옮긴 것이 확인됨 — 앞 대화 파일을 지움(못 지우면 대화도 비우지 않고 알림)
    match fs::remove_file(&old_file) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(ChatSaveFail::of(&e)),
    }
}

/// 지금 대화 파일을 비움 — 못 비우면 Err(옛 대화가 다시 뜨지 않게 부른 쪽이 알림)
pub fn clear_history(id: &str) -> Result<(), ChatSaveFail> {
    make_dir(&pet_dir(id)).map_err(|e| ChatSaveFail::of(&e))?;
    clear_in(&history_path(id))
}

fn clear_in(file: &Path) -> Result<(), ChatSaveFail> {
    let tmp = file.with_extension("tmp");
    fs::write(&tmp, b"[]").and_then(|()| fs::rename(&tmp, file)).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        ChatSaveFail::of(&e)
    })
}

pub fn write_atomic(path: &Path, bytes: &[u8]) {
    if gone(path) {
        return;
    }
    let tmp = path.with_extension("tmp");
    if fs::write(&tmp, bytes).is_ok() {
        let _ = fs::rename(&tmp, path);
    }
}

/// 0.9.65 의 "AI 연결 옮김" 줄 뒤로 사람이 [연결]을 눌러 아직 끊지 않은 AI — 앱 기록 줄 "AI 연결: <id>" · "AI 연결 끊음: <id>"
fn pressed_after_move(log_text: &str) -> Vec<String> {
    let Some(at) = log_text.rfind("AI 연결 옮김(0.9.65)") else { return Vec::new() };
    let mut on: Vec<String> = Vec::new();
    for line in log_text[at..].lines() {
        if let Some(id) = line.split_once("AI 연결 끊음: ").map(|(_, r)| r.trim()) {
            on.retain(|x| x != id);
        } else if let Some(id) = line.split_once("AI 연결: ").map(|(_, r)| r.trim()) {
            if !id.is_empty() && id.chars().all(|c| c.is_ascii_lowercase()) && !on.iter().any(|x| x == id) {
                on.push(id.to_owned());
            }
        }
    }
    on
}

#[cfg(test)]
mod tests {
    /// 켜 둔 채 700마디 — 메모리는 300개로 줄어도 디스크 기록·AI 에 넘기는 앞 대화·[새 대화] 때 옮기는 기록은 그대로
    #[test]
    fn long_talk_keeps_everything_but_memory() {
        use super::{HISTORY_MAX, Msg, trim_to, whole_from};
        let dir = std::env::temp_dir().join(format!("mypet-hist-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("history-old.jsonl");
        let msg = |i: u64| Msg { seq: i, role: if i % 2 == 1 { "user" } else { "ai" }.into(), text: format!("말 {i}\n둘째 줄"), ok: true, at: 1000 + i, ..Default::default() };
        let all: Vec<Msg> = (1..=700).map(msg).collect();
        let mut h = Vec::new();
        for m in &all {
            h.push(m.clone());
            trim_to(&file, &mut h); // 저장할 때마다
        }
        assert_eq!(h.len(), HISTORY_MAX, "메모리에 남은 말");
        let seqs = |v: &[Msg]| v.iter().map(|m| (m.seq, m.text.clone())).collect::<Vec<_>>();
        assert_eq!(seqs(&h), seqs(&all[400..]), "마지막 300개 그대로");
        for (session, seen) in [(false, 0), (true, 0), (true, 650), (true, 700)] {
            assert_eq!(crate::pets::with_carryover("새 말", &h, session, seen), crate::pets::with_carryover("새 말", &all, session, seen), "AI 에 넘기는 앞 대화");
        }
        assert_eq!(seqs(&whole_from(&file, h.clone())), seqs(&all), "덜어 낸 앞 대화까지 모두");
        // 쓰다 끊긴 줄·두 번 적힌 줄이 있어도
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new().append(true).open(&file).unwrap();
        write!(f, "{{\"seq\":9,\"ro").unwrap();
        let mut more: Vec<Msg> = (401..=702).map(msg).collect();
        trim_to(&file, &mut more);
        assert_eq!(whole_from(&file, more).len(), 702, "깨진 줄 뒤에 적은 것도, 겹친 것은 한 번만");
        // 번호·때가 없는 옛 기록(0 으로 읽힘)은 글이 같아도 하나로 합치지 않고, 번호가 같아도 글이 다르면 다른 말
        let old: Vec<Msg> = ["네", "네", "아니요"].iter().map(|t| Msg { role: "user".into(), text: (*t).into(), ..Default::default() }).chain(["하나", "둘"].iter().map(|t| Msg { seq: 1, role: "user".into(), text: (*t).into(), ..Default::default() })).collect();
        assert_eq!(whole_from(&dir.join("아직 없음"), old).len(), 5, "번호 없는 옛 말도 모두 남음");
        // 못 적으면(폴더가 없음) 메모리에서 덜어 내지 않음
        let mut keep = all.clone();
        trim_to(&dir.join("없는 폴더").join("x"), &mut keep);
        assert_eq!(keep.len(), 700, "못 적었으면 그대로 둠");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ai_on_keeps_only_pressed() {
        use super::pressed_after_move;
        let log = "2026-12-16 02:40:00Z AI 연결: codex\n\
                   2026-12-16 02:49:25Z AI 연결 옮김(0.9.65): 펫이 대화에 쓴 AI 만 연결로 이어받음 — claude, orca\n\
                   2026-12-16 02:49:34Z 연결 claude: 로그인됨 · 앱에서 연결 안 함\n\
                   2026-12-16 02:55:00Z AI 연결: gemini\n\
                   2026-12-16 02:56:00Z AI 연결: opencode\n\
                   2026-12-16 02:57:00Z AI 연결 끊음: opencode\n";
        assert_eq!(pressed_after_move(log), vec!["gemini".to_owned()], "옮김 뒤에 눌러 남은 것만(옮겨 온 claude·orca, 옮김 앞 codex, 끊은 opencode 는 뺌)");
        assert!(pressed_after_move("AI 연결: claude\n").is_empty(), "0.9.65 옮김 줄이 없으면 없음");
    }

    use super::*;

    /// [새 대화] 때 지난 대화 파일을 쓰지 못하면 Err — 앞 대화(history-old.jsonl)도 쓴 것이 확인된 뒤에만 지움
    #[test]
    fn archive_keeps_old_until_written() {
        let msg = |i: u64| Msg { seq: i, role: if i % 2 == 1 { "user" } else { "ai" }.into(), text: format!("말 {i}"), ok: true, at: 1000 + i, ..Default::default() };
        let base = std::env::temp_dir().join(format!("mypet-arch-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        // 펫 폴더 하나 — 앞 대화 3마디(파일) + 지금 대화 2마디
        let fresh = |name: &str| {
            let pet = base.join(name);
            fs::create_dir_all(&pet).unwrap();
            let lines: String = (1..=3).map(|i| serde_json::to_string(&msg(i)).unwrap() + "\n").collect();
            fs::write(pet.join(HISTORY_OLD), lines).unwrap();
            (pet, (4..=5).map(msg).collect::<Vec<Msg>>())
        };
        let seqs = |v: &[Msg]| v.iter().map(|m| m.seq).collect::<Vec<_>>();

        // 1. 잘 쓰면: 앞 대화+지금 대화가 한 파일에, 앞 대화 파일은 지워짐
        let (pet, cur) = fresh("ok");
        assert_eq!(archive_in(&pet, &cur, 5000), Ok(()));
        let saved: Vec<Msg> = serde_json::from_str(&fs::read_to_string(pet.join("지난 대화/5000.json")).unwrap()).unwrap();
        assert_eq!(seqs(&saved), vec![1, 2, 3, 4, 5], "앞 대화까지 모두");
        assert!(!pet.join(HISTORY_OLD).exists(), "쓴 것이 확인된 뒤 앞 대화 파일을 지움");
        // 같은 초에 또 옮겨도 앞 것을 덮지 않음
        assert_eq!(archive_in(&pet, &cur, 5000), Ok(()));
        assert!(pet.join("지난 대화/5000.json").exists() && pet.join("지난 대화/5000-2.json").exists());

        // 2. `지난 대화` 자리에 파일이 있으면: 못 씀 → Err, 앞 대화 파일 그대로
        let (pet, cur) = fresh("blocked");
        fs::write(pet.join("지난 대화"), b"x").unwrap();
        assert_eq!(archive_in(&pet, &cur, 5000), Err(ChatSaveFail::FileInPlace));
        assert!(pet.join(HISTORY_OLD).exists(), "못 썼으면 앞 대화 파일을 지우지 않음");

        // 3. 앞 대화 파일을 읽지 못하면(폴더가 파일 자리에) 그것만 빠진 채 옮기고 지우지 않음
        let (pet, cur) = fresh("unreadable");
        fs::remove_file(pet.join(HISTORY_OLD)).unwrap();
        fs::create_dir(pet.join(HISTORY_OLD)).unwrap();
        assert!(matches!(archive_in(&pet, &cur, 5000), Err(ChatSaveFail::Other(_))));
        assert!(!pet.join("지난 대화").exists(), "읽지 못했으면 지난 대화 파일도 만들지 않음");

        // 4. 쓸 권한이 없으면(맥·리눅스)
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let (pet, cur) = fresh("denied");
            fs::create_dir(pet.join("지난 대화")).unwrap();
            fs::set_permissions(pet.join("지난 대화"), fs::Permissions::from_mode(0o555)).unwrap();
            let r = archive_in(&pet, &cur, 5000);
            fs::set_permissions(pet.join("지난 대화"), fs::Permissions::from_mode(0o755)).unwrap();
            if fs::write(pet.join("지난 대화/x"), b"x").is_ok() && r.is_ok() {
                // 모든 권한을 가진 사용자(root)면 막을 수 없음 — 건너뜀
            } else {
                assert_eq!(r, Err(ChatSaveFail::Denied));
                assert!(pet.join(HISTORY_OLD).exists(), "권한이 없어 못 썼으면 앞 대화 파일 그대로");
            }
        }

        // 5. 디스크 참·권한 없음 등 운영체제 오류 → 까닭 분류
        use std::io::{Error, ErrorKind};
        assert_eq!(ChatSaveFail::of(&Error::from(ErrorKind::StorageFull)), ChatSaveFail::Full);
        assert_eq!(ChatSaveFail::of(&Error::from(ErrorKind::PermissionDenied)), ChatSaveFail::Denied);
        assert_eq!(ChatSaveFail::of(&Error::from(ErrorKind::AlreadyExists)), ChatSaveFail::FileInPlace);
        let _ = fs::remove_dir_all(&base);
    }

    /// 지금 대화 파일 비우기 — 쓸 수 있으면 [] 가 되고, 못 쓰면 Err
    #[test]
    fn clear_history_reports_failure() {
        let dir = std::env::temp_dir().join(format!("mypet-clear-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("history.json");
        fs::write(&file, b"[{\"role\":\"user\"}]").unwrap();
        assert_eq!(clear_in(&file), Ok(()));
        assert_eq!(fs::read_to_string(&file).unwrap(), "[]");
        fs::remove_file(&file).unwrap();
        fs::create_dir(&file).unwrap(); // 파일 자리에 폴더 → 바꿔 쓸 수 없음
        fs::write(file.join("x"), b"x").unwrap();
        assert!(clear_in(&file).is_err(), "못 비웠으면 Err");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn stamp_is_utc() {
        assert_eq!(stamp(0), "1970-01-01 00:00:00Z");
        assert_eq!(stamp(1_796_811_000), "2026-12-09 10:10:00Z");
    }

    #[test]
    fn settings_defaults_fill_missing() {
        let s: Settings = serde_json::from_str("{\"provider\":\"claude\",\"allow_bash\":true}").unwrap();
        assert!(s.autostart && s.wander && s.names && !s.fullscreen_show && !s.voice && s.voice_reply && s.social && s.care);
        assert!(!s.mouse_ignore && !s.chat_many);
        assert!(s.pets.is_empty());
    }

    #[test]
    fn temper_from_persona() {
        assert_eq!(temper_of("용감하고 씩씩한 강아지", "a"), "fight");
        assert_eq!(temper_of("울보 고양이, 눈물이 많아", "a"), "cry");
        assert_eq!(temper_of("소심하고 수줍은 성격", "a"), "hide");
        assert_eq!(temper_of("느긋한 판다", "a"), "flee");
        assert_eq!(temper_of("겁이 많지만 용감한", "a"), "fight"); // 앞 갈래가 먼저
        // 다른 낱말 속 줄기에 걸리지 않음 → 실마리 없음(id 로 고른 것과 같음)
        for p in ["즐겁게 일하는 비서", "제때 도착한 사나이", "단순한 걸 좋아함"] {
            assert_eq!(temper_of(p, "pet-9"), temper_of("", "pet-9"), "{p}");
        }
        // 실마리가 없으면 id 로 늘 같은 하나(기본 성격도 같음)
        let a = temper_of("", "pet-1");
        assert_eq!(a, temper_of(DEFAULT_PERSONA, "pet-1"));
        assert_eq!(a, temper_of("", "pet-1"));
        assert!(["flee", "cry", "fight", "hide"].contains(&a));
        let kinds: std::collections::HashSet<_> = (0..40).map(|i| temper_of("", &format!("p{i}"))).collect();
        assert_eq!(kinds.len(), 4); // 여러 펫이면 갈래가 섞임
    }

    #[test]
    fn pet_defaults() {
        let p = Pet::new("  ", "nyangky", "", "codex");
        assert_eq!(p.name, "냥키");
        assert_eq!(p.persona(), DEFAULT_PERSONA);
        assert_eq!(p.schedules[0].kind, "retro");
        let q = Pet::new("몽실이", "모름", "시크함", "claude");
        assert_eq!((q.name.as_str(), q.character()), ("몽실이", "rooki"));
        assert_ne!(p.id, q.id);
        assert!(new_id("s").starts_with('s'));
    }
}
