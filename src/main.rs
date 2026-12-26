//! 아이콘펫(속 이름 mypet) — 바탕화면에 사는 펫. 사람이 구독 중인 Claude·ChatGPT 를 붙여 일을 시킨다.
//!
//! - 창 둘: 펫 창과 대화창(연결 화면·대화). 둘 다 앱 안 주소(assets.rs)에서 화면과 그림을 받음.
//! - 펫 창은 화면 판(overlay.rs):
//!   모니터 하나의 작업 영역 전체를 덮는 투명 창. 캐릭터(루키·냥키·멍키·넣은 펫)가 그 안을 저마다 돌아다님.
//!   빈 곳 클릭은 아래 프로그램으로(맥: 마우스 통과를 켰다 끔, 윈도우: 창 모양). 판을 못 깔면 작은 창(펫 하나, 끌어서 옮김).
//! - 펫 하나 = AI 세션 하나. 펫마다 이름·성격·캐릭터·
//!   AI·모델·대화·기억·예약·회고가 따로(pets.rs). 펫을 누르면 그 펫의 대화창을 열고 닫는다. 오른쪽 클릭은 트레이와 같은 메뉴.
//! - 말을 보내면 agent.rs 가 사람이 깐 Claude Code·Codex 를 평소 세션처럼(그 사람의 연결·도구 그대로, 제한 없이) 실행하고,
//!   받은 답을 두 창에 흘려 보낸다. 펫마다 따로 돌아 여럿이 함께 일할 수 있다.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(any(windows, test))]
mod acl;
mod agent;
mod assets;
mod bridge;
mod studio;
mod config;
mod connector;
mod geom;
mod lang;
mod home;
mod imagetool;
mod install;
mod make;
mod media;
mod official;
mod overlay;
mod pack;
mod pets;
mod order;
#[cfg(test)]
mod oddtext;
mod ours;
mod remind;
mod sign;
#[cfg(target_os = "macos")]
mod settle;
mod platform;
mod quick;
mod site;
mod store;
mod tray;
mod update;
mod tts;
mod voice;
#[cfg(all(windows, wv2_static))]
mod wv2loader;

use agent::{Event as AgentEvent, Provider, Status};
use config::{CHARACTERS, Msg, Pet, Settings, log, now_secs};
use geom::Rect;
use serde_json::{Value, json};

/// 공방이 방금 다시 넣었는데 그림이 예전과 같았던 캐릭터
static STUDIO_SAME: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::{Duration, Instant};
use tao::dpi::LogicalSize;
use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy, EventLoopWindowTarget};
use tao::window::{Window, WindowBuilder};
use tray_icon::menu::MenuEvent;
use tray_icon::{TrayIcon, TrayIconBuilder};
use wry::http::{Request, Response, header::{CONTENT_SECURITY_POLICY, CONTENT_TYPE}};
use wry::{NewWindowResponse, WebContext, WebView, WebViewBuilder};

const VERSION: &str = env!("CARGO_PKG_VERSION");
/// 작은 창(판을 못 깔았을 때) 펫만 있을 때 크기(CSS px) — 말풍선이 생기면 페이지가 더 큰 크기를 알려 줌
const PET_CSS: (f64, f64) = (112.0, 124.0);
/// 대화창 처음 크기(CSS px) — 왼쪽 펫 목록 + 대화
const MAIN_CSS: (f64, f64) = (760.0, 600.0);
const FRAME: Duration = Duration::from_millis(16);
/// 로그인 단추를 누른 뒤 상태를 다시 읽는 간격과 기다릴 끝
const WATCH_EVERY: Duration = Duration::from_secs(3);
const WATCH_FOR: Duration = Duration::from_secs(300);
/// 화면 판(맥): 마우스가 칸 가까이면 40ms, 멀면 120ms, 칸이 없으면 1초마다 봄
const POLL_NEAR: Duration = Duration::from_millis(40);
const POLL_FAR: Duration = Duration::from_millis(120);
const POLL_IDLE: Duration = Duration::from_secs(1);
/// 놀이(펫이 마우스를 쫓음): 바닥 띠 안에선 자주, 밖에선 드물게 마우스 자리를 봄
const MOUSE_NEAR: Duration = Duration::from_millis(150);
const MOUSE_FAR: Duration = Duration::from_millis(500);
const MOUSE_OFF: Duration = Duration::from_secs(3);
/// 다른 프로그램 창·바탕화면 아이콘을 볼 사이
const WORLD_EVERY: Duration = Duration::from_millis(1000);
/// 타이핑: 키를 볼 사이 · 마지막 키부터 '치는 중'(후다닥 비킴) · 그 자리를 피해 두는 시간
const TYPING_EVERY: Duration = Duration::from_millis(300);
const TYPING_HOT: Duration = Duration::from_millis(1600);
const TYPING_KEEP: Duration = Duration::from_secs(10);
/// 대화창 여럿 동시에 — 대화창 말고 더 띄우는 창 수(넘으면 가장 오래된 것을 닫음)
const SIDE_MAX: usize = 3;
/// 작업 영역이 바뀌었는지(작업 표시줄·Dock 옮김·해상도·모니터 뺌) 보는 간격
const CHECK_EVERY: Duration = Duration::from_secs(3);
/// 전체 화면 프로그램(게임·영상) 살피기
const FULLSCREEN_EVERY: Duration = Duration::from_secs(2);
/// 사람이 컴퓨터 앞에 있는지(마지막 키보드·마우스부터 지난 시간) 펫 화면에 알리는 사이
const PRESENCE_EVERY: Duration = Duration::from_secs(30);
/// 이만큼 키보드·마우스가 없으면 쉰 것으로 봄 → 이어 일한 시간을 새로 셈
const BREAK_IDLE: f64 = 300.0;
/// 예약 때를 보는 간격
const SCHEDULE_EVERY: Duration = Duration::from_secs(20);
/// 이름만 불렸을 때("루키야") 다음 말을 그 펫이 기다리는 시간
const VOICE_WAIT: Duration = Duration::from_secs(8);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Pet,
    Main,
    /// 대화창 여럿 동시에 — 펫 하나만 보는 대화창(창 번호)
    Side(tao::window::WindowId),
}

#[derive(Debug)]
pub enum UserEvent {
    Ipc { from: View, body: String },
    Menu(MenuEvent),
    Status(Status),
    Agent { pet: String, job: u64, ev: AgentEvent },
    /// 모델 목록을 받아 옴(AI 마다)
    Models { provider: Provider, list: Result<agent::ModelList, String> },
    /// 두 번째로 켰을 때(이미 떠 있는 펫이 받음) — 펫을 보이고 대화창을 엶
    Show,
    /// 새 판이 켜져 이어받음 — 저장하고 끝냄
    Quit,
    /// 새 판 확인·받기 끝(다른 실에서)
    Update(Result<Option<update::Found>, update::Fail>),
    /// 페이지 안 링크 — 기본 브라우저로
    Nav(String),
    /// 말로 부르기(듣는 실에서)
    Voice(voice::Event),
    /// 새 목소리: None 받기 상태가 바뀜 · Some(까닭) 들어 보기 실패
    Tts(Option<String>),
    /// 펫 묶음 넣기 끝(다른 실에서): (번호, 이름) 또는 까닭
    Pack(Result<(String, String), String>),
    /// 기본 펫 받기(official.rs, 다른 실에서): 물어볼 차례·진행·펫에 동작이 더해짐
    Official(official::Ev),
    /// 사진으로 펫 만들기 진행·끝(make.rs, 다른 실에서)
    Make(make::Ev),
    /// 펫 만들기 창에서 바로 넣은 캐릭터(studio.rs) — (번호, 이름, 공방에 보일 한 줄을 돌려줄 곳)
    Studio(String, String, std::sync::mpsc::Sender<String>),
    /// 펫 만들기 창에서 넣은 캐릭터 지우기(studio.rs) — (번호, 결과를 돌려줄 곳)
    StudioRemove(String, std::sync::mpsc::Sender<Result<String, String>>),
    /// 펫 AI 가 다른 펫을 부름(bridge.rs)
    Bridge(bridge::Req),
    /// 웹사이트 바로가기의 사이트 아이콘을 받아 옴(다른 실에서) — 주소
    SiteIcon(String),
    /// 다른 실에서 대화창에 한 줄 알림
    Toast(String),
    /// 다른 실에서 끝난 일의 답을 펫 화면에(바탕화면 아이콘 휴지통)
    ToPet(Value),
    /// 다른 실에서 끝난 일의 답을 대화창에(바로 열기)
    ToMain(Value),
    /// 바로 열기: 바탕화면 항목을 다 읽음(다른 실에서)
    Quick(Vec<quick::Item>),
    /// 윈도우: 펫 화면 웹뷰2 의 프로세스가 죽음(종류 번호 — COREWEBVIEW2_PROCESS_FAILED_KIND)
    WebFailed(i32),
}

/// 작은 창 펫 끌기 — 마우스 단추가 눌린 동안만 16ms 마다 따라감(OS 마우스 자리를 직접 읽음)
struct Track {
    start_mouse: (f64, f64),
    start: Rect,
    moved: bool,
}

/// 화면 판(overlay.rs) — 덮은 작업 영역·페이지가 알려 준 칸·지금 마우스를 받는지
struct Board {
    work: Rect,
    hits: Vec<overlay::Hit>,
    hits_at: Instant,
    capture: bool,
    poll_at: Instant,
    check_at: Instant,
    /// 빈 곳 클릭이 아래 프로그램으로 가지 않은 횟수(윈도우 — 두 번 이어지면 판을 걷음)
    strikes: u8,
    checks: u32,
    /// 윈도우 창 모양 칸(CSS px) — 스스로 점검할 때 이 안은 피함
    shape: Vec<Rect>,
    /// 놀이: 다음에 마우스를 볼 때 · 마지막으로 보낸 자리(바닥 띠 안, CSS px)
    mouse_at: Instant,
    mouse_last: Option<(i32, i32)>,
    /// 다른 프로그램 창·바탕화면 아이콘: 다음에 볼 때 · 마지막으로 보낸 것(같으면 안 보냄)
    world_at: Instant,
    world_last: String,
    /// 타이핑 자리: 다음에 볼 때 · 마지막으로 보낸 것
    typing_at: Instant,
    typing_last: String,
}

/// 펫 하나만 보는 대화창(대화창 여럿 동시에)
struct Side {
    pet: String,
    win: Window,
    view: WebView,
    ready: bool,
    focused: bool,
    blur_at: Option<Instant>,
    /// 입력 칸 자리(페이지 CSS px) — 펫이 가리지 않게
    composer: Option<Rect>,
}

struct Run {
    id: u64,
    provider: Provider,
    job: agent::Job,
    /// 이 일의 답이 들어갈 대화 기록 자리(그 펫 기록 안)
    idx: usize,
    tag: String,
    retro: bool,
    /// 모델을 이 계정으로 못 쓸 때 다른 모델로 다시 하려고 남겨 둠
    again: Again,
    /// 다시 해서 바꾼 모델(되면 펫에 기억)
    switched: Option<String>,
    /// 한 일(도구)이 왔음 — 다음에 오는 글부터가 새 답(앞 글은 일하는 동안 한 말 → ctx)
    after_step: bool,
}

/// 이름이 불려 다음 말을 듣는 펫 — 말풍선에 듣는 표시
struct Listen {
    pet: String,
    until: Instant,
    /// 지금 말소리가 들어오는 중(끝날 때까지 기다림)
    hearing: bool,
}

/// 다른 펫 부르기 결과 — 바로 답하거나, 그 펫(AI)이 대답을 마치면
enum Called {
    Now(Result<String, String>),
    Later(String),
}

#[derive(Clone)]
struct Again {
    prompt: String,
    system: String,
    session: Option<String>,
    cwd: std::path::PathBuf,
    add_dirs: Vec<std::path::PathBuf>,
    /// 써 본 모델(기본 모델 포함)
    tried: Vec<String>,
    /// 펫이 고른 노력(다른 모델로 다시 할 때 그 모델이 고를 수 있으면 그대로)
    effort: Option<String>,
    /// 펫끼리 부르기 도구 서버
    mcp: Option<(std::path::PathBuf, Vec<String>)>,
}

/// 펫에게 시키는 일 — 사람이 보낸 말, 예약, 회고
#[derive(Debug, Clone)]
enum Ask {
    Chat(String),
    Schedule { title: String, prompt: String },
    Retro,
    /// 다른 펫(AI)이 보낸 말(bridge.rs) — 그 펫 이름·말
    Pet { from: String, text: String },
}

impl Ask {
    fn tag(&self) -> String {
        match self {
            Ask::Chat(_) => String::new(),
            Ask::Schedule { title, .. } => format!("예약 · {title}"),
            Ask::Retro => "회고".into(),
            Ask::Pet { from, .. } => format!("{}{} 보냄", from, if has_batchim(from) { "이" } else { "가" }),
        }
    }

    /// 대화창에 사람 말로 보일 글
    fn shown(&self) -> String {
        match self {
            Ask::Chat(t) | Ask::Pet { text: t, .. } => t.clone(),
            Ask::Schedule { prompt, .. } => prompt.clone(),
            Ask::Retro => "오늘 나눈 이야기 돌아보고 기억 정리해 줘".into(),
        }
    }
}

struct App {
    proxy: EventLoopProxy<UserEvent>,
    settings: Settings,
    /// 펫마다 대화 기록
    histories: HashMap<String, Vec<Msg>>,
    statuses: BTreeMap<&'static str, Status>,
    checking: HashSet<&'static str>,
    last_check: Option<Instant>,
    /// 로그인 단추를 누른 뒤 한동안 상태를 자주 다시 읽음
    watch_until: Option<Instant>,
    /// 다음 새 판 확인 때(스스로 바꾸기를 쓰는 실행에서만)
    update_at: Option<Instant>,
    updating: bool,
    /// 받아 둔 새 판 — 펫이 모두 쉬면 바꿈
    update_ready: Option<update::Found>,
    /// 사람이 [지금 업데이트]를 누름 → 확인 결과를 알리고, 받으면 곧장 바꿈 / 지금 확인이 6시간 기다림 없이 도는 중
    update_asked: bool,
    update_forced: bool,
    /// 앱 설정 업데이트 줄(code: idle·checking·latest·waiting·applying·error·off, 글)
    update_note: (&'static str, String),
    /// 펫 창 모니터에 전체 화면 프로그램이 떠 있음 / 그래서 숨김
    fs_covered: bool,
    fs_hidden: bool,
    fs_at: Instant,
    /// 다음 자리 살핌(키보드·마우스) · 쉬지 않고 이어 일하기 시작한 때
    presence_at: Instant,
    active_since: Option<Instant>,
    /// 설정을 조금 뒤 한 번 저장(창 크기처럼 잇따라 바뀌는 것)
    settings_save_at: Option<Instant>,
    next_watch: Option<Instant>,
    /// 지켜보는 AI(그 AI 가 로그인되면 그만)
    watch_for: Option<Provider>,
    /// [연결]을 눌렀는데 로그인이 아직이던 AI — 로그인이 끝나면 "연결했어요" 한 줄
    connecting: Option<Provider>,
    /// 켜자마자 [연결]을 눌러 아직 확인 전이던 AI — 확인이 끝나면 로그인돼 있으면 알림만, 아니면 그때 로그인 창
    connect_wait: Option<Provider>,
    /// AI 마다 받아 온 모델 목록
    models: BTreeMap<&'static str, agent::ModelList>,
    models_loading: HashSet<&'static str>,
    /// 이번에 켠 뒤 새로 받은 모델 목록(받아 둔 것만 있으면 대화창을 열 때 한 번 새로)
    models_fresh: HashSet<&'static str>,
    /// 이 계정으로 못 쓴다고 나온 모델(이번에 켠 동안)
    bad_models: HashSet<String>,
    _web_ctx: WebContext,
    pet_win: Window,
    pet_view: WebView,
    main_win: Window,
    /// 대화창 웹뷰 — 열 때 만들고 닫으면 없앰(숨긴 채 쥐고 있으면 메모리 약 25MB)
    main_view: Option<WebView>,
    /// 대화창을 만든 때(준비될 때까지 걸린 시간을 기록에)
    main_made_at: Option<Instant>,
    /// 대화창을 열며 보일 화면(만드는 중이면 준비됐을 때 보임)
    main_want: Option<String>,
    /// 대화창이 맡겨 둔 것(쓰던 글·안 읽음·보던 화면·스크롤 자리) — 다시 만들 때 돌려줌
    main_keep: Value,
    /// 닫은 대화창 웹뷰를 없앨 때(페이지가 저장 전 고침을 마저 보내도록 잠깐 둠)
    main_drop_at: Option<Instant>,
    pet_ready: bool,
    main_ready: bool,
    main_focused: bool,
    main_blur_at: Option<Instant>,
    /// 작은 창 크기(CSS px)
    pet_css: (f64, f64),
    /// 화면 판(없으면 작은 창)
    board: Option<Board>,
    /// 마지막으로 누른 펫 자리(화면 단위) — 대화창을 그 옆에
    pet_anchor: Option<Rect>,
    tray: Option<TrayIcon>,
    menu: tray::TrayMenu,
    track: Option<Track>,
    /// 펫마다 하고 있는 일(여럿이 함께 일함)
    runs: HashMap<String, Run>,
    /// 펫이 일하는 중에 돌 차례가 된 예약·회고(끝나면 이어서)
    queue: Vec<(String, Ask)>,
    next_job: u64,
    /// 저장할 대화 기록(펫)
    dirty: HashSet<String>,
    save_at: Option<Instant>,
    schedule_at: Instant,
    /// 말로 맡긴 알림을 볼 때(remind.rs — 다음 알림 때까지, 길어도 20초)
    remind_at: Instant,
    /// 사진으로 펫 만들기 — 하는 중인 일 · 고른 사진 · 마지막 작업 폴더(다시 만들기) · 화면에 보낸 진행(대화창을 다시 열면 그대로 보임) · 새 펫 성격
    make_job: Option<make::Handle>,
    make_photo: Option<std::path::PathBuf>,
    make_dir: Option<std::path::PathBuf>,
    make_log: Vec<Value>,
    make_persona: String,
    quit: bool,
    /// 끝내기 정리를 했음(끝나는 사이 들어온 일로 다시 하지 않게)
    shut: bool,
    /// 말로 부르기 — 듣는 실(켰을 때만)과 그 상태
    voice: Option<voice::Voice>,
    voice_state: voice::State,
    /// 이름만 불린 펫 — 듣는 표시가 있는 동안 다음 말을 그 펫에게
    voice_wait: Option<Listen>,
    /// 다른 펫 AI 가 말을 보내 대답을 기다리는 것(대답할 펫 → 돌려줄 곳)
    pet_calls: HashMap<String, std::sync::mpsc::Sender<Result<String, String>>>,
    /// 말로 시킨 일(끝나면 대답을 소리로)
    voice_runs: HashSet<String>,
    /// 소리로 대답 못 하는 까닭을 이번에 한 번 알림
    voice_told: bool,
    /// 목소리를 다 받으면 들려줄 것(펫, 목소리)
    tts_try: Option<(String, String)>,
    /// 아이콘 펫 그림 주소(mypet://…/icons/<펫>.png?v=…) — 펫 폴더 icon.png
    icons: HashMap<String, String>,
    /// 이번에 켜진 동안 사이트 아이콘 받기를 해 본 주소(같은 주소를 되풀이해 받지 않음)
    site_tried: std::collections::HashSet<String>,
    /// 이번에 켜진 동안 고르기 창·주소 칸에서 고른 것 — 아이콘 펫이 열 것으로는 여기 있는 것만 받음(pet_save)
    picked: HashSet<String>,
    /// 바로 열기(quick.rs): 마지막으로 읽은 바탕화면 항목(그림 없이 — 열 때 이 목록에 있는 것만) · 읽는 중 · 자주 연 기록
    quick: Vec<quick::Item>,
    quick_busy: bool,
    quick_counts: Option<quick::Counts>,
    /// 오른쪽 클릭한 펫(메뉴의 [○○ 설정…]이 열 펫)
    menu_pet: Option<String>,
    /// 펫 하나만 보는 대화창들 · 새로 띄울 펫(창은 이벤트 루프에서 만듦)
    sides: Vec<Side>,
    side_want: Option<String>,
    /// 펫 만들기 창 — 띄울 차례·띄운 창(닫으면 숨기기만: 만드는 중인 일이 이어지게. 하던 일이 없으면 페이지가 알려 내려놓음)
    studio_want: bool,
    studio: Option<(Window, WebView)>,
    /// 기본 펫 업데이트를 시작할까요? 작은 창(official.rs) — 받을 양 MB 를 띄울 차례 · 떠 있는 창
    ask_want: Option<u64>,
    ask: Option<(Window, WebView)>,
    /// 묻기 창이 떠 있는 동안 지우기 창이 떴는지 다음에 볼 때(윈도우)
    ask_look: Instant,
    /// 대화창 입력 칸 자리(페이지 CSS px)
    main_composer: Option<Rect>,
    /// 타이핑: 키를 본 때(두 번 이어지면 치는 중) · 치는 중으로 본 마지막 때 · 우리 대화창에서 친 때 · 다른 앱에서 치던 자리(화면 단위)와 그때
    key_prev: Option<Instant>,
    typing_last: Option<Instant>,
    chat_key_at: Option<Instant>,
    typing_zone: Option<(Rect, Instant)>,
    /// 맨 앞 다른 프로그램 창(화면 단위, world_feed 가 1초마다)
    front_win: Option<Rect>,
    #[cfg(target_os = "macos")]
    _edit_menu: Option<tray_icon::menu::Menu>,
}

fn main() {
    std::panic::set_hook(Box::new(|info| log(format!("멈춤(panic): {info}"))));
    // 펫끼리 부르기 도구 서버(bridge.rs) — 펫 AI(Claude Code·Codex)가 한 번 일하는 동안 띄움, 창·트레이 없이 표준 입출력만
    if std::env::args().nth(1).as_deref() == Some(bridge::MCP_ARG) {
        bridge::mcp_main();
    }
    // 연결 점검(시험·지원용) — 창 없이 AI 찾기 결과를 파일로 적고 끝남: mypet --ai-check <파일>
    // 맥 알림 시험(창·펫 없이): `--notify-test [몇 초 뒤]` — 보낸 이가 아이콘펫으로 뜨는지 확인용
    #[cfg(target_os = "macos")]
    if std::env::args().nth(1).as_deref() == Some("--notify-test") {
        let wait: u64 = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(0);
        std::thread::sleep(std::time::Duration::from_secs(wait));
        platform::notify("아이콘펫 · 알림 시험", "보낸 이가 아이콘펫으로 보이면 됩니다", true);
        std::thread::sleep(std::time::Duration::from_secs(8));
        return;
    }
    if std::env::args().nth(1).as_deref() == Some("--ai-check") {
        let out = std::env::args().nth(2).unwrap_or_else(|| "ai-check.json".into());
        agent::set_connected(Settings::load().ai_on.as_deref().unwrap_or(&[])); // 앱과 같은 연결 상태로 적음(안 넣으면 모두 '연결됨'으로 나왔음)
        let list: Vec<Value> = Provider::ALL.iter().map(|&p| json!(agent::check(p))).collect();
        let v = json!({ "path": agent::child_path(), "statuses": list });
        let _ = std::fs::write(&out, serde_json::to_vec_pretty(&v).unwrap_or_default());
        std::process::exit(0);
    }
    // 공방 '내 펫' 점검(시험·지원용) — 창 없이 이 PC 의 앱 폴더에서 공방이 읽을 펫·동작 목록을 파일로 적고 끝남: mypet --studio-pets <파일>
    if std::env::args().nth(1).as_deref() == Some("--studio-pets") {
        let out = std::env::args().nth(2).unwrap_or_else(|| "studio-pets.json".into());
        let v = json!({ "data_dir": config::data_dir(), "pets": media::local_pets() });
        let _ = std::fs::write(&out, serde_json::to_vec_pretty(&v).unwrap_or_default());
        std::process::exit(0);
    }
    // 목소리 일꾼(tts.rs) — 창·트레이 없이 목소리만 만들고 끝남
    if std::env::args().nth(1).as_deref() == Some(tts::WORKER_ARG) {
        platform::be_gentle();
        tts::worker_main();
    }
    // 지우기(설정 › 설치된 앱 [제거] → IconPet.exe --uninstall · 설치 폴더의 Uninstall IconPet.exe · 시작 메뉴 "아이콘펫 제거")
    #[cfg(windows)]
    if install::is_uninstall_run() {
        install::uninstall();
    }
    // 아이콘펫 폴더 정하기·예전 자리(AppData·Application Support)에서 옮기기 — 잠금보다 먼저(잠금 파일도 그 폴더 안)
    config::SETTING_UP.store(true, std::sync::atomic::Ordering::SeqCst);
    // 내려받은 자리에서 바로 열렸으면 응용 프로그램으로 옮겨 거기서 켬
    #[cfg(target_os = "macos")]
    if settle::at_start() {
        return;
    }
    #[cfg(windows)]
    let next = install::setup();
    #[cfg(not(windows))]
    {
        home::setup_mac();
        home::close_to_others(&[home::pets_home()]);
    }
    config::setup_done();
    #[cfg(windows)]
    if next == install::Next::Exit {
        return;
    }
    // 폴더 점검(시험·지원용) — 창 없이 아이콘펫 폴더·펫 자료 자리·펫과 캐릭터 폴더를 파일로 적고 끝남: mypet --home-check <파일>
    if std::env::args().nth(1).as_deref() == Some("--home-check") {
        let out = std::env::args().nth(2).unwrap_or_else(|| "home-check.json".into());
        let s = Settings::load();
        let pets: Vec<Value> = s.pets.iter().map(|p| json!({ "id": p.id, "name": p.name, "dir": config::pet_dir(&p.id) })).collect();
        let chars: Vec<Value> = pack::list().iter().map(|c| json!({ "id": c.id, "name": c.name, "dir": c.dir })).collect();
        let moved = std::fs::read(config::data_dir().join(home::MOVED_FILE)).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok());
        let v = json!({ "root": home::root(), "data_dir": config::data_dir(), "pets_home": home::pets_home(), "pets": pets, "characters": chars, "moved": moved, "legacy": home::legacy_dir().filter(|d| d.exists()) });
        let _ = std::fs::write(&out, serde_json::to_vec_pretty(&v).unwrap_or_default());
        std::process::exit(0);
    }
    // 웹뷰가 죽어 스스로 다시 켠 것(on_web_failed) — 앞 판이 끝나 자리를 비울 때까지 잠깐 기다림
    let mut held = None;
    if std::env::var_os("MYPET_RELAUNCH").is_some() {
        for _ in 0..50 {
            held = platform::single_instance();
            if held.is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }
    let Some(_lock) = held.or_else(platform::single_instance).or_else(take_over) else {
        return;
    };
    pets_move_now();
    #[cfg(windows)]
    acl::secure_pets(&home::pets_home());
    log(format!(
        "{} {VERSION} 켜짐 ({}) 실행 파일 {} · 데이터 {} · {}",
        config::APP_NAME,
        platform::OS,
        std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default(),
        config::data_dir().display(),
        update::BUILD_KIND
    ));
    #[cfg(target_os = "macos")]
    if let Some(from) = std::env::var_os(settle::FROM_ENV) {
        log(format!("응용 프로그램에서 다시 켬 — 처음 연 자리 {}", from.to_string_lossy()));
    }
    platform::be_gentle();

    #[allow(unused_mut)]
    let mut event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    #[cfg(target_os = "macos")]
    {
        // Dock 에 아이콘 없이 메뉴 막대에만
        use tao::platform::macos::{ActivationPolicy, EventLoopExtMacOS};
        event_loop.set_activation_policy(ActivationPolicy::Accessory);
    }
    let proxy = event_loop.create_proxy();
    {
        // 메뉴 처리기는 다른 실에서도 불릴 수 있어(Send+Sync) 잠금으로 감쌈
        let p = std::sync::Mutex::new(proxy.clone());
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
            if let Ok(p) = p.lock() {
                let _ = p.send_event(UserEvent::Menu(e));
            }
        })));
    }
    {
        let p = std::sync::Mutex::new(proxy.clone());
        let q = std::sync::Mutex::new(proxy.clone());
        platform::listen_for_show(
            move || {
                if let Ok(p) = p.lock() {
                    let _ = p.send_event(UserEvent::Show);
                }
            },
            move || {
                if let Ok(q) = q.lock() {
                    let _ = q.send_event(UserEvent::Quit);
                }
            },
        );
    }

    let mut app = App::new(&event_loop, proxy);
    config::write_notices();
    event_loop.run(move |event, _target, control_flow| {
        match event {
            Event::NewEvents(StartCause::Init) => app.start(),
            Event::UserEvent(ev) => app.on_user_event(ev),
            Event::WindowEvent { window_id, event, .. } => app.on_window_event(window_id, event),
            // 맥: 앱을 다시 열면(Finder·Launchpad) 펫과 대화창을 보이게
            Event::Reopen { .. } => app.show_again(),
            _ => {}
        }
        app.make_windows(_target);
        if app.quit {
            if !app.shut {
                app.shut = true;
                app.shutdown();
            }
            *control_flow = ControlFlow::Exit;
            return;
        }
        *control_flow = match app.tick() {
            Some(t) => ControlFlow::WaitUntil(t),
            None => ControlFlow::Wait,
        };
    });
}

impl App {
    /// 받아 둔 새 판으로 바꾸고 새 판을 켬(새 판이 이 펫을 끝내 달라고 함 → 저장하고 끝남)
    fn apply_update(&mut self) {
        let Some(f) = self.update_ready.take() else { return };
        let done = update::apply(&f);
        update::discard();
        match done {
            Ok(path) => match update::launch(&path) {
                Ok(()) => {
                    log(format!("새 판 {} 으로 바꿔 켬 → 이 펫은 끝냄", f.version));
                    self.quit = true;
                }
                Err(e) => {
                    log(format!("새 판 {} 을 넣었지만 켜지 못함(다음에 켤 때 새 판): {e}", f.version));
                    self.set_update_note("error", lang::tf("새 판 {v} 을 넣었어요 · 아이콘펫을 다시 켜면 새 판이에요", &[("v", &f.version)]));
                }
            },
            Err(e) => {
                log(format!("새 판 {} 으로 바꾸지 못함: {e}", f.version));
                self.set_update_note("error", lang::tf("새 판 {v} 으로 바꾸지 못했어요 · {e}", &[("v", &f.version), ("e", &e)]));
            }
        }
    }
}

/// 화면 판 창 자리 — 윈도우는 작업 영역보다 사방 12 화면 점 크게(그 띠에 창 쪽이 연한 줄을 그림 → 창 모양에서 빠지고,
/// 페이지는 그만큼 안쪽에 펫을 둠(pet.html lift)). 그래서 펫 발이 작업 표시줄 바로 위에 닿음.
fn board_frame(work: Rect) -> Rect {
    if cfg!(windows) {
        const EDGE: f64 = 12.0;
        Rect::new(work.x - EDGE, work.y - EDGE, work.w + EDGE * 2.0, work.h + EDGE * 2.0)
    } else {
        work
    }
}

/// 이미 펫이 떠 있음: 같은 판이거나 더 새 판이면 그 펫을 보이게 하고 끝(None).
/// 이 판이 더 새 판이면(받은 새 판을 켬) 옛 펫을 끝내고 이어받음 — 끝내 달라는 말을 못 알아듣는 0.2.0 이나 답이 없으면 그 프로그램을 끔.
/// 설정에서 고른 펫 자료 옮기기(다음에 켤 때 하기로 한 것) — 잠금 뒤, 펫 자료를 읽기 전에. 안 되면 예전 자리 그대로 두고 까닭을 설정에 적음
fn pets_move_now() {
    let mut s = Settings::load();
    let Some(to) = s.pets_move_to.take() else { return };
    match home::finish_pets_move(&to) {
        Ok(p) => {
            s.pets_home = (p != home::default_pets_home()).then_some(p);
            s.pets_move_err.clear();
        }
        Err(e) => s.pets_move_err = e,
    }
    s.save();
    pack::reload();
}

fn take_over() -> Option<std::fs::File> {
    let reply = platform::ask_running("version");
    let running = reply.as_deref().and_then(|r| r.strip_prefix("ok ")).map(|v| v.trim().to_owned());
    if running.as_deref().is_some_and(|v| !platform::newer(VERSION, v)) {
        let ok = platform::ask_running_show();
        log(if ok { "이미 켜져 있어 그 펫을 보이게 했습니다" } else { "이미 켜져 있는데 답이 없습니다" });
        return None;
    }
    log(format!("이미 켜진 펫({})보다 새 판({VERSION})이라 이어받습니다", running.as_deref().unwrap_or("옛 판·답 없음")));
    let wait_lock = |tries: u32| {
        for _ in 0..tries {
            std::thread::sleep(Duration::from_millis(200));
            if let Some(l) = platform::single_instance() {
                return Some(l);
            }
        }
        None
    };
    if running.is_some() && platform::ask_running("quit").is_some_and(|r| r.starts_with("ok")) {
        if let Some(l) = wait_lock(40) {
            return Some(l);
        }
    } else if let Some(l) = wait_lock(10) {
        return Some(l); // 막 끝나던 중이었음
    }
    let n = platform::kill_other_instances();
    log(format!("옛 펫 프로그램 {n}개를 끔"));
    let got = wait_lock(25);
    if got.is_none() {
        log("옛 펫을 끝내지 못해 이어받지 못했습니다");
        let _ = platform::ask_running_show();
    }
    got
}

/// 맥: 내려받은 자리에서 바로 열려 임시 자리에서 도는 중인가(settle.rs)
fn temp_place() -> bool {
    #[cfg(target_os = "macos")]
    return settle::temp();
    #[cfg(not(target_os = "macos"))]
    false
}

fn devtools() -> bool {
    cfg!(debug_assertions) || std::env::var("MYPET_DEVTOOLS").is_ok()
}

fn new_pet_window(target: &EventLoopWindowTarget<UserEvent>) -> Window {
    #[allow(unused_mut)]
    let mut b = WindowBuilder::new()
        .with_title(config::DISPLAY_NAME)
        .with_decorations(false)
        .with_transparent(true)
        .with_always_on_top(true)
        .with_visible_on_all_workspaces(true)
        .with_resizable(false)
        .with_minimizable(false)
        .with_maximizable(false)
        .with_closable(false)
        .with_focused(false)
        .with_visible(false)
        .with_inner_size(LogicalSize::new(PET_CSS.0, PET_CSS.1));
    #[cfg(target_os = "macos")]
    {
        use tao::platform::macos::WindowBuilderExtMacOS;
        b = b.with_has_shadow(false);
    }
    #[cfg(windows)]
    {
        use tao::platform::windows::WindowBuilderExtWindows;
        b = b.with_skip_taskbar(true).with_undecorated_shadow(false);
    }
    let w = b.build(target).expect("펫 창을 만들지 못했습니다");
    platform::make_overlay(&w);
    w
}

/// 창 아이콘(윈도우 제목 줄·작업 표시줄) = 앱 아이콘 작은 칸 — 펫 캐릭터와 상관없이 앱 아이콘
fn window_icon() -> Option<tao::window::Icon> {
    let (px, w, h) = tray::app_rgba(64)?;
    tao::window::Icon::from_rgba(px, w, h).ok()
}

fn new_main_window(target: &EventLoopWindowTarget<UserEvent>) -> Window {
    WindowBuilder::new()
        .with_title(config::DISPLAY_NAME)
        .with_window_icon(window_icon())
        .with_visible(false)
        .with_inner_size(LogicalSize::new(MAIN_CSS.0, MAIN_CSS.1))
        .with_min_inner_size(LogicalSize::new(560.0, 440.0))
        .build(target)
        .expect("대화창을 만들지 못했습니다")
}

/// 앱 안 주소의 파일(화면·그림·넣은 펫 그림)
fn own_file(path: &str) -> Response<Cow<'static, [u8]>> {
    // 아이콘 펫 그림: 펫 폴더 icon.png(펫 번호는 글자·숫자만)
    if let Some(id) = path.strip_prefix("/icons/").and_then(|r| r.strip_suffix(".png")) {
        let file = (!id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric())).then(|| config::pet_dir(id).join("icon.png"));
        return match file.and_then(|f| std::fs::read(f).ok()) {
            Some(b) => Response::builder()
                .header(CONTENT_TYPE, "image/png")
                .header("Cache-Control", "no-cache")
                .body(Cow::Owned(b))
                .unwrap_or_else(|_| Response::new(Cow::Borrowed(&b""[..]))),
            None => Response::builder().status(404).body(Cow::Borrowed(&b""[..])).unwrap_or_else(|_| Response::new(Cow::Borrowed(&b""[..]))),
        };
    }
    // 넣은 펫 묶음 그림: 데이터 폴더 characters/<번호>/(pack.rs — 번호·이름은 정해진 꼴만)
    if let Some((cid, name)) = path.strip_prefix("/characters/u").and_then(|r| r.split_once('/')) {
        return match pack::file(&format!("u{cid}"), name) {
            Some(b) => Response::builder()
                .header(CONTENT_TYPE, "image/png")
                .header("Cache-Control", "no-cache")
                .body(Cow::Owned(b))
                .unwrap_or_else(|_| Response::new(Cow::Borrowed(&b""[..]))),
            None => Response::builder().status(404).body(Cow::Borrowed(&b""[..])).unwrap_or_else(|_| Response::new(Cow::Borrowed(&b""[..]))),
        };
    }
    match assets::get(&path) {
        Some((body, mime)) => {
            let mut r = Response::builder()
                .header(CONTENT_TYPE, mime)
                .header("Cache-Control", if mime.starts_with("text/html") || path.ends_with("/i18n.js") { "no-store" } else { "no-cache" });
            if let Some(csp) = assets::csp(path) {
                r = r.header(CONTENT_SECURITY_POLICY, csp);
            }
            r.body(Cow::Borrowed(body)).unwrap_or_else(|_| Response::new(Cow::Borrowed(&b""[..])))
        }
        None => Response::builder().status(404).body(Cow::Borrowed(&b""[..])).unwrap_or_else(|_| Response::new(Cow::Borrowed(&b""[..]))),
    }
}

fn new_view(win: &Window, ctx: &mut WebContext, proxy: &EventLoopProxy<UserEvent>, from: View, page: &str) -> WebView {
    let (p1, p2, p3) = (proxy.clone(), proxy.clone(), proxy.clone());
    let transparent = from == View::Pet;
    #[allow(unused_mut)]
    let mut b = WebViewBuilder::new_with_web_context(ctx)
        // 화면과 그림은 실행 파일 안에서(assets.rs) — 바깥 주소 없음
        .with_asynchronous_custom_protocol("mypet".into(), |_id, req: Request<Vec<u8>>, resp: wry::RequestAsyncResponder| {
            let path = req.uri().path().to_owned();
            // 앱 안 펫 만들기 창이 묻는 것(media.rs) — 그 사람 AI 를 기다리는 동안 화면이 멈추지 않게 따로 실에서
            if path.starts_with("/media/") {
                let (method, query) = (req.method().as_str().to_owned(), req.uri().query().unwrap_or("").to_owned());
                let body = req.into_body();
                let _ = std::thread::Builder::new().name("studio-media".into()).spawn(move || {
                    let r = media::handle(&method, &path, &query, &body);
                    resp.respond(
                        Response::builder()
                            .status(r.status)
                            .header(CONTENT_TYPE, r.mime)
                            .header("Cache-Control", "no-store")
                            .body(r.body)
                            .unwrap_or_else(|_| Response::new(Vec::new())),
                    );
                });
                return;
            }
            resp.respond(own_file(&path));
        })
        .with_url(assets::page_url(page))
        .with_transparent(transparent)
        .with_ipc_handler(move |req: Request<String>| {
            // 앱 안 화면이 보낸 것만 들음
            if !assets::is_own_url(&req.uri().to_string()) {
                return;
            }
            let _ = p1.send_event(UserEvent::Ipc { from, body: req.into_body() });
        })
        // 페이지는 앱 안 주소만. http·https 링크는 기본 브라우저로, 그 밖은 막음
        .with_navigation_handler(move |url: String| {
            if assets::is_own_url(&url) || url.eq_ignore_ascii_case("about:blank") {
                return true;
            }
            let _ = p2.send_event(UserEvent::Nav(url));
            false
        })
        .with_new_window_req_handler(move |url, _features| {
            let _ = p3.send_event(UserEvent::Nav(url));
            NewWindowResponse::Deny
        })
        .with_accept_first_mouse(true)
        .with_hotkeys_zoom(false)
        .with_devtools(devtools());
    if transparent {
        b = b.with_background_color((0, 0, 0, 0)).with_focused(false);
    }
    #[cfg(windows)]
    {
        use wry::{ScrollBarStyle, WebViewBuilderExtWindows};
        b = b
            .with_browser_accelerator_keys(false)
            .with_default_context_menus(cfg!(debug_assertions))
            .with_scroll_bar_style(ScrollBarStyle::FluentOverlay);
    }
    b.build(win).expect("웹뷰를 만들지 못했습니다")
}

impl App {
    fn new(target: &EventLoopWindowTarget<UserEvent>, proxy: EventLoopProxy<UserEvent>) -> Self {
        let mut settings = Settings::load();
        agent::set_connected(settings.ai_on.as_deref().unwrap_or(&[])); // 사람이 [연결]한 AI 만 씀
        lang::set_choice(&settings.lang); // 빈 값 = 운영체제 언어 따라가기(듣기·말하기 말)
        // 다시 켰으면 늘 보이게(숨긴 채 꺼졌어도)
        settings.pet_hidden = false;
        let histories: HashMap<String, Vec<Msg>> = settings.pets.iter().map(|p| (p.id.clone(), config::load_history(&p.id))).collect();
        let mut web_ctx = WebContext::new(Some(config::data_dir().join("webview")));
        let pet_win = new_pet_window(target);
        let pet_view = new_view(&pet_win, &mut web_ctx, &proxy, View::Pet, "pet.html");
        #[cfg(windows)]
        {
            let p = proxy.clone();
            platform::watch_webview(&pet_view, move |kind| {
                let _ = p.send_event(UserEvent::WebFailed(kind));
            });
        }
        let main_win = new_main_window(target);
        let menu = tray::TrayMenu::new(false, settings.autostart && !temp_place(), settings.wander, settings.names, settings.fullscreen_show, settings.pet_size, settings.voice, settings.mouse_ignore);
        Self {
            proxy,
            settings,
            histories,
            statuses: BTreeMap::new(),
            checking: HashSet::new(),
            last_check: None,
            watch_until: None,
            update_at: update::enabled().then(|| Instant::now() + update::FIRST_CHECK),
            updating: false,
            update_ready: None,
            update_asked: false,
            update_forced: false,
            update_note: ("idle", String::new()),
            fs_covered: false,
            settings_save_at: None,
            fs_hidden: false,
            fs_at: Instant::now() + Duration::from_secs(2),
            presence_at: Instant::now() + Duration::from_secs(10),
            active_since: None,
            next_watch: None,
            watch_for: None,
            connecting: None,
            connect_wait: None,
            models: agent::cached_models().into_iter().map(|(p, l)| (p.id(), l)).collect(),
            models_loading: HashSet::new(),
            models_fresh: HashSet::new(),
            bad_models: HashSet::new(),
            _web_ctx: web_ctx,
            pet_win,
            pet_view,
            main_win,
            main_view: None,
            main_made_at: None,
            main_want: None,
            main_keep: Value::Null,
            main_drop_at: None,
            pet_ready: false,
            main_ready: false,
            main_focused: false,
            main_blur_at: None,
            pet_css: PET_CSS,
            board: None,
            pet_anchor: None,
            tray: None,
            menu,
            track: None,
            runs: HashMap::new(),
            queue: Vec::new(),
            next_job: 1,
            dirty: HashSet::new(),
            save_at: None,
            schedule_at: Instant::now() + Duration::from_secs(5),
            remind_at: Instant::now() + Duration::from_secs(3), // 켜자마자: 꺼진 사이 지난 알림을 한 번 울림
            make_job: None,
            make_photo: None,
            make_dir: None,
            make_log: Vec::new(),
            make_persona: String::new(),
            quit: false,
            shut: false,
            voice: None,
            voice_state: voice::State::Off,
            voice_wait: None,
            pet_calls: HashMap::new(),
            voice_runs: HashSet::new(),
            voice_told: false,
            tts_try: None,
            icons: HashMap::new(),
            site_tried: std::collections::HashSet::new(),
            picked: HashSet::new(),
            quick: Vec::new(),
            quick_busy: false,
            quick_counts: None,
            menu_pet: None,
            sides: Vec::new(),
            side_want: None,
            studio_want: false,
            studio: None,
            ask_want: None,
            ask: None,
            ask_look: Instant::now(),
            main_composer: None,
            key_prev: None,
            typing_last: None,
            chat_key_at: None,
            typing_zone: None,
            front_win: None,
            #[cfg(target_os = "macos")]
            _edit_menu: None,
        }
    }

    /// 이벤트 루프가 돈 뒤(맥 메뉴 막대 아이콘은 이때 만들어야 함)
    fn start(&mut self) {
        if update::enabled() {
            update::cleanup();
        }
        // 공식 펫(복댕이·루키·냥키·멍키)은 이름마다 하나 — 예전 판(0.9.79~0.9.80)이 기본 펫 자리에 넣은 것이 새 것과 겹치면 지우고,
        // 그것·앱 안 예전 그림을 쓰던 펫은 받은 공식 펫으로 — 옛 그림이 남지 않게
        let replaced = official::tidy();
        if self.adopt_official(&replaced) {
            log("펫 그림을 받은 공식 펫으로 옮김");
        }
        // 컴퓨터에 깔린 한국어 목소리 목록(윈도우 PowerShell 은 1초쯤) — 따로 읽고, 다 읽으면 설정 화면에 다시 보냄
        {
            let p = self.proxy.clone();
            let _ = std::thread::Builder::new().name("sys-voices".into()).spawn(move || {
                voice::system_voices(&lang::voice());
                let _ = p.send_event(UserEvent::Tts(None));
            });
        }
        // 펫끼리 부르기(bridge.rs) — 펫 AI 가 다른 펫을 부르는 곳
        let px = std::sync::Mutex::new(self.proxy.clone());
        bridge::start(&config::data_dir(), move |r| {
            if let Ok(p) = px.lock() {
                let _ = p.send_event(UserEvent::Bridge(r));
            }
        });
        // 펫 만들기 창 → 바로 넣기(studio.rs) — 공방 페이지가 이 컴퓨터로 보낸 묶음을 받음
        let px = std::sync::Mutex::new(self.proxy.clone());
        let px2 = std::sync::Mutex::new(self.proxy.clone());
        let hooks = studio::Hooks {
            // 공방은 열 때마다 묶음을 다시 보냄 — 그림이 예전과 같으면 "새 모습" 인사를 하지 않게 표시
            import: Box::new(|f: &std::path::Path, prev: Option<&str>, base: Option<&str>| {
                let before: Vec<(String, String)> = pack::list().into_iter().filter_map(|c| pack::art_digest(&c.id).map(|d| (c.id, d))).collect();
                pack::import_as(f, prev, base).map(|(c, n)| {
                    let same = pack::art_digest(&c.id).is_some_and(|d| before.iter().any(|(id, b)| *id == c.id && *b == d));
                    if let Ok(mut s) = STUDIO_SAME.lock() {
                        s.retain(|x| *x != c.id);
                        if same {
                            s.push(c.id.clone());
                        }
                    }
                    (c.id, c.name, n)
                })
            }),
            done: Box::new(move |id: &str, name: &str| {
                let (tx, rx) = std::sync::mpsc::channel();
                if let Ok(p) = px.lock() {
                    let _ = p.send_event(UserEvent::Studio(id.to_owned(), name.to_owned(), tx));
                }
                rx.recv_timeout(Duration::from_secs(3)).unwrap_or_default()
            }),
            remove: Box::new(move |id: &str| {
                let (tx, rx) = std::sync::mpsc::channel();
                if let Ok(p) = px2.lock() {
                    let _ = p.send_event(UserEvent::StudioRemove(id.to_owned(), tx));
                }
                rx.recv_timeout(Duration::from_secs(5)).unwrap_or_else(|_| Err("앱이 답하지 않아요".into()))
            }),
        };
        let hooks = std::sync::Arc::new(hooks);
        // 받은 묶음 임시 파일 자리(넣은 뒤 지움) — 앱 자료 안
        match studio::start(config::data_dir().join("받는 중"), VERSION, hooks) {
            Some(port) => log(format!("펫 만들기 창 받기: 127.0.0.1:{port}")),
            None => log("펫 만들기 창 받기: 포트가 모두 쓰이는 중이라 못 엶(창에선 내려받기로)"),
        }
        // 기본 펫(복댕이·루키·냥키·멍키) = 펫갤러리 공식 펫 최신판(official.rs) — 켠 직후 바쁜 때를 피해 잠깐 뒤 뒷일로 목록만 보고,
        // 판이 바뀐 펫은 펫갤러리 묶음 그대로 받아 손으로 넣을 때와 같은 길로 넣음(처음 한 번만 작은 창으로 물음)
        if !cfg!(test) && !install::dev_run() || std::env::var("MYPET_OFFICIAL_URL").is_ok() {
            let px = std::sync::Mutex::new(self.proxy.clone());
            std::thread::Builder::new().name("official-pets".into()).spawn(move || {
                std::thread::sleep(Duration::from_secs(15));
                official::run(|ev| {
                    if let Ok(p) = px.lock() {
                        let _ = p.send_event(UserEvent::Official(ev));
                    }
                });
            }).ok();
        }
        let mut builder = TrayIconBuilder::new().with_menu(Box::new(self.menu.menu.clone())).with_tooltip(config::DISPLAY_NAME);
        if let Some(icon) = tray::icon() {
            builder = builder.with_icon(icon);
        }
        match builder.build() {
            Ok(t) => self.tray = Some(t),
            Err(e) => log(format!("트레이 아이콘을 만들지 못했습니다: {e}")),
        }
        #[cfg(target_os = "macos")]
        {
            // 맥은 메뉴가 없으면 ⌘C·⌘V·⌘A 가 웹뷰에 가지 않음 → 보이지 않는 편집 메뉴
            use tray_icon::menu::{Menu, PredefinedMenuItem, Submenu};
            let menu = Menu::new();
            let app_menu = Submenu::with_items(lang::t(config::DISPLAY_NAME), true, &[&PredefinedMenuItem::hide(None), &PredefinedMenuItem::quit(None)]);
            let edit = Submenu::with_items(
                lang::t("편집"),
                true,
                &[
                    &PredefinedMenuItem::undo(None),
                    &PredefinedMenuItem::redo(None),
                    &PredefinedMenuItem::separator(),
                    &PredefinedMenuItem::cut(None),
                    &PredefinedMenuItem::copy(None),
                    &PredefinedMenuItem::paste(None),
                    &PredefinedMenuItem::select_all(None),
                ],
            );
            if let (Ok(a), Ok(e)) = (app_menu, edit) {
                let _ = menu.append_items(&[&a, &e]);
                menu.init_for_nsapp();
                self._edit_menu = Some(menu);
            }
        }
        self.apply_autostart();
        // 작업 폴더가 없으면 만들어 둠([열기]가 바로 되게)
        let wd = self.settings.work_dir();
        if let Err(e) = std::fs::create_dir_all(&wd) {
            log(format!("작업 폴더를 만들지 못했습니다({}): {e}", wd.display()));
        }
        self.load_icons();
        // 화면 판을 깔고(못 하면 작은 창) 보이게
        if !self.enter_board() {
            self.place_small();
        }
        if self.settings.mouse_ignore {
            self.apply_mouse_ignore(false);
        }
        platform::set_over_fullscreen(&self.pet_win, self.settings.fullscreen_show);
        self.show_pet();
        self.check_all();
        if self.settings.voice {
            self.voice_start();
        }
        if !self.settings.setup_seen {
            self.open_main(Some("setup"));
        }
    }

    /// 로그인할 때 켜기 — 기본 켬. 개발 실행(디버그 빌드·데이터 폴더를 바꾼 시험)은 건드리지 않음 → 못 바꿨으면 까닭
    fn apply_autostart(&mut self) -> Option<String> {
        if cfg!(debug_assertions) || std::env::var("MYPET_DATA_DIR").is_ok() {
            return None;
        }
        match platform::set_autostart(self.settings.autostart) {
            Ok(()) => {
                log(format!("로그인할 때 켜기: {}", if self.settings.autostart { "켬" } else { "끔" }));
                None
            }
            Err(e) => {
                log(format!("로그인할 때 켜기를 바꾸지 못했습니다: {e}"));
                Some(e)
            }
        }
    }

    /// 사람이 로그인할 때 켜기를 바꿈(설정·메뉴) — 못 켜면 켜진 척하지 않고 까닭을 말함
    fn autostart_set(&mut self, on: bool) {
        let was = std::mem::replace(&mut self.settings.autostart, on);
        let why = self.apply_autostart();
        if why.is_some() && !temp_place() {
            self.settings.autostart = was; // 임시 자리에서 켠 것은 남겨 둠 — 옮긴 뒤에 켜짐
        }
        self.settings.save();
        self.menu.autostart.set_checked(self.autostart_on());
        self.to_main(json!({ "type": "settings", "settings": self.settings_json() }));
        if let Some(why) = why {
            self.pet_note(&why);
            self.to_main(json!({ "type": "toast", "text": why }));
        }
    }

    /// 화면에 보일 값 — 임시 자리(settle.rs)에서는 켤 수 없어 꺼짐
    fn autostart_on(&self) -> bool {
        self.settings.autostart && !temp_place()
    }

    /// 맥: 임시 자리에서 켜진 뒤 설정 › 앱 [옮기기] — 응용 프로그램으로 옮겨 거기서 다시 켬
    #[cfg(target_os = "macos")]
    fn move_app(&mut self) {
        match settle::move_now().and_then(|app| settle::launch(&app, true)) {
            Ok(()) => {
                log("응용 프로그램으로 옮김 — 거기서 다시 켬");
                self.quit = true;
            }
            Err(e) => {
                log(format!("응용 프로그램으로 옮기지 못함: {e}"));
                self.to_main(json!({ "type": "move_err", "text": lang::tf("응용 프로그램으로 옮기지 못했어요 — {e}", &[("e", &e)]) }));
            }
        }
    }

    /// 돌던 대화·펫 만들기·켜 둔 AI·받기·목소리를 멈춤 — 끝내기 전
    fn stop_work(&mut self) {
        for (_, r) in self.runs.drain() {
            r.job.stop();
        }
        if let Some(j) = &self.make_job {
            j.stop();
        }
        agent::shutdown_warm();
        update::stop_curls();
        self.voice = None;
    }

    /// 끝내며 저장 — 휴지통으로 보낸 자리에는 쓰지 않음(config::gone)
    fn shutdown(&mut self) {
        self.stop_work();
        self.settings.save();
        for (id, h) in &mut self.histories {
            config::trim_history(id, h);
            config::save_history(id, h);
        }
        self.tray = None;
        log("끝냄");
    }

    fn show_again(&mut self) {
        if self.settings.pet_hidden {
            self.set_pet_hidden(false);
        }
        if self.board.is_none() {
            let cur = platform::window_frame(&self.pet_win);
            if !geom::visible_on_any(&platform::screens(), &cur) {
                self.reset_pet_spot();
            }
        }
        self.open_main(None);
    }

    fn factor(&self) -> f64 {
        platform::css_factor(&self.pet_win)
    }

    // ---------- 작은 창(판을 못 깔았을 때) ----------

    /// 작은 창 자리: 기억한 발 자리가 지금 모니터 안이면 그대로, 아니면 주 모니터 오른쪽 아래
    /// 작은 창 기본 크기(CSS px) — 펫 상자 + 옆 8·머리 위 이름표 자리 28
    fn small_css(&self) -> (f64, f64) {
        // 작은 창엔 고른 펫 하나 — 그 펫 크기로
        let k = self.settings.pet(&self.settings.active).or_else(|| self.settings.pets.first()).map_or_else(|| self.settings.pet_scale(), |p| self.settings.scale_of(p));
        let s = (96.0 * k).round();
        (s + 16.0, s + 28.0)
    }

    fn place_small(&mut self) {
        let k = self.factor();
        let css = self.small_css();
        self.pet_css = css;
        let (w, h) = (css.0 * k, css.1 * k);
        let screens = platform::screens();
        let rect = match self.settings.pet_pos {
            Some((cx, bottom)) if geom::visible_on_any(&screens, &Rect::new(cx - w / 2.0, bottom - h, w, h)) => {
                Rect::new(cx - w / 2.0, bottom - h, w, h)
            }
            _ => match screens.first() {
                Some(s) => geom::default_spot(w, h, &s.work, 24.0 * k),
                None => Rect::new(100.0, 100.0, w, h),
            },
        };
        platform::set_window_frame(&self.pet_win, rect.round());
    }

    fn reset_pet_spot(&mut self) {
        let k = self.factor();
        let (w, h) = (self.pet_css.0 * k, self.pet_css.1 * k);
        if let Some(s) = platform::screens().first() {
            platform::set_window_frame(&self.pet_win, geom::default_spot(w, h, &s.work, 24.0 * k).round());
            self.remember_pet_spot();
        }
    }

    fn remember_pet_spot(&mut self) {
        let r = platform::window_frame(&self.pet_win);
        self.settings.pet_pos = Some((r.x + r.w / 2.0, r.bottom()));
        self.settings.save();
    }

    // ---------- 화면 판(overlay.rs) ----------

    /// 작업 영역 전체를 덮는 투명 판으로. 마우스 통과(맥)·창 모양(윈도우)을 못 켜면 깔지 않음(화면만 한 창이 클릭을 먹으면 안 됨)
    fn enter_board(&mut self) -> bool {
        if self.settings.board_broken.as_deref() == Some(VERSION) {
            log("화면 판: 이 판에서 전에 제대로 안 돼 작은 창으로");
            return false;
        }
        let screens = platform::screens();
        let cur = platform::window_frame(&self.pet_win);
        let Some(i) = overlay::pick_screen(&screens, self.settings.board_at, &cur) else {
            log("화면 판: 모니터를 찾지 못해 작은 창으로");
            return false;
        };
        if platform::SHAPE_CLICKS {
            if !platform::set_shape(&self.pet_win, Some(&[])) {
                log("화면 판: 창 모양을 정하지 못해 작은 창으로");
                return false;
            }
        } else if let Err(e) = self.pet_win.set_ignore_cursor_events(true) {
            log(format!("화면 판: 마우스 통과를 켜지 못해 작은 창으로 — {e}"));
            return false;
        }
        let work = screens[i].work;
        platform::set_window_frame(&self.pet_win, board_frame(work).round());
        let now = Instant::now();
        self.board = Some(Board {
            work,
            hits: Vec::new(),
            hits_at: now,
            capture: false,
            poll_at: now + POLL_IDLE,
            check_at: now + Duration::from_millis(1500),
            strikes: 0,
            checks: 0,
            shape: Vec::new(),
            mouse_at: now + MOUSE_FAR,
            mouse_last: None,
            world_at: now + Duration::from_millis(600),
            world_last: String::new(),
            typing_at: now + TYPING_EVERY,
            typing_last: String::new(),
        });
        self.settings.board_at = Some(work.center());
        self.settings.save();
        log(format!("화면 판 켬: 모니터 {}/{} {:.0},{:.0} {:.0}×{:.0}", i + 1, screens.len(), work.x, work.y, work.w, work.h));
        true
    }

    fn leave_board(&mut self) {
        if self.board.take().is_none() {
            return;
        }
        if platform::SHAPE_CLICKS {
            platform::set_shape(&self.pet_win, None);
        } else if !self.settings.mouse_ignore {
            let _ = self.pet_win.set_ignore_cursor_events(false);
        }
        self.place_small();
        log("화면 판 걷음 → 작은 창");
    }

    /// 판(또는 작은 창) 크기(CSS px)
    fn pet_view_css(&self) -> (f64, f64) {
        if self.board.is_none() {
            return self.pet_css;
        }
        let f = self.factor();
        let fr = platform::window_frame(&self.pet_win);
        ((fr.w / f).round(), (fr.h / f).round())
    }

    /// 페이지가 알려 준 칸: rects = 누르는 칸, shape = 그려지는 칸(윈도우 창 모양)
    fn on_hits(&mut self, v: &Value) {
        if self.board.is_none() {
            return;
        }
        let (w, h) = self.pet_view_css();
        let f = self.factor();
        let Some(ov) = self.board.as_mut() else { return };
        let now = Instant::now();
        ov.hits = overlay::parse_hits(&v["rects"]);
        overlay::drop_huge(&mut ov.hits, w * h); // 판만 한 칸은 무시(다른 프로그램을 못 누르게 되지 않게)
        ov.hits_at = now;
        ov.poll_at = now;
        if platform::SHAPE_CLICKS {
            let mut shape = overlay::parse_hits(&v["shape"]);
            overlay::drop_huge(&mut shape, w * h);
            ov.shape = overlay::shape_rects(&shape, &ov.hits);
            let px: Vec<Rect> = ov.shape.iter().map(|r| Rect::new(r.x * f, r.y * f, r.w * f, r.h * f)).collect();
            if !platform::set_shape(&self.pet_win, Some(&px)) {
                log("화면 판: 창 모양을 바꾸지 못했습니다");
            }
        }
    }

    /// 맥: 마우스가 칸(펫·말풍선) 안이면 판이 마우스를 받고, 밖이면 아래 프로그램으로 통과
    fn board_poll(&mut self, now: Instant) {
        if platform::SHAPE_CLICKS || self.settings.mouse_ignore {
            // 마우스 무시: 늘 통과(apply_mouse_ignore)
            // 창 모양 방식: 켰다 껐다 하지 않음(모양 밖은 원래 아래 프로그램으로)
            if let Some(ov) = self.board.as_mut() {
                ov.poll_at = now + Duration::from_secs(3600);
            }
            return;
        }
        let f = self.factor();
        let fr = platform::window_frame(&self.pet_win);
        let mouse = if self.pet_win.is_visible() { platform::mouse() } else { None };
        let Some(ov) = self.board.as_mut() else { return };
        let Some((mx, my, pressed)) = mouse else {
            ov.poll_at = now + POLL_IDLE;
            return;
        };
        let p = ((mx - fr.x) / f, (my - fr.y) / f);
        let since = now.duration_since(ov.hits_at).as_secs_f64() * 1000.0;
        let inside = overlay::hit_at(&ov.hits, since, p);
        let want = overlay::want_capture(ov.capture, inside, pressed);
        let changed = want != ov.capture;
        ov.capture = want;
        ov.poll_at = now
            + if want || overlay::near(&ov.hits, since, p, overlay::NEAR) {
                POLL_NEAR
            } else if ov.hits.is_empty() {
                POLL_IDLE
            } else {
                POLL_FAR
            };
        if changed {
            let _ = self.pet_win.set_ignore_cursor_events(!want);
            if !want {
                // 통과로 바뀌면 페이지는 마우스가 나간 것을 모름(pointerleave 가 안 옴)
                self.to_pet(json!({ "type": "pointer", "inside": false }));
            }
        }
    }

    /// 놀이: 바닥 가까이(펫 키 3배 안) 움직이는 마우스 자리를 펫 화면에 —
    /// 펫이 쫓아감. 돌아다니기를 켰고 펫이 보일 때만, 단추를 누르지 않았을 때만, 4점 넘게 움직였을 때만 보냄(그 밖엔 아무것도 안 함)
    fn mouse_feed(&mut self, now: Instant) {
        let on = self.settings.wander && !self.settings.mouse_ignore && self.pet_win.is_visible();
        let mouse = if on { platform::mouse() } else { None };
        let f = self.factor();
        let fr = platform::window_frame(&self.pet_win);
        let size = 96.0 * self.settings.biggest_scale();
        let Some(ov) = self.board.as_mut() else { return };
        let pos = mouse.and_then(|m| floor_mouse(m, fr, f, size));
        ov.mouse_at = now + if pos.is_some() { MOUSE_NEAR } else if on { MOUSE_FAR } else { MOUSE_OFF };
        let send = match (pos, ov.mouse_last) {
            (Some((x, y)), Some((px, py))) => (x - px).abs() > 4 || (y - py).abs() > 4,
            (a, b) => a != b,
        };
        if !send {
            return;
        }
        ov.mouse_last = pos;
        let msg = match pos {
            Some((x, y)) => json!({ "type": "mouse", "x": x, "y": y }),
            None => json!({ "type": "mouse" }),
        };
        self.to_pet(msg);
    }

    /// 다른 프로그램 창·바탕화면 아이콘 — 창도 벽으로 삼고, 작업하는 창 안으로는 안 들어가고,
    /// 아이콘 위에 앉거나 매달리게. 판에 걸친 것만 판 CSS 점으로 펫 화면에. 1초마다 보고 바뀌었을 때만 보냄(펫이 안 보이면 안 봄)
    fn world_feed(&mut self, now: Instant) {
        let on = self.pet_win.is_visible();
        let f = self.factor();
        let fr = platform::window_frame(&self.pet_win);
        let own_front = self.own_front();
        let full = self.fs_covered && self.settings.fullscreen_show;
        let Some(ov) = self.board.as_mut() else { return };
        ov.world_at = now + if on { WORLD_EVERY } else { WORLD_EVERY * 4 };
        if !on {
            return;
        }
        let wins = platform::other_windows();
        let mut msg = world_msg(&wins, &platform::desktop_icons(), fr, f);
        // 앞 창이 우리 대화창(다른 프로그램 창 목록엔 없음) · 전체 화면 프로그램 위에 펫을 보이게 둠 — 시킨 동작 중·게임 위 펫이 그 창 앞을 피함
        if !wins.iter().any(|w| w.2) {
            if let Some(r) = own_front.filter(|r| r.right() > fr.x && r.x < fr.right() && r.bottom() > fr.y && r.y < fr.bottom()) {
                msg["own"] = json!([((r.x - fr.x) / f).round(), ((r.y - fr.y) / f).round(), (r.w / f).round(), (r.h / f).round()]);
            }
        }
        if full {
            msg["full"] = json!(true);
        }
        let key = msg.to_string();
        let changed = key != ov.world_last;
        ov.world_last = key;
        self.front_win = wins.iter().find(|w| w.2).map(|w| w.1);
        if changed {
            self.to_pet(msg);
        }
    }

    /// 타이핑하는 자리 — 펫이 글 쓰는 데를 가리지 않게, 치는 중이면 얼른 비킴:
    /// 0.3초마다 키를 마지막으로 누른 때만 봄(무슨 키인지·글자는 모름). 0.3초 사이 새 키가 2.5초 안에 두 번이면 '치는 중'.
    /// 피할 자리 = 우리 대화창 입력 칸(늘) + 치는 중인 자리: 글자 커서(윈도우 보통 프로그램) → 따로 창인 입력 칸 → 앞 창 아래 띠(어림).
    /// 판 CSS 점 [x, y, w, h, 치는 중] 으로, 바뀌었을 때만 펫 화면에
    fn typing_feed(&mut self, now: Instant) {
        let on = self.pet_win.is_visible();
        if let Some(ov) = self.board.as_mut() {
            ov.typing_at = now + if on { TYPING_EVERY } else { TYPING_EVERY * 6 };
        }
        if !on {
            return;
        }
        if platform::key_secs().is_some_and(|k| k < TYPING_EVERY.as_secs_f64() + 0.08) {
            if self.key_prev.is_some_and(|t| now.duration_since(t) < Duration::from_millis(2500)) {
                self.typing_last = Some(now);
            }
            self.key_prev = Some(now);
        }
        let hot = self.typing_last.is_some_and(|t| now.duration_since(t) < TYPING_HOT);
        let f = self.factor();
        let mut zones: Vec<(Rect, bool)> = Vec::new();
        let mut ours = false;
        for (r, focused) in self.composers() {
            ours |= focused;
            zones.push((r, hot && focused));
        }
        if hot && !ours {
            let z = match platform::caret_rect() {
                Some((r, true)) => Some(Rect::new(r.x - 12.0 * f, r.y - 12.0 * f, r.w + 24.0 * f, r.h + 24.0 * f)),
                // 글자 커서: 글은 오른쪽으로 이어짐
                Some((r, false)) => Some(Rect::new(r.x - 140.0 * f, r.y - 28.0 * f, 560.0 * f, r.h + 56.0 * f)),
                // 모름: 앞 창 아래 띠(채팅 입력 칸·터미널 줄이 대개 거기)
                None => self.front_win.map(|w| {
                    let h = (150.0 * f).min(w.h);
                    Rect::new(w.x, w.bottom() - h, w.w, h)
                }),
            };
            if let Some(z) = z {
                self.typing_zone = Some((z, now));
            }
        }
        match self.typing_zone {
            Some((z, at)) if now.duration_since(at) < TYPING_KEEP => {
                if !ours {
                    zones.push((z, hot));
                }
            }
            Some(_) => self.typing_zone = None,
            None => {}
        }
        let fr = platform::window_frame(&self.pet_win);
        let list: Vec<Value> = zones
            .iter()
            .filter(|(r, _)| r.right() > fr.x && r.x < fr.right() && r.bottom() > fr.y && r.y < fr.bottom())
            .map(|(r, hot)| json!([((r.x - fr.x) / f).round(), ((r.y - fr.y) / f).round(), (r.w / f).round(), (r.h / f).round(), *hot as u8]))
            .collect();
        let msg = json!({ "type": "keep", "zones": list });
        let key = msg.to_string();
        let Some(ov) = self.board.as_mut() else { return };
        if key != ov.typing_last {
            ov.typing_last = key;
            self.to_pet(msg);
        }
    }

    /// 보이는 대화창들의 입력 칸(화면 단위)과 그 창이 앞인지
    /// 앞(초점)에 있는 우리 대화창 자리(물리 점) — 큰 대화창이나 펫마다 띄운 대화창
    fn own_front(&self) -> Option<Rect> {
        if self.main_focused && self.main_win.is_visible() && !self.main_win.is_minimized() {
            return Some(platform::window_frame(&self.main_win));
        }
        self.sides.iter().find(|sd| sd.focused && sd.win.is_visible() && !sd.win.is_minimized()).map(|sd| platform::window_frame(&sd.win))
    }

    fn composers(&self) -> Vec<(Rect, bool)> {
        let mut out = Vec::new();
        if self.main_win.is_visible() && !self.main_win.is_minimized() {
            if let Some(r) = self.main_composer.and_then(|c| screen_of_css(&self.main_win, c)) {
                out.push((r, self.main_focused));
            }
        }
        for sd in &self.sides {
            if sd.win.is_visible() && !sd.win.is_minimized() {
                if let Some(r) = sd.composer.and_then(|c| screen_of_css(&sd.win, c)) {
                    out.push((r, sd.focused));
                }
            }
        }
        out
    }

    /// 작업 영역이 바뀌었으면 판을 다시 맞춤, 아니면 빈 곳 클릭이 통과하는지 스스로 봄(윈도우)
    fn board_check(&mut self) {
        let Some(ov) = self.board.as_ref() else { return };
        // 윈도우: 펫 둘레가 흰 상자로 보였음 — 웹뷰2 투명 배경을 3초마다 다시 걸어 둠(같은 값이면 웹뷰가 그대로 둠)
        #[cfg(windows)]
        let _ = self.pet_view.set_background_color((0, 0, 0, 0));
        let screens = platform::screens();
        let Some(i) = overlay::screen_of(&screens, &ov.work).or_else(|| overlay::pick_screen(&screens, None, &ov.work)) else { return };
        if screens[i].work.round() != ov.work.round() {
            self.board_to(screens[i].work, i, screens.len());
            return;
        }
        self.board_selftest();
    }

    /// 빈 곳 클릭이 정말 아래 프로그램으로 가는지(윈도우: 그 점의 창이 이 판이면 통과 안 됨). 두 번 이어 그러면 판을 걷고
    /// 이 판 번호에선 다시 깔지 않음(되풀이 막기). 처음 10번은 3초마다, 그 뒤 1분에 한 번쯤
    fn board_selftest(&mut self) {
        if !self.pet_win.is_visible() {
            return;
        }
        let f = self.factor();
        let fr = platform::window_frame(&self.pet_win);
        let Some(ov) = self.board.as_mut() else { return };
        if ov.capture {
            return;
        }
        ov.checks += 1;
        if ov.checks > 10 && ov.checks % 20 != 0 {
            return;
        }
        let since = ov.hits_at.elapsed().as_secs_f64() * 1000.0;
        let spot = [(0.5, 0.5), (0.25, 0.5), (0.75, 0.5), (0.5, 0.2), (0.15, 0.15), (0.85, 0.15)].into_iter().find_map(|(kx, ky)| {
            let css = (fr.w / f * kx, fr.h / f * ky);
            (!overlay::near(&ov.hits, since, css, overlay::NEAR) && !overlay::in_rects(&ov.shape, css, 16.0)).then(|| (fr.x + fr.w * kx, fr.y + fr.h * ky))
        });
        let Some((sx, sy)) = spot else { return };
        match platform::takes_mouse_at(&self.pet_win, sx, sy) {
            Some(true) => ov.strikes += 1,
            Some(false) => ov.strikes = 0,
            None => return,
        }
        if ov.strikes >= 2 {
            self.board_bad(&format!("빈 곳 클릭이 아래 프로그램으로 가지 않음({sx:.0},{sy:.0})"));
        }
    }

    /// 판이 제대로 안 됨(클릭을 먹음·펫 화면이 가려짐) → 작은 창으로, 이 판 번호에선 다시 깔지 않음
    fn board_bad(&mut self, why: &str) {
        if self.board.is_none() || self.settings.pet_hidden || self.fs_hidden {
            return; // 우리가 숨긴 동안 페이지가 "가려짐"으로 보는 것은 고장이 아님
        }
        log(format!("화면 판이 제대로 안 됨: {why} → 작은 창으로(이 판 {VERSION} 에선 다시 깔지 않음)"));
        self.settings.board_broken = Some(VERSION.to_string());
        self.settings.save();
        self.leave_board();
        self.reload_pet();
    }

    /// 윈도우: 펫 화면 웹뷰2 프로세스가 죽음 — 기록하고 되살림(그리기 프로세스는 웹뷰가 다시 띄움 → 투명 배경만 다시, 페이지는 다시 불러옴, 웹뷰 전체는 앱을 다시 켬)
    fn on_web_failed(&mut self, kind: i32) {
        let what = match kind {
            0 => "웹뷰 전체",
            1 => "페이지",
            2 => "페이지(응답 없음)",
            3 => "페이지 안 틀",
            4 => "도우미",
            5 => "보안 도우미",
            6 => "그리기(GPU)",
            _ => "그 밖",
        };
        log(format!("펫 화면 프로세스가 멈춤: {what}({kind}) — 되살림"));
        let _ = self.pet_view.set_background_color((0, 0, 0, 0));
        match kind {
            1 | 2 => self.reload_pet(),
            0 => {
                // 웹뷰 전체가 죽으면 이 창으로는 못 살림 — 저장하고 같은 판으로 다시 켬
                self.settings.save();
                if let Ok(exe) = std::env::current_exe() {
                    let _ = std::process::Command::new(exe).env("MYPET_RELAUNCH", "1").spawn();
                }
                std::process::exit(0);
            }
            _ => {}
        }
    }

    fn reload_pet(&mut self) {
        self.pet_ready = false;
        if let Err(e) = self.pet_view.load_url(&assets::page_url("pet.html")) {
            log(format!("펫 화면을 다시 불러오지 못했습니다: {e}"));
        }
    }

    fn board_to(&mut self, work: Rect, i: usize, count: usize) {
        if let Some(ov) = self.board.as_mut() {
            ov.work = work;
            ov.hits.clear(); // 페이지가 새 크기에 맞춰 다시 보냄
            ov.shape.clear();
        }
        if platform::SHAPE_CLICKS && self.board.is_some() {
            platform::set_shape(&self.pet_win, Some(&[]));
        }
        platform::set_window_frame(&self.pet_win, board_frame(work).round());
        self.settings.board_at = Some(work.center());
        self.settings.save();
        log(format!("화면 판 옮김: 모니터 {}/{count} {:.0},{:.0} {:.0}×{:.0}", i + 1, work.x, work.y, work.w, work.h));
        self.pet_init();
    }

    /// 트레이 [다른 모니터로] — 판이면 다음 모니터 작업 영역으로, 작은 창이면 다음 모니터 오른쪽 아래로
    fn next_monitor(&mut self) {
        let screens = platform::screens();
        if screens.len() < 2 {
            self.to_pet(json!({ "type": "say", "text": lang::t("모니터가 하나예요"), "ms": 3000 }));
            return;
        }
        if let Some(ov) = &self.board {
            let i = overlay::next_screen(screens.len(), overlay::screen_of(&screens, &ov.work));
            self.board_to(screens[i].work, i, screens.len());
            return;
        }
        let cur = platform::window_frame(&self.pet_win);
        let ci = geom::screen_for(&screens, &cur).and_then(|s| screens.iter().position(|x| *x == s));
        let i = overlay::next_screen(screens.len(), ci);
        let r = geom::default_spot(cur.w, cur.h, &screens[i].work, 24.0 * self.factor());
        platform::set_window_frame(&self.pet_win, r.round());
        self.remember_pet_spot();
    }

    /// 페이지가 알려 준 펫 칸(창 안 CSS px) → 화면 단위
    fn anchor_from(&mut self, v: &Value) {
        let r = &v["rect"];
        let n = |k: &str| r.get(k).and_then(Value::as_f64).filter(|x| x.is_finite());
        if let (Some(x), Some(y), Some(w), Some(h)) = (n("x"), n("y"), n("w"), n("h")) {
            let f = self.factor();
            let fr = platform::window_frame(&self.pet_win);
            self.pet_anchor = Some(Rect::new(fr.x + x * f, fr.y + y * f, w * f, h * f));
        }
    }

    // ---------- 페이지로 보내기 ----------

    /// 대화창들에 — 화면 바꾸기·처음 것은 대화창에만(펫 하나만 보는 창은 그 펫만 그림)
    fn to_main(&self, v: Value) {
        let main_only = matches!(v.get("type").and_then(Value::as_str), Some("view" | "init" | "closing"));
        let js = format!("window.app&&app.on({v})");
        if let Some(view) = self.main_view.as_ref().filter(|_| self.main_ready) {
            let _ = view.evaluate_script(&js);
        }
        if !main_only {
            for sd in self.sides.iter().filter(|sd| sd.ready) {
                let _ = sd.view.evaluate_script(&js);
            }
        }
    }

    fn to_pet(&self, v: Value) {
        if self.pet_ready {
            let _ = self.pet_view.evaluate_script(&format!("window.pet&&pet.on({v})"));
        }
    }

    /// 펫 화면에 판 크기·펫들·그림 목록. 작은 창이면 보고 있는 펫 하나만
    fn pet_init(&self) {
        let (w, h) = self.pet_view_css();
        let scale = if self.board.is_some() && platform::SHAPE_CLICKS { self.factor() } else { 0.0 };
        let mut moves: serde_json::Map<String, Value> = CHARACTERS.iter().map(|(id, _)| (id.to_string(), json!(assets::moves(id)))).collect();
        let custom = pack::list();
        for c in &custom {
            moves.insert(c.id.clone(), json!(c.live_moves()));
        }
        let apng: Vec<&str> = custom.iter().map(|c| c.id.as_str()).collect();
        let vers: serde_json::Map<String, Value> = custom.iter().map(|c| (c.id.clone(), json!(c.ver))).collect();
        let fits: serde_json::Map<String, Value> = custom.iter().map(|c| (c.id.clone(), c.fit.clone())).collect();
        let once: serde_json::Map<String, Value> = custom.iter().map(|c| (c.id.clone(), json!(c.once))).collect();
        let turn_ms: serde_json::Map<String, Value> = custom.iter().filter(|c| c.turn_ms > 0).map(|c| (c.id.clone(), json!(c.turn_ms))).collect();
        let paces: serde_json::Map<String, Value> = CHARACTERS.iter().map(|(id, _)| (id.to_string(), pack::builtin_pace(id))).chain(custom.iter().map(|c| (c.id.clone(), c.pace))).filter(|c| c.1 > 0.0).map(|(id, v)| (id, json!(v))).collect();
        let labels: serde_json::Map<String, Value> = custom.iter().map(|c| (c.id.clone(), c.labels.clone())).collect();
        let views: serde_json::Map<String, Value> = custom.iter().filter(|c| c.views.as_object().is_some_and(|m| !m.is_empty())).map(|c| (c.id.clone(), c.views.clone())).collect();
        let mut list: Vec<&Pet> = self.settings.pets.iter().collect();
        if self.board.is_none() {
            list.sort_by_key(|p| p.id != self.settings.active);
            list.truncate(1);
        }
        let pets: Vec<Value> = list
            .iter()
            .map(|p| json!({ "id": p.id, "name": p.name, "character": p.character(), "icon": self.icons.get(&p.id).cloned().unwrap_or_default(), "launcher": p.is_icon(), "care": !p.care_off, "social": !p.social_off, "isz": icon_size(p), "ipos": p.icon_pos, "ihide": p.icon_hidden, "game": p.game, "fight": !p.fight_off, "size": p.size, "temper": p.temper(), "order": live_order(p) }))
            .collect();
        self.to_pet(json!({
            "type": "init",
            "board": self.board.is_some(),
            "width": w,
            "height": h,
            "scale": scale,
            "os": platform::OS,
            "wander": self.settings.wander,
            "names": self.settings.names,
            "social": self.settings.social,
            "care": self.settings.care,
            "size": self.settings.pet_size.clamp(config::PET_SIZE_MIN, config::PET_SIZE_MAX),
            "pets": pets,
            "spots": self.settings.spots,
            "moves": moves,
            "labels": labels, // 더한 동작 이름(게임 모드가 공격·점프를 알아봄)
            "views": views, // 동작마다 보는 쪽(옆모습이면 가는 쪽으로 뒤집음)
            "apng": apng, // 넣은 펫 묶음: 윈도우도 움직이는 PNG
            "vers": vers,
            "fits": fits, // 넣은 펫 묶음: 동작마다 발·머리 자리(모든 칸을 합쳐 잰 것)
            "once": once, // 넣은 펫 묶음: 한 번만 도는 동작
            "turnMs": turn_ms, // 넣은 펫 묶음: 돌아서기 그림 길이(ms)
            "paces": paces, // 걷기 그림에서 땅에 닿은 발이 뒤로 가는 빠르기(1초에 그림 높이의 몇 배) — 걷는 빠르기를 여기 맞춤
            "ext": if cfg!(windows) { "webm" } else { "png" },
            // 맥: 움직이는 PNG 를 칸으로 풀어 캔버스에(웹킷 <img> 는 풀어 낸 칸을 놓지 않아 켜 둔 만큼 늘었음)
            "canvas": cfg!(target_os = "macos"),
        }));
        for id in self.runs.keys() {
            self.to_pet(json!({ "type": "busy", "pet": id, "on": true }));
        }
    }

    /// 시험(디버그 빌드에서만): MYPET_TEST_IPC 파일에 줄마다 {"from":"pet"|"main","body":{…}} 를 쓰면 화면에서 온 것처럼 처리 —
    /// 메뉴 막대 앱이라 화면 조작 도구가 못 잡는 펫 누르기·입력을 실제 앱에서 시험
    #[cfg(debug_assertions)]
    fn test_ipc(&mut self) {
        let Ok(path) = std::env::var("MYPET_TEST_IPC") else { return };
        let Ok(text) = std::fs::read_to_string(&path) else { return };
        let _ = std::fs::remove_file(&path);
        for line in text.lines().filter(|l| !l.trim().is_empty()) {
            let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
            // {"pet_js":"…"}: 펫 화면에서 글을 돌림(던지기·찌르기처럼 마우스로만 하는 일을 시험)
            if let Some(js) = v.get("pet_js").and_then(Value::as_str) {
                log(format!("시험 펫 화면: {js}"));
                let _ = self.pet_view.evaluate_script(js);
                continue;
            }
            // {"order_text":"1분 동안 왼쪽에서 오른쪽으로 달려"}: 보낸 말에서 움직임을 알아듣는 길(AI 연결 없이 — 앱이 먼저 하는 일 그대로)
            if let Some(text) = v.get("order_text").and_then(Value::as_str) {
                let id = self.settings.active.clone();
                let note = self.order_from(&id, text);
                log(format!("시험 움직임 말({id}): {text} → {}", if note.is_empty() { "못 알아들음" } else { "맡김" }));
                continue;
            }
            let from = if v.get("from").and_then(Value::as_str) == Some("pet") { View::Pet } else { View::Main };
            let body = v.get("body").cloned().unwrap_or_default().to_string();
            log(format!("시험 입력: {line}"));
            self.on_ipc(from, &body);
        }
        // 지금 상태를 기록에(창·피할 자리)
        let sides: Vec<String> = self.sides.iter().map(|sd| format!("{}@{:?}", sd.pet, platform::window_frame(&sd.win).round())).collect();
        if !text.trim().is_empty() {
            log(format!(
                "시험 상태: 대화창 {} {} {:?} · 더 띄운 창 {:?} · 피할 자리 {}",
                if self.main_win.is_visible() { "보임" } else { "숨음" },
                self.settings.active,
                platform::window_frame(&self.main_win).round(),
                sides,
                self.board.as_ref().map(|b| b.typing_last.clone()).unwrap_or_default()
            ));
        }
    }

    /// 대화창 처음 것(active = 그 창이 볼 펫)
    fn init_msg(&mut self, active: &str, view: &str) -> Value {
        let items = json!(self.hist(active));
        json!({
            "type": "init",
            "version": VERSION,
            "copyright": config::COPYRIGHT,
            "os": platform::OS,
            "settings": self.settings_json(),
            "characters": characters_json(),
            "pets": self.pets_json(),
            "active": active,
            "statuses": self.statuses_json(),
            "checking": !self.checking.is_empty(),
            "models": self.models,
            "view": view,
            "history": { "pet": active, "items": items },
        })
    }

    fn settings_json(&self) -> Value {
        json!({
            "work_dir": self.settings.work_dir().to_string_lossy(),
            "default_work_dir": config::default_work_dir().to_string_lossy(),
            "root": home::root().to_string_lossy(),
            "pets_home": home::pets_home().to_string_lossy(),
            "pets_home_default": home::default_pets_home().to_string_lossy(),
            "pets_move_err": self.settings.pets_move_err,
            "autostart": self.autostart_on(),
            "temp_place": temp_place(),
            "wander": self.settings.wander,
            "names": self.settings.names,
            "fullscreen_show": self.settings.fullscreen_show,
            "pet_size": self.settings.pet_size.clamp(config::PET_SIZE_MIN, config::PET_SIZE_MAX),
            "voice": self.settings.voice,
            "voice_reply": self.settings.voice_reply,
            "social": self.settings.social,
            "care": self.settings.care,
            "mouse_ignore": self.settings.mouse_ignore,
            "chat_many": self.settings.chat_many,
            // 언어: lang = 고른 것(빈 값 = 운영체제 따라가기) · lang_now = 지금 쓰는 말 · lang_os = 운영체제를 따르면 될 말
            "lang": self.settings.lang,
            "lang_now": lang::voice(),
            "lang_os": lang::os_pick(),
            "langs": lang::LANGS.iter().map(|l| json!([l.0, l.1])).collect::<Vec<_>>(),
            "ui_langs": lang::UI_LANGS, // 화면 글자 자료가 있는 말(한국어·영어 — 그 밖의 말이면 화면은 영어라고 설정에 보임)
            "voice_state": self.voice_state.json(),
            "tts": tts::status(),
            "voices": tts::voice_list(),
            "setup_seen": self.settings.setup_seen,
            "update": self.update_json(),
            "official": official::status_json(),
            "store": store::on(), // 스토어 판 — 지우기는 윈도우 설정에서(화면이 문구를 바꿈)
        })
    }

    fn update_json(&self) -> Value {
        let me = env!("CARGO_PKG_VERSION");
        let (code, text) = if store::on() {
            ("off", lang::tf("지금 {me} · 스토어에서 업데이트돼요", &[("me", &me)]))
        } else if !update::official() {
            ("off", lang::tf("지금 {me} · 직접 빌드한 판이라 스스로 업데이트하지 않아요", &[("me", &me)]))
        } else if temp_place() {
            ("off", lang::tf("지금 {me} · 응용 프로그램으로 옮긴 뒤에 업데이트할 수 있어요", &[("me", &me)]))
        } else if !update::enabled() {
            ("off", lang::tf("지금 {me} · 개발용 실행이라 스스로 바꾸지 않아요", &[("me", &me)]))
        } else if self.update_note.0 == "idle" {
            ("idle", lang::tf("지금 {me} · 새 판은 저절로 받아 펫이 쉴 때 바꿔요", &[("me", &me)]))
        } else {
            (self.update_note.0, self.update_note.1.clone())
        };
        json!({ "code": code, "text": text, "version": me })
    }

    fn set_update_note(&mut self, code: &'static str, text: impl Into<String>) {
        self.update_note = (code, text.into());
        self.to_main(json!({ "type": "settings", "settings": self.settings_json() }));
    }

    /// 지금 고른 펫이 한마디(트레이에서 눌렀을 때도 보이게)
    fn pet_note(&self, text: &str) {
        self.to_pet(json!({ "type": "say", "pet": self.settings.active, "text": text, "ms": 4000 }));
    }

    /// 새 판 확인을 다른 실에서(now = 사람이 누름: 6시간 기다림 없이)
    fn start_update_check(&mut self, now: bool) {
        self.updating = true;
        self.update_forced = now;
        let proxy = std::sync::Mutex::new(self.proxy.clone());
        std::thread::spawn(move || {
            let r = update::check_and_download(now);
            if let Ok(p) = proxy.lock() {
                let _ = p.send_event(UserEvent::Update(r));
            }
        });
    }

    /// [지금 업데이트](앱 설정·트레이) — 저절로도 되지만 바로 하고 싶을 때
    fn update_now(&mut self) {
        if !update::enabled() {
            self.pet_note(lang::t(update::off_note().unwrap_or("개발용 실행이라 스스로 바꾸지 않아요")));
            self.to_main(json!({ "type": "settings", "settings": self.settings_json() }));
            return;
        }
        self.update_asked = true;
        log("지금 업데이트 누름");
        if let Some(v) = self.update_ready.as_ref().map(|f| f.version.clone()) {
            return self.update_go(&v);
        }
        if !self.updating {
            self.start_update_check(true);
        }
        self.set_update_note("checking", lang::t("새 판이 있는지 보고 있어요…"));
    }

    /// 받아 둔 새 판으로 지금 바꿈 — 펫이 일하는 중이면 끝나자마자(tick)
    fn update_go(&mut self, v: &str) {
        if self.runs.is_empty() && self.queue.is_empty() {
            self.set_update_note("applying", lang::tf("새 판 {v} 으로 바꾸는 중이에요…", &[("v", &v)]));
            self.pet_note(&lang::tf("새 판 {v} 으로 바꿀게요! 잠깐만요", &[("v", &v)]));
            self.apply_update();
        } else {
            self.set_update_note("waiting", lang::tf("새 판 {v} 을 받아 뒀어요 · 펫이 일을 마치면 바로 바꿔요", &[("v", &v)]));
            self.pet_note(lang::t("새 판을 받아 뒀어요. 하던 일을 마치면 바로 바꿀게요"));
        }
    }

    fn pet_view(&self, p: &Pet) -> Value {
        let prov = self.provider_of(p);
        json!({
            "id": p.id,
            "name": p.name,
            "character": p.character(),
            "persona": p.persona(),
            "provider": prov.id(),
            "model": p.model(prov.id()).unwrap_or_default(),
            "models": Provider::ALL.iter().map(|x| (x.id().to_owned(), json!(p.model(x.id()).unwrap_or_default()))).collect::<serde_json::Map<_, _>>(),
            "effort": p.effort(prov.id()).unwrap_or_default(),
            "efforts": Provider::ALL.iter().map(|x| (x.id().to_owned(), json!(p.effort(x.id()).unwrap_or_default()))).collect::<serde_json::Map<_, _>>(),
            "busy": self.runs.contains_key(&p.id),
            "schedules": p.schedules,
            "retro_at": p.retro_at,
            "dir": config::pet_dir(&p.id).to_string_lossy(),
            "open": p.open,
            "icon": self.icons.get(&p.id).cloned().unwrap_or_default(),
            "care": !p.care_off,
            "social": !p.social_off,
            "voice_reply": !p.voice_off,
            "call": !p.call_off,
            "voice": voice_of(p),
            "icon_size": icon_size(p),
            "size": p.size, // 펫마다 크기(%) — 0 = 모든 펫 크기를 따름(설정창 크기 줄이 따로 정한 펫 수를 알림)
            "icon_pos": p.icon_pos,
            "icon_hidden": p.icon_hidden,
            "game": p.game,
            "fight": !p.fight_off,
        })
    }

    fn pets_json(&self) -> Value {
        Value::Array(self.settings.pets.iter().map(|p| self.pet_view(p)).collect())
    }

    fn send_pets(&self) {
        self.to_main(json!({ "type": "pets", "pets": self.pets_json(), "active": self.settings.active }));
    }

    fn send_history(&mut self, id: &str) {
        let items = json!(self.hist(id));
        self.to_main(json!({ "type": "history", "pet": id, "items": items }));
    }

    fn statuses_json(&self) -> Value {
        Value::Array(self.statuses.values().map(|s| serde_json::to_value(s).unwrap_or(Value::Null)).collect())
    }

    fn connected(&self) -> bool {
        self.statuses.values().any(Status::usable)
    }

    fn pet_conn(&self) {
        self.to_pet(json!({
            "type": "conn",
            "connected": self.connected(),
            "checking": !self.checking.is_empty() || self.statuses.len() < Provider::ALL.len(),
        }));
    }

    // ---------- 연결 상태 ----------

    /// 펫의 AI — 고른 것, 아직 안 골랐으면 로그인된 것 중 먼저(없으면 Claude)
    fn provider_of(&self, p: &Pet) -> Provider {
        if let Some(x) = Provider::from_id(&p.provider) {
            return x;
        }
        Provider::ALL.into_iter().find(|x| self.statuses.get(x.id()).is_some_and(Status::usable)).unwrap_or(Provider::Claude)
    }

    fn check_all(&mut self) {
        self.last_check = Some(Instant::now());
        for p in Provider::ALL {
            if !self.checking.insert(p.id()) {
                continue;
            }
            let proxy = self.proxy.clone();
            std::thread::spawn(move || {
                let st = agent::check(p);
                let _ = proxy.send_event(UserEvent::Status(st));
            });
        }
        self.to_main(json!({ "type": "checking", "on": true }));
    }

    fn on_status(&mut self, mut st: Status) {
        self.checking.remove(st.provider);
        let provider = Provider::from_id(st.provider);
        st.connected = provider.is_some_and(agent::is_connected); // 확인하는 사이 사람이 [연결]·[연결 끊기]를 눌렀을 수 있음
        let changed = self.statuses.get(st.provider).is_none_or(|old| {
            (old.installed, old.logged_in, old.connected, &old.version, &old.plan, &old.problem, &old.image_tools) != (st.installed, st.logged_in, st.connected, &st.version, &st.plan, &st.problem, &st.image_tools)
        });
        if changed {
            log(format!(
                "연결 {}: {}{} {} {}{}",
                st.provider,
                if !st.installed { "없음" } else if st.logged_in { "로그인됨" } else { "깔림(로그인 안 됨)" },
                if st.connected { "" } else { " · 앱에서 연결 안 함" },
                st.version,
                st.path,
                if st.problem.is_empty() { String::new() } else { format!(" — {}", st.problem) }
            ) + &if st.image_tools.is_empty() { String::new() } else { format!(" · 그림 도구 {}", st.image_tools.join("·")) });
        }
        let ready = st.usable();
        if ready && self.connecting.is_some_and(|p| Some(p) == provider) {
            self.connecting = None;
            self.to_main(json!({ "type": "toast", "text": lang::tf("{ai} 연결했어요 — {what}", &[("ai", &provider.map_or("", Provider::label)), ("what", &if st.plan.is_empty() { lang::t("로그인 확인됨").to_owned() } else { st.plan.clone() })]) }));
        }
        self.statuses.insert(st.provider, st.clone());
        self.to_main(json!({ "type": "status", "status": st }));
        if provider.is_some() && self.connect_wait == provider {
            self.connect_wait = None;
            if let Some(p) = provider.filter(|_| !st.logged_in && self.connecting == provider) {
                self.login(p);
            }
        }
        // 사진으로 펫 만들기 화면의 [그림 그리는 AI] 칸도 새 상태로
        let painters = self.painters();
        self.to_main(json!({ "type": "make_painters", "painters": painters }));
        if self.checking.is_empty() {
            self.to_main(json!({ "type": "checking", "on": false }));
        }
        if changed {
            // AI 를 아직 안 고른 펫은 붙은 AI 로 보임
            self.send_pets();
        }
        self.pet_conn();
        // 모델 목록은 대화창이 떠 있을 때만 새로 받음 — 켤 때마다 AI 를 띄우지 않게(받아 둔 것은 models.json)
        if let Some(p) = provider.filter(|_| ready && self.main_win.is_visible()) {
            self.refresh_models(p);
        }
    }

    // ---------- 모델 ----------

    /// 이번에 켠 뒤 아직 안 받았으면 한 번 받음
    fn refresh_models(&mut self, p: Provider) {
        if !self.models_fresh.contains(p.id()) {
            self.load_models(p);
        }
    }

    fn load_models(&mut self, p: Provider) {
        if !self.models_loading.insert(p.id()) {
            return;
        }
        let proxy = self.proxy.clone();
        std::thread::spawn(move || {
            let list = agent::list_models(p);
            let _ = proxy.send_event(UserEvent::Models { provider: p, list });
        });
    }

    fn on_models(&mut self, p: Provider, list: Result<agent::ModelList, String>) {
        self.models_loading.remove(p.id());
        match list {
            Ok(l) => {
                log(format!("모델 목록 {}: {}개{}", p.id(), l.models.len(), if l.current.is_empty() { String::new() } else { format!(", 기본 {}", l.current) }));
                self.models.insert(p.id(), l);
                self.models_fresh.insert(p.id());
                agent::save_models(self.models.iter().map(|(k, v)| (*k, v)));
            }
            Err(e) => log(format!("모델 목록을 받지 못했습니다({}): {e}", p.id())),
        }
        self.to_main(json!({ "type": "models", "models": self.models }));
    }

    // ---------- 대화창 ----------

    /// 대화창을 펫 옆에(판이면 마지막으로 누른 펫 옆, 없으면 판 오른쪽 아래 구석)
    fn open_main(&mut self, view: Option<&str>) {
        self.main_drop_at = None;
        let made = self.main_view.is_none();
        if made {
            self.main_ready = false;
            self.main_made_at = Some(Instant::now());
            self.main_want = view.map(str::to_owned);
            self.main_view = Some(new_view(&self.main_win, &mut self._web_ctx, &self.proxy, View::Main, "app.html"));
        }
        if !self.main_win.is_visible() {
            if let Some(r) = self.chat_rect(&self.main_win) {
                platform::set_window_frame(&self.main_win, r);
            }
            self.main_win.set_visible(true);
            for p in Provider::ALL {
                if self.statuses.get(p.id()).is_some_and(Status::usable) {
                    self.refresh_models(p);
                }
            }
        }
        if self.main_win.is_minimized() {
            self.main_win.set_minimized(false);
        }
        self.main_win.set_focus();
        if let Some(v) = view {
            if self.main_ready {
                self.to_main(json!({ "type": "view", "view": v }));
            } else {
                self.main_want = Some(v.to_owned()); // 준비되면 그 화면으로
            }
        }
        self.chat_note();
    }

    /// 대화창 자리(화면 단위): 판이면 마지막으로 누른 펫 옆(없으면 판 오른쪽 아래 구석), 작은 창이면 펫 창 옆
    fn chat_rect(&self, win: &Window) -> Option<Rect> {
        let k = platform::css_factor(win);
        let pet = match (&self.board, self.pet_anchor) {
            (Some(_), Some(a)) => a,
            (Some(ov), None) => Rect::new(ov.work.right() - 140.0 * k, ov.work.bottom() - 120.0 * k, 100.0 * k, 100.0 * k),
            (None, _) => platform::window_frame(&self.pet_win),
        };
        let screens = platform::screens();
        let s = geom::screen_for(&screens, &pet)?;
        let (w, h) = self.main_css();
        // 이미 떠 있는 다른 대화창은 덜 덮게(대화창 여러 개)
        let mut taken: Vec<Rect> = Vec::new();
        if self.main_win.id() != win.id() && self.main_win.is_visible() && !self.main_win.is_minimized() {
            taken.push(platform::window_frame(&self.main_win));
        }
        taken.extend(self.sides.iter().filter(|sd| sd.win.id() != win.id() && !sd.win.is_minimized()).map(|sd| platform::window_frame(&sd.win)));
        Some(geom::beside_free(&pet, (w * k).min(s.work.w), (h * k).min(s.work.h), &s.work, 12.0 * k, &taken).round())
    }

    /// 펫 화면에 대화창이 열린 펫들(그 펫은 돌아다니지 않고 대화창 쪽을 봄)
    fn chat_note(&self) {
        let mut pets: Vec<&str> = Vec::new();
        if self.main_win.is_visible() {
            pets.push(&self.settings.active);
        }
        pets.extend(self.sides.iter().map(|sd| sd.pet.as_str()));
        let first = pets.first().map_or(Value::Null, |p| json!(p));
        self.to_pet(json!({ "type": "chat", "open": !pets.is_empty(), "pet": first, "pets": pets }));
    }

    /// 대화창(대화창 여럿 동시에) 하나 닫기
    fn close_side(&mut self, i: usize) {
        if i < self.sides.len() {
            let sd = self.sides.remove(i);
            sd.win.set_visible(false);
            drop(sd);
            self.chat_note();
        }
    }

    /// 펫 하나만 보는 대화창을 띄움 — 창은 이벤트 루프에서만 만들 수 있어 여기서(side_want)
    fn make_windows(&mut self, target: &EventLoopWindowTarget<UserEvent>) {
        if std::mem::take(&mut self.studio_want) {
            self.open_studio(target);
        }
        // 지우기 창이 떠 있는 동안은 묻지 않음(맨 위 창이라 그 창을 가림 — 이미 떠 있으면 tick 이 접음)
        if let Some(mb) = self.ask_want.take_if(|_| !install::uninstalling()) {
            self.open_ask(target, mb);
        }
        let Some(id) = self.side_want.take() else { return };
        let Some(name) = self.settings.pet(&id).map(|p| p.name.clone()) else { return };
        if self.sides.iter().any(|sd| sd.pet == id) {
            return;
        }
        if self.sides.len() >= SIDE_MAX {
            self.close_side(0);
        }
        let win = new_main_window(target);
        win.set_title(&format!("{name} — {}", config::DISPLAY_NAME));
        let view = new_view(&win, &mut self._web_ctx, &self.proxy, View::Side(win.id()), &format!("app.html?solo={id}"));
        if let Some(r) = self.chat_rect(&win) {
            platform::set_window_frame(&win, r);
        }
        win.set_visible(true);
        win.set_focus();
        log(format!("대화창 하나 더: {name}"));
        self.sides.push(Side { pet: id, win, view, ready: false, focused: true, blur_at: None, composer: None });
        self.chat_note();
    }

    /// 기본 펫 업데이트를 시작할까요? 작은 창(ask.html) — 받을 양(MB)과 [시작]·[나중에]. 한 번 답하면 닫힘
    fn open_ask(&mut self, target: &EventLoopWindowTarget<UserEvent>, mb: u64) {
        if self.ask.is_some() {
            return;
        }
        let win = WindowBuilder::new()
            .with_title(lang::tf("기본 펫 업데이트 — {app}", &[("app", &lang::t(config::DISPLAY_NAME))]))
            .with_window_icon(window_icon())
            .with_visible(false)
            .with_resizable(false)
            .with_minimizable(false)
            .with_maximizable(false)
            .with_always_on_top(true)
            .with_inner_size(LogicalSize::new(400.0, 236.0))
            .build(target);
        let win = match win {
            Ok(w) => w,
            Err(e) => {
                log(format!("기본 펫 업데이트 창을 만들지 못했어요: {e}"));
                official::answer(false);
                return;
            }
        };
        let view = new_view(&win, &mut self._web_ctx, &self.proxy, View::Side(win.id()), &format!("ask.html?mb={mb}"));
        // 화면 가운데에(제목 줄까지 합친 바깥 크기로 — 안쪽 크기로 맞추면 단추가 아래에 붙음. 위치만 옮기고 크기는 그대로)
        if let Some(s) = platform::screens().into_iter().next() {
            let u = (win.scale_factor() / platform::css_factor(&win)).max(0.01);
            let o = win.outer_size();
            let (w, h) = (f64::from(o.width) / u, f64::from(o.height) / u);
            platform::set_window_pos(&win, (s.work.x + (s.work.w - w) / 2.0).max(s.work.x), (s.work.y + (s.work.h - h) / 2.0).max(s.work.y));
        }
        win.set_visible(true);
        win.set_focus();
        log(format!("기본 펫 업데이트 묻기 창 엶 — 받을 양 {mb} MB"));
        self.ask = Some((win, view));
    }

    /// 펫 만들기 창: 운영 중인 공방 화면(site/) 그대로 — AI 는 media.rs 가 그 사람 AI 로 넘김. 다 만든 펫은 공방의 [앱으로 보내기]로 바로 바탕화면에
    fn open_studio(&mut self, target: &EventLoopWindowTarget<UserEvent>) {
        if self.studio.is_none() {
            let win = WindowBuilder::new()
                .with_title(lang::tf("펫 만들기 — {app}", &[("app", &lang::t(config::DISPLAY_NAME))]))
                .with_window_icon(window_icon())
                .with_visible(false)
                .with_inner_size(LogicalSize::new(1280.0, 860.0))
                .with_min_inner_size(LogicalSize::new(720.0, 560.0))
                .build(target);
            let win = match win {
                Ok(w) => w,
                Err(e) => {
                    log(format!("펫 만들기 창을 만들지 못했어요: {e}"));
                    return;
                }
            };
            let view = new_view(&win, &mut self._web_ctx, &self.proxy, View::Side(win.id()), "studio/index.html");
            log("펫 만들기 창 엶");
            self.studio = Some((win, view));
        }
        if let Some((w, _)) = &self.studio {
            w.set_visible(true);
            self.studio_hidden(false);
            if w.is_minimized() {
                w.set_minimized(false);
            }
            w.set_focus();
        }
    }

    /// 펫 만들기 창을 숨겼다·보였다고 페이지에 알림 — 창만 숨기면 윈도우 웹 화면은 숨은 줄 모르고 앱을 끌 때까지 매 프레임 그림.
    /// 웹 화면까지 숨기면(set_visible) 만들던 일(영상에서 칸 뽑기)이 멈출 수 있어, 페이지가 그리기만 멈추고 하던 일은 이어 감
    fn studio_hidden(&self, on: bool) {
        if let Some((_, v)) = &self.studio {
            let _ = v.evaluate_script(&format!("window.appHidden && window.appHidden({on})"));
        }
    }

    /// 대화창 여럿 동시에 켜기·끄기(끄면 더 띄운 창을 닫음)
    fn set_chat_many(&mut self, on: bool) {
        self.settings.chat_many = on;
        self.settings.save();
        if !on {
            while !self.sides.is_empty() {
                self.close_side(0);
            }
        }
        self.to_main(json!({ "type": "settings", "settings": self.settings_json() }));
    }

    /// 마우스 무시
    fn set_mouse_ignore(&mut self, on: bool) {
        let changed = self.settings.mouse_ignore != on;
        self.settings.mouse_ignore = on;
        self.settings.save();
        self.menu.mouse_ignore.set_checked(on);
        if changed {
            log(format!("마우스 무시: {}", if on { "켬" } else { "끔" }));
            self.apply_mouse_ignore(true);
        }
        self.to_main(json!({ "type": "settings", "settings": self.settings_json() }));
    }

    /// 켜면 펫 창 전체가 마우스를 통과시킴(맥·윈도우 모두 창 통과) — 펫을 눌러도 아래 프로그램이 눌림. 끄면 원래대로:
    /// 맥 판은 평소처럼 마우스가 펫에 올 때만 받고, 윈도우 판(창 모양)·작은 창은 통과를 끔
    fn apply_mouse_ignore(&mut self, changed: bool) {
        let on = self.settings.mouse_ignore;
        if on {
            if let Err(e) = self.pet_win.set_ignore_cursor_events(true) {
                log(format!("마우스 무시를 켜지 못함: {e}"));
            }
            if let Some(ov) = self.board.as_mut() {
                ov.capture = false;
                ov.mouse_last = None;
            }
            self.to_pet(json!({ "type": "pointer", "inside": false }));
            self.to_pet(json!({ "type": "mouse" }));
        } else if changed {
            if self.board.is_some() && !platform::SHAPE_CLICKS {
                if let Some(ov) = self.board.as_mut() {
                    ov.poll_at = Instant::now();
                }
            } else {
                let _ = self.pet_win.set_ignore_cursor_events(false);
                platform::refresh_frame(&self.pet_win);
            }
        }
        self.to_pet(json!({ "type": "mouse_ignore", "on": on }));
    }

    /// 대화창 크기(CSS px): 사람이 맞춘 크기, 없으면 기본
    fn main_css(&self) -> (f64, f64) {
        match self.settings.main_size {
            Some((w, h)) if w.is_finite() && h.is_finite() => (w.clamp(560.0, 4000.0), h.clamp(440.0, 4000.0)),
            _ => MAIN_CSS,
        }
    }

    fn hide_main(&mut self) {
        self.main_win.set_visible(false);
        self.main_focused = false;
        // 웹뷰는 0.4초 뒤 없앰 — 그사이 페이지가 저장 전 고침(펫 설정·기억)을 보내고 쓰던 글·스크롤 자리를 맡김(main_keep)
        if self.main_view.is_some() {
            self.to_main(json!({ "type": "closing" }));
            self.main_drop_at = Some(Instant::now() + Duration::from_millis(400));
        }
        self.chat_note();
    }

    /// 닫은 대화창 웹뷰를 없앰. 새 펫 만들기 창·예약 고치기처럼 쓰던 칸이 열려 있으면(hold) 예전처럼 숨겨 두기만
    fn drop_main_view(&mut self) {
        if self.main_win.is_visible() || self.main_view.is_none() || self.main_keep.get("hold").and_then(Value::as_bool).unwrap_or(false) {
            return;
        }
        self.main_view = None;
        self.main_ready = false;
        self.main_made_at = None;
        self.main_composer = None;
        log("대화창 웹 화면을 내려놓음");
    }

    /// 대화창에서 볼 펫을 바꿈
    fn select(&mut self, id: &str) {
        if self.settings.pet(id).is_none() || self.settings.active == id {
            return;
        }
        self.settings.active = id.to_owned();
        self.settings.save();
        self.send_pets();
        self.send_history(id);
        if self.main_win.is_visible() {
            self.chat_note();
        }
        if self.board.is_none() {
            self.pet_init();
        }
    }

    /// 펫을 눌렀을 때: 그 펫 대화창이 앞에 있으면 닫고, 아니면 그 펫으로 열기
    fn on_pet_click(&mut self, id: &str) {
        self.chat_for(id, true);
    }

    /// 그 펫 대화창을 엶(toggle: 이미 앞에 있으면 닫음). 대화창이 다른 펫을 보고 있으면 대화창이 이 펫 옆으로 옮겨 오고
    /// (대화창은 누른 펫 곁에), 여럿 동시에를 켰으면 이 펫 대화창을 하나 더
    fn chat_for(&mut self, id: &str, toggle: bool) {
        if self.launch(id) {
            return; // 아이콘 펫: 누르면 연다
        }
        if let Some(i) = self.sides.iter().position(|sd| sd.pet == id) {
            let sd = &self.sides[i];
            let front = sd.focused || sd.blur_at.is_some_and(|t| t.elapsed() < Duration::from_millis(400));
            if toggle && front {
                self.close_side(i);
            } else {
                if sd.win.is_minimized() {
                    sd.win.set_minimized(false);
                }
                sd.win.set_focus();
            }
            return;
        }
        let open = self.main_win.is_visible();
        let was_front = self.main_focused || self.main_blur_at.is_some_and(|t| t.elapsed() < Duration::from_millis(400));
        if open && self.settings.active == id {
            if toggle && was_front {
                self.hide_main();
                return;
            }
        } else if open && self.settings.chat_many && self.settings.pet(id).is_some() {
            self.side_want = Some(id.to_owned());
            return;
        }
        let moving = open && self.settings.active != id;
        self.select(id);
        if moving {
            if let Some(r) = self.chat_rect(&self.main_win) {
                platform::set_window_frame(&self.main_win, r);
            }
        }
        let view = click_view(self.settings.setup_seen, self.connected(), self.statuses.len() >= Provider::ALL.len());
        self.open_main(view);
    }

    fn set_pet_hidden(&mut self, hidden: bool) {
        self.settings.pet_hidden = hidden;
        self.show_pet();
        self.menu.set_hidden(hidden);
    }

    /// 펫 창 보이기 = 사람이 숨기지 않았고, 전체 화면 때문에 숨은 것도 아님.
    /// 윈도우: 웹 화면에도 알림 — 창만 숨기면 숨은 줄 모르고 게임·영상 뒤에서 펫이 계속 돌았음(가상 윈도우). 맥은 창만 숨겨도 앎
    fn show_pet(&self) {
        let shown = !self.settings.pet_hidden && !self.fs_hidden;
        if cfg!(windows) && shown {
            let _ = self.pet_view.set_visible(true); // 창보다 먼저(빈 창이 먼저 보이지 않게)
        }
        self.pet_win.set_visible(shown);
        if cfg!(windows) && !shown {
            let _ = self.pet_view.set_visible(false);
        }
    }

    /// 펫이 있는 모니터에 전체 화면 프로그램(게임·영상·발표)이 떴는지 보고, 설정대로 숨기거나 맨 위로
    fn fullscreen_check(&mut self) {
        let c = platform::window_frame(&self.pet_win).center();
        let covered = platform::fullscreen_screens().iter().any(|r| r.contains(c));
        if covered != self.fs_covered {
            self.fs_covered = covered;
            log(if covered { "전체 화면 프로그램이 떠 있음" } else { "전체 화면 끝" });
            if covered && self.settings.fullscreen_show {
                self.pet_win.set_always_on_top(true); // 그 프로그램보다 위로 다시
            }
        }
        let hide = covered && !self.settings.fullscreen_show;
        if hide != self.fs_hidden {
            self.fs_hidden = hide;
            self.show_pet();
        }
    }

    /// 펫끼리 어울리기·먼저 말 걸기 바꿈 → 저장하고 펫 화면·대화창에
    fn set_prefs(&mut self) {
        self.settings.save();
        log(format!("펫끼리 어울리기 {} · 먼저 말 걸기 {}", on_off(self.settings.social), on_off(self.settings.care)));
        self.to_pet(json!({ "type": "prefs", "social": self.settings.social, "care": self.settings.care }));
        self.to_main(json!({ "type": "settings", "settings": self.settings_json() }));
    }

    /// 키보드·마우스가 마지막으로 움직인 뒤 지난 시간으로 "쉬지 않고 이어 일한 시간"을 셈(5분 넘게 없으면 쉰 것) → 펫 화면에.
    /// 누른 키·자리는 보지 않음(지난 시간만). 쉬자·응원·놀아 줘는 펫 화면이 정함
    fn presence(&mut self, now: Instant) {
        let Some(idle) = platform::idle_secs() else { return };
        if idle >= BREAK_IDLE {
            if let Some(t) = self.active_since.take() {
                log(format!("쉬는 중으로 봄(키보드·마우스 {}분 없음, 그 전 {}분 이어 일함)", (idle / 60.0).round(), (now.duration_since(t).as_secs_f64() / 60.0 - idle / 60.0).max(0.0).round()));
            }
        } else if self.active_since.is_none() {
            self.active_since = Some(now);
            log("이어 일한 시간 새로 셈");
        }
        let active = self.active_since.map_or(0, |t| now.duration_since(t).as_secs());
        let shown = !self.settings.pet_hidden && !self.fs_hidden;
        self.to_pet(json!({ "type": "presence", "idle": idle.round() as u64, "active": active, "shown": shown }));
    }

    /// 펫 크기(%) — 판이면 페이지가 다시 놓고, 작은 창이면 창도 그 크기로(발 자리는 그대로)
    /// 고른 노력을 그 모델이 고를 수 있을 때만 넘김(못 고르는 모델이면 빼고 그 모델 기본). 모델 목록을 아직 모르면 그대로
    fn effort_for(&self, provider: Provider, model: Option<&str>, effort: Option<String>) -> Option<String> {
        let e = effort?;
        match self.models.get(provider.id()).and_then(|l| l.efforts_of(model)) {
            Some(list) if !list.iter().any(|x| *x == e) => {
                log(format!("노력 {e} 은(는) {} 모델이 고를 수 없어 그 모델 기본으로", model.unwrap_or("기본")));
                None
            }
            _ => Some(e),
        }
    }

    /// 모든 펫 크기(%) — 앱 전체 크기를 바꾸고 펫마다 따로 정한 크기도 지움(트레이·설정창·펫 메뉴 [모든 펫] 모두 이 길).
    /// 따로 정한 펫이 그대로 남으면 "모든 펫이 이 크기"가 거짓이 됨
    fn set_pet_size(&mut self, size: u32) {
        let size = size.clamp(config::PET_SIZE_MIN, config::PET_SIZE_MAX);
        let own = self.settings.pets.iter().filter(|p| p.size != 0).count();
        if size == self.settings.pet_size && own == 0 {
            return;
        }
        self.settings.pet_size = size;
        for p in self.settings.pets.iter_mut() {
            p.size = 0;
        }
        self.settings.save();
        self.menu.set_size(size);
        log(if own > 0 { format!("펫 크기 {size}% (따로 정한 {own}마리도 같이)") } else { format!("펫 크기 {size}%") });
        if own > 0 {
            self.send_pets();
        }
        if self.board.is_none() {
            self.resize_pet(self.small_css());
        }
        self.pet_init();
        self.to_main(json!({ "type": "settings", "settings": self.settings_json() }));
    }

    /// 펫 하나 크기(%) — 0 이면 앱 전체 크기를 따름. 저장하고 펫 화면을 다시 깖(그 펫 자리·바닥·게임 모드 충돌판이 새 크기로)
    fn set_one_pet_size(&mut self, id: &str, size: u32) {
        let size = if size == 0 { 0 } else { size.clamp(config::PET_SIZE_MIN, config::PET_SIZE_MAX) };
        let Some(p) = self.settings.pet_mut(id) else { return };
        if p.size == size {
            return;
        }
        p.size = size;
        let name = p.name.clone();
        self.settings.save();
        log(format!("펫 {name} 크기 {}", if size == 0 { "모든 펫 크기 따름".to_owned() } else { format!("{size}%") }));
        self.send_pets();
        if self.board.is_none() {
            self.resize_pet(self.small_css());
        }
        self.pet_init();
        self.to_main(json!({ "type": "settings", "settings": self.settings_json() }));
    }

    fn set_fullscreen_show(&mut self, on: bool) {
        self.settings.fullscreen_show = on;
        self.settings.save();
        self.menu.fullscreen.set_checked(on);
        platform::set_over_fullscreen(&self.pet_win, on);
        self.fs_covered = false; // 다음 살핌에서 새로 맞춤
        self.fullscreen_check();
        self.to_main(json!({ "type": "settings", "settings": self.settings_json() }));
    }

    // ---------- 말로 부르기 ----------

    fn voice_start(&mut self) {
        if self.voice.is_some() {
            return;
        }
        if self.settings.voice_reply && self.settings.pets.iter().any(|p| !p.is_icon() && !p.voice_off && tts::needs_model(&voice_of(p))) {
            self.tts_ensure(); // 소리 대답에 쓸 목소리도 함께 받아 둠
        }
        let p = self.proxy.clone();
        self.voice_state = voice::State::Loading;
        self.voice = Some(voice::Voice::start(move |e| {
            let _ = p.send_event(UserEvent::Voice(e));
        }));
    }

    /// 언어 고르기(빈 값 = 운영체제 따라가기) — 듣는 말이 바뀌면 말로 부르기를 다시 켜서 그 말로 들음
    fn set_lang(&mut self, code: &str) {
        let code = code.trim();
        let code = if code == "auto" { "" } else { code };
        if !lang::valid_choice(code) || self.settings.lang == code {
            return;
        }
        let before = lang::voice();
        let ui_before = lang::ui();
        self.settings.lang = code.to_owned();
        self.settings.save();
        lang::set_choice(code);
        let now = lang::voice();
        log(format!("언어: {} → 지금 {now}", if code.is_empty() { "운영체제 따라가기" } else { code }));
        if before != now && self.voice.is_some() {
            self.voice = None; // 앞 실이 끝나면 새 실이 그 말로 다시 들음(같은 모델 파일)
            self.listen_close("off", "");
            self.voice_start();
        }
        if ui_before != lang::ui() {
            return self.reload_ui();
        }
        self.to_main(json!({ "type": "settings", "settings": self.settings_json() }));
    }

    /// 화면 글자 말이 바뀜(설정 › 언어로 한국어 ↔ 그 밖) — 열린 화면을 다시 불러 그 말로(다시 켤 일 없게).
    /// 대화창은 앱 설정 서랍을 다시 열어 둠(main_keep relang). 트레이·메뉴 글자도 바꿈
    fn reload_ui(&mut self) {
        log(format!("화면 글자 말 → {} — 열린 화면을 다시 불러옴", lang::ui()));
        self.menu.relabel(self.settings.pet_hidden);
        self.reload_pet();
        if let Some(v) = &self.main_view {
            if !self.main_keep.is_object() {
                self.main_keep = json!({});
            }
            if let Some(o) = self.main_keep.as_object_mut() {
                o.insert("relang".into(), json!(true));
                o.insert("sheet".into(), json!("app"));
            }
            self.main_ready = false;
            let _ = v.evaluate_script("location.reload()");
        }
        for sd in &mut self.sides {
            sd.ready = false;
            let _ = sd.view.evaluate_script("location.reload()");
        }
        if let Some((w, v)) = &self.studio {
            w.set_title(&lang::tf("펫 만들기 — {app}", &[("app", &lang::t(config::DISPLAY_NAME))]));
            let _ = v.evaluate_script("location.reload()");
        }
        self.main_win.set_title(lang::t(config::DISPLAY_NAME));
    }

    fn set_voice(&mut self, on: bool) {
        self.settings.voice = on;
        self.settings.save();
        self.menu.voice.set_checked(on);
        log(if on { "말로 부르기 켬" } else { "말로 부르기 끔" });
        if on {
            self.voice_start();
        } else {
            self.voice = None;
            self.voice_state = voice::State::Off;
            self.listen_close("off", "");
        }
        self.to_main(json!({ "type": "settings", "settings": self.settings_json() }));
    }

    fn on_voice(&mut self, e: voice::Event) {
        if self.voice.is_none() {
            return; // 끈 뒤 늦게 온 것
        }
        match e {
            voice::Event::State(s) => {
                if s == voice::State::Listening && self.voice_state != s {
                    log("말로 부르기 듣는 중");
                }
                self.voice_state = s;
                self.to_main(json!({ "type": "settings", "settings": self.settings_json() }));
            }
            voice::Event::Heard(text) => self.voice_heard(text),
            voice::Event::Speech(on) => self.voice_speech(on),
            voice::Event::SpeakFail(pet, why) => {
                if !self.voice_told {
                    self.voice_told = true;
                    self.to_pet(json!({ "type": "say", "pet": pet, "text": why, "ms": 9000 }));
                }
            }
        }
    }

    /// 한 마디 — 펫 이름이 불렸으면 그 펫에게, 이름만 불렸으면 듣는 표시를 띄우고 다음 말을 기다림. 그 밖의 말은 버림
    fn voice_heard(&mut self, text: String) {
        // 말로 부르기를 끈 펫은 이름을 비워 못 듣게
        let names: Vec<String> = self.settings.pets.iter().map(|p| if p.call_off { String::new() } else { p.name.clone() }).collect();
        let now = Instant::now();
        match voice::wake(&text, &names) {
            Some((i, rest)) => {
                let (id, name) = (self.settings.pets[i].id.clone(), self.settings.pets[i].name.clone());
                if self.settings.pets[i].is_icon() {
                    log(format!("말로 부름: {name}(아이콘 펫 — 엶)"));
                    self.listen_close("off", "");
                    self.launch(&id);
                    return;
                }
                if rest.chars().filter(|c| c.is_alphanumeric()).count() < 2 {
                    log(format!("말로 부름: {name}(이름만)"));
                    if self.runs.contains_key(&id) {
                        self.listen_close("off", "");
                        self.to_pet(json!({ "type": "say", "pet": id, "text": lang::t("지금 하던 일 끝나면 다시 불러 줘"), "ms": 5000 }));
                    } else {
                        self.listen_open(&id, lang::t("응? 말해 줘"), 0);
                    }
                    return;
                }
                if self.voice_wait.as_ref().is_some_and(|l| l.pet != id) {
                    self.listen_close("off", "");
                }
                self.voice_to(&id, rest);
            }
            None => {
                let Some(l) = self.voice_wait.as_ref() else { return };
                if now < l.until || l.hearing {
                    let id = l.pet.clone();
                    self.voice_to(&id, text);
                } else {
                    self.listen_close("off", "");
                }
            }
        }
    }

    /// 불린 펫에게 한 말 — 다른 펫을 부르기만 하는 말("멍키 불러 줘")이면 AI 를 거치지 않고 바로, 아니면 그 펫 AI 에게
    fn voice_to(&mut self, id: &str, text: String) {
        let names: Vec<String> = self.settings.pets.iter().map(|p| if p.id == id { String::new() } else { p.name.clone() }).collect();
        if let Some(j) = voice::relay(&text, &names) {
            let to = self.settings.pets[j].name.clone();
            log(format!("말로 부름: {} → {to} 부르기", self.settings.pet(id).map(|p| p.name.as_str()).unwrap_or("")));
            self.listen_close("got", &text);
            if let Called::Now(Err(why)) = self.pet_call(id, &to, "") {
                self.to_pet(json!({ "type": "say", "pet": id, "text": why, "ms": 6000 }));
            }
            return;
        }
        self.voice_ask(id, text);
    }

    /// 듣는 표시 띄우기 — 그동안(말하는 중이면 끝날 때까지) 이름 없이 한 말도 이 펫에게. delay: 화면에서 늦게 띄울 몫(다른 펫 말 뒤)
    fn listen_open(&mut self, id: &str, line: &str, delay_ms: u64) {
        if self.voice_wait.as_ref().is_some_and(|l| l.pet != id) {
            self.listen_close("off", "");
        }
        let until = Instant::now() + VOICE_WAIT + Duration::from_millis(delay_ms);
        self.voice_wait = Some(Listen { pet: id.to_owned(), until, hearing: false });
        self.to_pet(json!({ "type": "listen", "pet": id, "state": "wait", "text": line, "ms": VOICE_WAIT.as_millis() as u64, "delay": delay_ms }));
    }

    /// 듣는 표시 거두기: off(그냥) · got(알아들은 말을 보이며)
    fn listen_close(&mut self, state: &str, heard: &str) {
        if let Some(l) = self.voice_wait.take() {
            self.to_pet(json!({ "type": "listen", "pet": l.pet, "state": state, "text": heard }));
        }
    }

    /// 말소리가 들리기 시작함·끝났는데 못 알아들음 — 듣는 중이면 표시를 맞춤
    fn voice_speech(&mut self, on: bool) {
        let now = Instant::now();
        let Some(l) = self.voice_wait.as_mut() else { return };
        if on {
            if l.hearing || now >= l.until {
                return;
            }
            l.hearing = true;
            l.until = now + Duration::from_secs(25); // 한 마디 최대 20초 + 알아듣기
            let pet = l.pet.clone();
            self.to_pet(json!({ "type": "listen", "pet": pet, "state": "hear" }));
        } else if l.hearing {
            l.hearing = false;
            l.until = now + Duration::from_secs(5);
            let pet = l.pet.clone();
            self.to_pet(json!({ "type": "listen", "pet": pet, "state": "wait", "text": lang::t("잘 못 들었어요. 다시 말해 줘"), "ms": 5000 }));
        }
    }

    fn voice_ask(&mut self, id: &str, text: String) {
        let name = self.settings.pet(id).map(|p| p.name.clone()).unwrap_or_default();
        if self.runs.contains_key(id) {
            self.listen_close("off", "");
            self.to_pet(json!({ "type": "say", "pet": id, "text": lang::t("지금 하던 일 끝나면 다시 불러 줘"), "ms": 5000 }));
            return;
        }
        log(format!("말로 부름: {name} · {}자", text.chars().count()));
        if self.voice_wait.as_ref().is_some_and(|l| l.pet == id) {
            self.listen_close("got", &text);
        } else {
            self.to_pet(json!({ "type": "listen", "pet": id, "state": "got", "text": text }));
        }
        self.voice_runs.insert(id.to_owned());
        self.ask(id, Ask::Chat(text));
        if !self.runs.contains_key(id) {
            self.voice_runs.remove(id); // 연결이 없어 시작 못 함
        }
    }

    /// 말로 시킨 일의 대답 앞부분을 소리로
    fn voice_reply(&mut self, id: &str, idx: usize) {
        if !self.settings.voice_reply || self.settings.pet(id).is_some_and(|p| p.voice_off) {
            return;
        }
        let Some(mute) = self.voice.as_ref().map(voice::Voice::mute_flag) else { return };
        let text = voice::speakable(&self.hist(id).get(idx).map(|m| m.text.clone()).unwrap_or_default());
        let v = self.settings.pet(id).map(voice_of).unwrap_or_else(|| tts::SYSTEM.into());
        if tts::needs_model(&v) {
            self.tts_ensure(); // 아직 없으면 이번엔 컴퓨터 목소리, 받은 뒤부터 새 목소리
        }
        let (p, pet) = (self.proxy.clone(), id.to_owned());
        voice::speak(text, v, pet.clone(), voice::Kind::Reply, mute, move |why| {
            let _ = p.send_event(UserEvent::Voice(voice::Event::SpeakFail(pet, why)));
        });
    }

    // ---------- 목소리(tts.rs) ----------

    fn tts_ensure(&self) {
        let p = self.proxy.clone();
        tts::ensure(move || {
            let _ = p.send_event(UserEvent::Tts(None));
        });
    }

    /// 펫 목소리 바꾸기 — 바꾸면 바로 들려줌
    fn pet_voice(&mut self, id: &str, v: &str) {
        if !tts::valid_voice(v) {
            return;
        }
        let Some(p) = self.settings.pet_mut(id) else { return };
        p.voice = v.to_owned();
        log(format!("펫 목소리 {}: {v}", p.name));
        self.settings.save();
        self.send_pets();
        self.voice_try(id, v);
    }

    /// 들어 보기 — 목소리를 아직 안 받았으면 받기 시작하고, 다 받으면 들려줌
    fn voice_try(&mut self, id: &str, v: &str) {
        let Some(p) = self.settings.pet(id) else { return };
        let v = if tts::valid_voice(v) { v.to_owned() } else { voice_of(p) };
        if tts::needs_model(&v) && !tts::ready() {
            self.tts_try = Some((id.to_owned(), v));
            self.tts_ensure();
            self.to_main(json!({ "type": "settings", "settings": self.settings_json() }));
            return;
        }
        // 들어 보기 글도 앱 언어로(운영체제 따라가기) — 한국어는 받침에 맞춰
        let text = lang::sample(&lang::voice(), &p.name)
            .unwrap_or_else(|| format!("안녕하세요, 저는 {}{}. 이 목소리로 대답할게요.", p.name, if has_batchim(&p.name) { "이에요" } else { "예요" }));
        let mute = self.voice.as_ref().map(voice::Voice::mute_flag).unwrap_or_default();
        let px = self.proxy.clone();
        voice::speak(text, v, id.to_owned(), voice::Kind::Try, mute, move |why| {
            let _ = px.send_event(UserEvent::Tts(Some(why)));
        });
    }

    fn on_tts(&mut self, fail: Option<String>) {
        if let Some(why) = fail {
            self.to_main(json!({ "type": "toast", "text": why }));
            return;
        }
        self.to_main(json!({ "type": "settings", "settings": self.settings_json() }));
        if tts::ready() {
            if let Some((id, v)) = self.tts_try.take() {
                self.voice_try(&id, &v);
            }
        }
    }

    fn set_names(&mut self, on: bool) {
        self.settings.names = on;
        self.settings.save();
        self.menu.names.set_checked(on);
        self.to_pet(json!({ "type": "names", "on": on }));
        self.to_main(json!({ "type": "settings", "settings": self.settings_json() }));
    }

    fn set_wander(&mut self, on: bool) {
        self.settings.wander = on;
        self.settings.save();
        self.menu.wander.set_checked(on);
        self.pet_init();
        self.to_main(json!({ "type": "settings", "settings": self.settings_json() }));
    }

    // ---------- 펫 만들기·고치기·보내기 ----------

    fn pet_save(&mut self, v: &Value) {
        let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
        let provider = Provider::from_id(&s("provider")).map(|p| p.id().to_owned()).unwrap_or_default();
        let model: String = s("model").trim().chars().take(120).collect();
        let id = s("pet");
        let mut note: Option<String> = None;
        let mut icon_changed = false;
        // 열 것은 이미 맡은 것이거나 사람이 고르기 창에서 고른 것만(화면이 보낸 경로를 그대로 믿지 않음)
        let open = s("open").trim().to_owned();
        if !open.is_empty() && self.settings.pet(&id).is_none_or(|p| p.open.trim() != open) && !self.picked.contains(&open) {
            log("펫 저장 안 함: 고르지 않은 것을 열 것으로 보냄");
            self.to_main(json!({ "type": "toast", "text": lang::t("열 프로그램·폴더나 웹사이트를 골라 주세요") }));
            return;
        }
        let id = if let Some(p) = self.settings.pet_mut(&id) {
            let before = p.provider.clone();
            p.character = config::valid_character(&s("character"));
            p.set_name(&s("name"));
            // 펫 폴더 이름 = 펫 이름(0.9.66) — 이름을 바꾸면 폴더도. 켜 둔 AI 는 예전 폴더를 쥐고 있어 끔(다음 말부터 새 폴더)
            if let Some((old, _)) = home::pet_renamed(&p.id, &p.name) {
                agent::drop_warm(&old);
            }
            p.persona = s("persona").trim().chars().take(2000).collect();
            if p.is_icon() && !open.is_empty() && open != p.open {
                p.open = open;
                icon_changed = true;
            }
            if !provider.is_empty() && !p.is_icon() {
                if before != provider && !before.is_empty() {
                    let label = Provider::from_id(&provider).map_or("AI", Provider::label);
                    note = Some(lang::tf("이제 {label} 가 답해요. 기억과 앞 대화는 그대로 이어져요.", &[("label", &label)]));
                }
                p.provider = provider.clone();
                set_model(p, &provider, &model);
            }
            log(format!("펫 고침: {} ({}, {})", p.name, p.character, if p.provider.is_empty() { "AI 자동" } else { &p.provider }));
            p.id.clone()
        } else {
            let mut p = Pet::new(&s("name"), &s("character"), &s("persona"), &provider);
            if !open.is_empty() {
                // 아이콘 펫: AI 없이 누르면 여는 것만(예약·회고도 없음)
                p.open = open;
                p.provider.clear();
                p.persona.clear();
                p.schedules.clear();
                icon_changed = true;
            } else if !provider.is_empty() {
                set_model(&mut p, &provider, &model);
            }
            home::note_pet(&p.id, &p.name); // 폴더 이름을 펫 이름으로
            let _ = std::fs::create_dir_all(config::pet_dir(&p.id));
            log(format!("펫 추가: {} ({}) — 이제 {}마리", p.name, p.character, self.settings.pets.len() + 1));
            let id = p.id.clone();
            self.histories.insert(id.clone(), Vec::new());
            self.settings.pets.push(p);
            id
        };
        self.settings.active = id.clone();
        self.settings.save();
        if icon_changed {
            self.make_icon(&id);
        }
        if let Some(n) = note {
            self.push(&id, Msg { role: "note".into(), text: n, ok: true, at: now_secs(), ..Default::default() });
        }
        self.after_pets_change();
        self.send_history(&id);
    }

    /// 펫 지우기(펫 설정 [이 펫 지우기] — 예전 이름 '보내기') — 폴더는 `지운 펫` 으로 옮겨 둠(되살릴 수 있게). 마지막 한 마리는 못 지움
    fn pet_delete(&mut self, id: &str) {
        if self.settings.pets.len() <= 1 {
            self.to_main(json!({ "type": "toast", "text": lang::t("마지막 펫은 지울 수 없어요") }));
            return;
        }
        let Some(i) = self.settings.pets.iter().position(|p| p.id == id) else { return };
        if let Some(r) = self.runs.remove(id) {
            r.job.stop();
        }
        agent::drop_warm(&config::pet_dir(id));
        voice::hush(id);
        self.queue.retain(|(p, _)| p != id);
        self.histories.remove(id);
        self.dirty.remove(id);
        if let Some(j) = self.sides.iter().position(|sd| sd.pet == id) {
            self.close_side(j);
        }
        let p = self.settings.pets.remove(i);
        self.settings.spots.remove(id);
        let to = config::retire_pet(id);
        log(format!("펫 지움: {} → {}", p.name, to.as_ref().map(|t| t.display().to_string()).unwrap_or_else(|| "폴더 없음".into())));
        self.settings.fix_active();
        self.settings.save();
        self.after_pets_change();
        let a = self.settings.active.clone();
        self.send_history(&a);
        self.to_main(json!({ "type": "toast", "text": lang::tf("{name}{j_eul} 지웠어요", &[("name", &p.name), ("j_eul", &josa(&p.name, "을", "를"))]) }));
    }

    /// 펫마다 끄기(먼저 말 걸기·어울리기·소리 대답) — 바꾼 것만
    fn pet_flags(&mut self, id: &str, v: &Value) {
        let Some(p) = self.settings.pet_mut(id) else { return };
        let flag = |k: &str| v.get(k).and_then(Value::as_bool);
        if let Some(on) = flag("care") {
            p.care_off = !on;
        }
        if let Some(on) = flag("social") {
            p.social_off = !on;
        }
        if let Some(on) = flag("voice_reply") {
            p.voice_off = !on;
        }
        if let Some(on) = flag("call") {
            p.call_off = !on;
        }
        if let Some(on) = flag("fight") {
            p.fight_off = !on;
        }
        log(format!(
            "펫 습관 {}: 먼저 말 걸기 {} · 어울리기 {} · 말로 부르기 {} · 소리 대답 {} · 파이팅 {}",
            p.name,
            on_off(!p.care_off),
            on_off(!p.social_off),
            on_off(!p.call_off),
            on_off(!p.voice_off),
            on_off(!p.fight_off)
        ));
        self.settings.save();
        self.send_pets();
        self.pet_init();
    }

    /// 게임 모드에서 쓸 동작 하나 정하기.
    /// slot = config::GAME_SLOTS 하나, motion = 그 캐릭터의 동작 이름(비면 자동 — 앱이 고름). 바꾸면 바로 화면의 펫에
    fn pet_game(&mut self, id: &str, v: &Value) {
        let Some(p) = self.settings.pet_mut(id) else { return };
        let Some(slot) = v.get("slot").and_then(Value::as_str).filter(|s| config::GAME_SLOTS.contains(s)) else { return };
        let motion = v.get("motion").and_then(Value::as_str).unwrap_or("").trim();
        if motion.is_empty() {
            p.game.remove(slot);
        } else if config::valid_motion(motion) {
            p.game.insert(slot.to_owned(), motion.to_owned());
        } else {
            return;
        }
        log(format!("펫 {} 게임 동작: {slot} → {}", p.name, if motion.is_empty() { "자동" } else { motion }));
        self.settings.save();
        self.send_pets();
        self.pet_init();
    }

    /// 아이콘 펫 옆 아이콘의 크기·자리·숨김(바꾸면 바로 화면에)
    fn pet_icon(&mut self, id: &str, v: &Value) {
        let Some(p) = self.settings.pet_mut(id) else { return };
        if let Some(n) = v.get("size").and_then(Value::as_u64) {
            p.icon_size = clamp_icon_size(n);
        }
        if let Some(s) = v.get("pos").and_then(Value::as_str) {
            p.icon_pos = valid_icon_pos(s).to_owned();
        }
        if let Some(h) = v.get("hidden").and_then(Value::as_bool) {
            p.icon_hidden = h;
        }
        log(format!("아이콘 펫 {} 아이콘: 크기 {}% · 자리 {} · {}", p.name, icon_size(p), if p.icon_pos.is_empty() { "자동" } else { &p.icon_pos }, if p.icon_hidden { "숨김" } else { "보임" }));
        self.settings.save();
        self.send_pets();
        self.pet_init();
    }

    /// 아이콘 펫이 열 것 고르기(프로그램·파일 또는 폴더) → 대화창에 경로·이름·그림
    fn pick_open(&mut self, folder: bool) {
        let d = rfd::FileDialog::new().set_title(if folder { lang::t("열 폴더 고르기") } else { lang::t("열 프로그램·파일 고르기") });
        #[cfg(target_os = "macos")]
        let d = if folder { d } else { d.set_directory("/Applications") };
        let picked = if folder { d.pick_folder() } else { d.pick_file() };
        self.main_win.set_focus();
        let Some(path) = picked else { return };
        // 웹사이트 바로가기 파일(.url·.webloc)을 고르면 그 안의 주소로
        if path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("url") || e.eq_ignore_ascii_case("webloc")) {
            if let Some(url) = std::fs::read(&path).ok().and_then(|b| site::from_shortcut(&b)) {
                self.picked_url(url, Some(open_name(&path)));
                return;
            }
        }
        let name = open_name(&path);
        let icon = platform::file_icon_png(&path, 96).map(|b| png_url(&b)).unwrap_or_default();
        log(format!("아이콘 펫 고름: {}", path.display()));
        self.picked.insert(path.to_string_lossy().trim().to_owned());
        self.to_main(json!({ "type": "picked_open", "path": path.to_string_lossy(), "name": name, "icon": icon, "folder": folder }));
    }

    /// 아이콘 펫이 열 웹사이트 주소를 적음(끌어 놓은 주소·바로가기 파일 글도) → 대화창에 주소·이름·그림
    fn pick_url(&mut self, input: &str) {
        let url = site::normalize(input).or_else(|| site::from_shortcut(input.as_bytes()));
        match url {
            Some(u) => self.picked_url(u, None),
            None => self.to_main(json!({ "type": "picked_open", "bad": lang::t("웹사이트 주소가 아니에요. 예: naver.com") })),
        }
    }

    /// 고른 웹 주소를 대화창에: 받아 둔 사이트 아이콘이 있으면 그것, 없으면 지구 그림을 먼저 보이고 뒤에서 받아 바꿈
    fn picked_url(&mut self, url: String, name: Option<String>) {
        let icon = self.site_icon(&url);
        log(format!("아이콘 펫 고름(웹사이트): {}", site::host(&url).unwrap_or_default()));
        self.picked.insert(url.clone());
        self.to_main(json!({ "type": "picked_open", "path": url, "name": name.unwrap_or_else(|| site::name(&url)), "icon": png_url(&icon), "folder": false, "web": true }));
    }

    /// 웹사이트 그림(96×96 PNG): 받아 둔 것, 없으면 지구 그림 + 뒤에서 한 번 받아 옴(끝나면 SiteIcon)
    fn site_icon(&mut self, url: &str) -> Vec<u8> {
        if let Some(png) = site::cached(url) {
            return png;
        }
        if self.site_tried.insert(url.to_owned()) {
            let (p, u) = (self.proxy.clone(), url.to_owned());
            std::thread::spawn(move || {
                if site::fetch(&u).is_some() {
                    let _ = p.send_event(UserEvent::SiteIcon(u));
                }
            });
        }
        site::globe()
    }

    /// 사이트 아이콘을 받아 옴 → 고르는 중인 대화창과, 그 주소를 여는 펫들의 그림을 바꿈
    fn on_site_icon(&mut self, url: &str) {
        let Some(png) = site::cached(url) else { return };
        self.to_main(json!({ "type": "picked_open", "path": url, "icon": png_url(&png), "late": true }));
        let ids: Vec<String> = self.settings.pets.iter().filter(|p| p.is_icon() && p.open.trim() == url).map(|p| p.id.clone()).collect();
        if ids.is_empty() {
            return;
        }
        for id in &ids {
            self.make_icon(id);
        }
        self.send_pets();
        self.pet_init();
    }

    /// 아이콘 펫 그림(96×96 PNG): 웹 주소면 사이트 아이콘(없으면 지구), 아니면 그 프로그램·폴더·파일의 그림
    fn open_icon_png(&mut self, open: &str) -> Option<Vec<u8>> {
        let open = open.trim();
        if platform::safe_web_url(open).is_some() {
            return Some(self.site_icon(open));
        }
        platform::file_icon_png(std::path::Path::new(open), 96)
    }

    /// 아이콘 펫이면 그것을 열고 참(AI 펫이면 거짓) — 펫이 "열었어요!" 하고 기뻐함
    fn launch(&mut self, id: &str) -> bool {
        if !self.settings.pet(id).is_some_and(Pet::is_icon) {
            return false;
        }
        let _ = self.open_icon(id, 0);
        true
    }

    /// 아이콘 펫이 맡은 것을 엶 → 연 것 이름 또는 못 연 까닭(펫 말풍선에도). delay: 화면에서 늦게 보일 몫(다른 펫 말 뒤)
    fn open_icon(&mut self, id: &str, delay_ms: u64) -> Result<String, String> {
        let Some(p) = self.settings.pet(id).filter(|p| p.is_icon()) else { return Err("아이콘 펫이 아니에요".into()) };
        let (name, open) = (p.name.clone(), p.open.trim().to_owned());
        let path = std::path::PathBuf::from(&open);
        if platform::safe_web_url(&open).is_some() {
            platform::open_url(&open);
        } else if !open.is_empty() && path.exists() {
            platform::open_path(&path);
        } else {
            log(format!("아이콘 펫 {name}: 열 것이 없어짐 — {open}"));
            let why = "열 것을 찾지 못했어요. 펫 설정에서 다시 골라 주세요";
            self.to_pet(json!({ "type": "say", "pet": id, "text": lang::t("열 것을 찾지 못했어요. 펫 설정에서 다시 골라 주세요"), "ms": 6000, "delay": delay_ms }));
            return Err(format!("{name}: {why}"));
        }
        log(format!("아이콘 펫 {name}: 엶"));
        self.to_pet(json!({ "type": "opened", "pet": id, "delay": delay_ms }));
        Ok(if platform::safe_web_url(&open).is_some() { open } else { open_name(&path) })
    }

    // ---------- 바로 열기(quick.rs) ----------

    /// 바탕화면 항목을 따로 된 실에서 읽음(읽는 중이면 그 결과를 같이 받음) → on_quick
    fn quick_list(&mut self) {
        if self.quick_busy {
            return;
        }
        self.quick_busy = true;
        let p = self.proxy.clone();
        std::thread::spawn(move || {
            let _ = p.send_event(UserEvent::Quick(quick::scan()));
        });
    }

    fn on_quick(&mut self, mut list: Vec<quick::Item>) {
        self.quick_busy = false;
        let counts = self.quick_counts.get_or_insert_with(quick::load);
        if quick::prune(counts, &list) {
            quick::save(counts); // 바탕화면에서 없어진 것의 기록은 지움
        }
        quick::order(&mut list, counts);
        let items = quick::to_view(&list, counts);
        self.quick = list.into_iter().map(|i| quick::Item { icon: None, ..i }).collect();
        self.to_main(json!({ "type": "quick", "items": items }));
    }

    /// 누른 것을 엶 — 마지막으로 읽은 목록에 있는 것만. 여는 일은 따로 된 실에서(셸이 프로그램을 띄우는 동안 창이 안 멈춤)
    fn quick_open(&mut self, id: &str) {
        let Some(item) = quick::known(&self.quick, id).cloned() else {
            return self.to_main(json!({ "type": "quick_opened", "id": id, "ok": false, "msg": lang::t("목록이 바뀌었어요 — 다시 눌러 주세요") }));
        };
        let counts = self.quick_counts.get_or_insert_with(quick::load);
        quick::bump(counts, &item.id, now_secs());
        quick::save(counts);
        log(format!("바로 열기: {}", item.name));
        let p = self.proxy.clone();
        std::thread::spawn(move || {
            let r = quick::open(&item.id);
            if let Err(e) = &r {
                log(format!("바로 열기 못 함: {} — {e}", item.name));
            }
            let msg = r.err().unwrap_or_default();
            let _ = p.send_event(UserEvent::ToMain(json!({ "type": "quick_opened", "id": item.id, "name": item.name, "ok": msg.is_empty(), "msg": msg })));
        });
    }

    // ---------- 펫끼리(bridge.rs — "냥키야 멍키 불러 줘" 하면 멍키가 대답하거나 그 아이콘이 열림) ----------

    fn on_bridge(&mut self, r: bridge::Req) {
        if self.settings.pet(&r.from).is_none() {
            let _ = r.reply.send(Err("부른 펫을 찾지 못했어요(지운 펫일 수 있어요)".into()));
            return;
        }
        match r.op {
            bridge::Op::List => {
                let _ = r.reply.send(Ok(self.pets_line(&r.from)));
            }
            bridge::Op::Call { to, message } => match self.pet_call(&r.from, &to, message.trim()) {
                Called::Now(res) => {
                    let _ = r.reply.send(res);
                }
                Called::Later(target) => {
                    self.pet_calls.insert(target, r.reply);
                }
            },
        }
    }

    /// 다른 펫 목록(펫 AI 가 읽음)
    fn pets_line(&self, from: &str) -> String {
        let lines: Vec<String> = self
            .settings
            .pets
            .iter()
            .filter(|p| p.id != from)
            .map(|p| {
                if p.is_icon() {
                    format!("- {}: 아이콘 펫 · 부르면 {} 열기", p.name, open_name(std::path::Path::new(p.open.trim())))
                } else {
                    let ai = self.provider_of(p).label();
                    let now = if self.runs.contains_key(&p.id) { "일하는 중" } else { "쉬는 중" };
                    format!("- {}: AI 펫({ai}) · {now}", p.name)
                }
            })
            .collect();
        if lines.is_empty() { "다른 펫이 없어요".into() } else { lines.join("\n") }
    }

    /// from 펫이 to(이름)를 부름. message 가 비면 부르기만(AI 펫은 손 흔들고 주인 말을 들음, 아이콘 펫은 엶)
    fn pet_call(&mut self, from: &str, to: &str, message: &str) -> Called {
        let names: Vec<String> = self.settings.pets.iter().map(|p| if p.id == from { String::new() } else { p.name.clone() }).collect();
        let Some(i) = voice::name_match(to, &names) else {
            let list: Vec<&str> = names.iter().map(String::as_str).filter(|n| !n.is_empty()).collect();
            let has = if list.is_empty() { "다른 펫이 없어요".to_owned() } else { format!("있는 펫: {}", list.join(", ")) };
            return Called::Now(Err(format!("'{to}' 펫이 없어요 — {has}")));
        };
        let t = &self.settings.pets[i];
        let (tid, tname, icon, call_off) = (t.id.clone(), t.name.clone(), t.is_icon(), t.call_off);
        let fname = self.settings.pet(from).map(|p| p.name.clone()).unwrap_or_default();
        log(format!("펫끼리: {fname} → {tname}{}", if message.is_empty() { " 부르기".to_owned() } else { format!(" ({}자)", message.chars().count()) }));
        // 화면: 부르는 펫이 그 펫 쪽을 보며 말하고, 불린 펫은 조금 뒤에 반응
        let line = if message.is_empty() { format!("{}!", call_name(&tname)) } else { format!("{}, {}", call_name(&tname), agent::clip(message, 60)) };
        self.to_pet(json!({ "type": "talk", "pet": from, "to": tid, "text": line }));
        const AFTER: u64 = 900;
        if icon {
            return Called::Now(self.open_icon(&tid, AFTER).map(|what| format!("{tname}{} {what}{} 열었어요", josa(&tname, "이", "가"), josa(&what, "을", "를"))));
        }
        if message.is_empty() {
            let busy = self.runs.contains_key(&tid);
            if self.voice.is_some() && !busy && !call_off {
                self.listen_open(&tid, "응, 불렀어? 말해 줘", AFTER);
                return Called::Now(Ok(format!("{tname}{} 대답했어요(\"응, 불렀어?\") — 지금 주인 말을 듣고 있어요(말풍선에 듣는 표시)", josa(&tname, "이", "가"))));
            }
            let say = if busy { "응! 하던 일 끝나면 갈게" } else { "응, 불렀어?" };
            self.to_pet(json!({ "type": "say", "pet": tid, "text": say, "ms": 6000, "delay": AFTER, "hello": true }));
            return Called::Now(Ok(format!("{tname}{} 대답했어요(\"{say}\") — 주인이 {tname}{} 누르면 대화창이 열려요", josa(&tname, "이", "가"), josa(&tname, "을", "를"))));
        }
        if self.runs.contains_key(&tid) || self.pet_calls.contains_key(&tid) {
            return Called::Now(Err(format!("{tname}{} 지금 다른 일을 하는 중이라 말을 못 받아요. 조금 뒤에 다시 불러 줘", josa(&tname, "은", "는"))));
        }
        self.ask(&tid, Ask::Pet { from: fname, text: message.chars().take(4000).collect() });
        if !self.runs.contains_key(&tid) {
            let why = self.hist(&tid).last().map(|m| m.error.clone()).filter(|e| !e.is_empty()).unwrap_or_else(|| "AI 연결이 안 돼 있어요".into());
            return Called::Now(Err(format!("{tname}{} 대답하지 못했어요: {why}", josa(&tname, "이", "가"))));
        }
        Called::Later(tid)
    }

    /// 아이콘 펫 그림을 펫 폴더 icon.png 로(열 것을 고르거나 바꿀 때 한 번)
    fn make_icon(&mut self, id: &str) {
        let Some(open) = self.settings.pet(id).filter(|p| p.is_icon()).map(|p| p.open.clone()) else { return };
        let file = config::pet_dir(id).join("icon.png");
        match self.open_icon_png(&open) {
            Some(png) => {
                let _ = std::fs::create_dir_all(config::pet_dir(id));
                config::write_atomic(&file, &png);
            }
            None => {
                let _ = std::fs::remove_file(&file); // 예전 그림을 남기지 않음
                log("아이콘 펫: 그림을 못 뽑음 — 펫만 보임");
            }
        }
        self.icons.remove(id);
        self.load_icons();
    }

    /// 아이콘 펫 그림을 읽어 둠(없는 것만 — 그림 파일이 없으면 한 번 뽑아 둠)
    fn load_icons(&mut self) {
        let list: Vec<(String, String)> = self.settings.pets.iter().filter(|p| p.is_icon()).map(|p| (p.id.clone(), p.open.clone())).collect();
        self.icons.retain(|k, _| list.iter().any(|(id, _)| id == k));
        for (id, open) in list {
            if self.icons.contains_key(&id) {
                continue;
            }
            let file = config::pet_dir(&id).join("icon.png");
            if !file.exists() {
                if let Some(png) = self.open_icon_png(&open) {
                    let _ = std::fs::create_dir_all(config::pet_dir(&id));
                    config::write_atomic(&file, &png);
                }
            }
            if let Ok(m) = std::fs::metadata(&file) {
                let v = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(m.len(), |d| d.as_secs() ^ m.len());
                let url = assets::page_url(&format!("icons/{id}.png?v={v:x}"));
                self.icons.insert(id, url);
            }
        }
    }

    /// 열려 있는 펫 만들기 창의 내 펫 목록도 앱이 가진 그대로 — 묶음 넣기·사진으로 만들기·지우기 뒤에(공방을 먼저 열어 두고 묶음을 넣으면 목록이 예전 것)
    fn studio_pets_changed(&self) {
        if let Some((_, v)) = &self.studio {
            let _ = v.evaluate_script("window.appPetsChanged && window.appPetsChanged()");
        }
    }

    fn after_pets_change(&mut self) {
        self.load_icons();
        self.send_pets();
        self.pet_init();
        self.studio_pets_changed();
        for sd in &self.sides {
            if let Some(p) = self.settings.pet(&sd.pet) {
                sd.win.set_title(&format!("{} — {}", p.name, config::DISPLAY_NAME));
            }
        }
    }

    // ---------- 이벤트 ----------

    fn on_user_event(&mut self, ev: UserEvent) {
        match ev {
            UserEvent::Ipc { from, body } => self.on_ipc(from, &body),
            UserEvent::Menu(e) => self.on_menu(e),
            UserEvent::Status(st) => self.on_status(st),
            UserEvent::Toast(t) => self.to_main(json!({ "type": "toast", "text": t })),
            UserEvent::Agent { pet, job, ev } => self.on_agent(&pet, job, ev),
            UserEvent::Models { provider, list } => self.on_models(provider, list),
            UserEvent::Show => self.show_again(),
            UserEvent::Quit => {
                log("새 판이 이어받아 끝냅니다");
                self.quit = true;
            }
            UserEvent::Update(r) => {
                self.updating = false;
                let asked = self.update_asked;
                if asked && !self.update_forced && !matches!(r, Ok(Some(_))) {
                    self.start_update_check(true); // 누르기 전에 돌던 확인(6시간 기다림이 걸림) → 바로 다시
                    return;
                }
                self.update_asked = false;
                match r {
                    Ok(Some(f)) => {
                        let v = f.version.clone();
                        log(format!("새 판 {v} 받음 — {}", if asked { "바로 바꿉니다" } else { "펫이 쉬면 바꿉니다" }));
                        self.update_ready = Some(f);
                        if asked {
                            self.update_go(&v);
                        } else {
                            self.set_update_note("waiting", lang::tf("새 판 {v} 을 받아 뒀어요 · 펫이 쉴 때 바꿔요", &[("v", &v)]));
                        }
                    }
                    Ok(None) => {
                        if asked {
                            let me = env!("CARGO_PKG_VERSION");
                            self.set_update_note("latest", lang::tf("지금 {me} · 최신 판이에요", &[("me", &me)]));
                            self.pet_note(&lang::tf("지금이 최신 판이에요 ({me})", &[("me", &me)]));
                        }
                    }
                    Err(e) => {
                        log(format!("새 판 확인: {e}"));
                        if asked {
                            let (note, say) = if e.unsigned {
                                (lang::t("새 판의 서명이 맞지 않아 받지 않았어요 · 지금 판을 그대로 써요"), lang::t("새 판의 서명이 맞지 않아 받지 않았어요. 지금 판을 그대로 쓸게요"))
                            } else {
                                (lang::t("새 판을 확인하지 못했어요 · 인터넷 연결을 봐 주세요"), lang::t("새 판을 확인하지 못했어요. 인터넷 연결을 봐 주세요"))
                            };
                            self.set_update_note("error", note);
                            self.pet_note(say);
                        }
                    }
                }
            }
            UserEvent::Nav(url) => platform::open_url(&url),
            UserEvent::WebFailed(kind) => self.on_web_failed(kind),
            UserEvent::Voice(e) => self.on_voice(e),
            UserEvent::Tts(fail) => self.on_tts(fail),
            UserEvent::Pack(r) => self.on_pack(r),
            UserEvent::Official(ev) => self.on_official(ev),
            UserEvent::Make(ev) => self.on_make(ev),
            UserEvent::Studio(id, name, tx) => self.on_studio(id, name, tx),
            UserEvent::StudioRemove(id, tx) => {
                let _ = tx.send(self.char_delete(&id));
            }
            UserEvent::Bridge(r) => self.on_bridge(r),
            UserEvent::SiteIcon(url) => self.on_site_icon(&url),
            UserEvent::ToPet(v) => self.to_pet(v),
            UserEvent::ToMain(v) => self.to_main(v),
            UserEvent::Quick(list) => self.on_quick(list),
        }
    }

    fn on_window_event(&mut self, id: tao::window::WindowId, event: WindowEvent) {
        if id == self.pet_win.id() {
            // 화면 배율이 바뀌면(모니터 설정) 페이지에 새 크기·배율
            if let WindowEvent::ScaleFactorChanged { .. } = event {
                self.pet_init();
            }
            return;
        }
        // 기본 펫 업데이트 묻기 창을 X 로 닫음 = 나중에
        if self.ask.as_ref().is_some_and(|(w, _)| w.id() == id) {
            if matches!(event, WindowEvent::CloseRequested) {
                official::answer(false);
                self.ask = None;
            }
            return;
        }
        if self.studio.as_ref().is_some_and(|(w, _)| w.id() == id) {
            if matches!(event, WindowEvent::CloseRequested) {
                if let Some((w, _)) = &self.studio {
                    w.set_visible(false);
                }
                self.studio_hidden(true);
            }
            return;
        }
        if let Some(i) = self.sides.iter().position(|sd| sd.win.id() == id) {
            match event {
                WindowEvent::CloseRequested => self.close_side(i),
                WindowEvent::Focused(true) => self.sides[i].focused = true,
                WindowEvent::Focused(false) => {
                    self.sides[i].focused = false;
                    self.sides[i].blur_at = Some(Instant::now());
                }
                _ => {}
            }
            return;
        }
        if id != self.main_win.id() {
            return;
        }
        match event {
            WindowEvent::CloseRequested => self.hide_main(),
            // 사람이 크기를 바꾸면 기억(최대화·숨김 때는 빼고), 1초 뒤 한 번 저장
            WindowEvent::Resized(_) if self.main_win.is_visible() && !self.main_win.is_maximized() && !self.main_win.is_minimized() => {
                let k = platform::css_factor(&self.main_win);
                let fr = platform::window_frame(&self.main_win);
                if k > 0.0 && fr.w > 0.0 && fr.h > 0.0 {
                    let css = ((fr.w / k).round(), (fr.h / k).round());
                    if self.settings.main_size != Some(css) {
                        self.settings.main_size = Some(css);
                        self.settings_save_at = Some(Instant::now() + Duration::from_secs(1));
                    }
                }
            }
            WindowEvent::Focused(true) => {
                self.main_focused = true;
                // 터미널에서 로그인하고 돌아왔을 때 바로 맞게
                if self.last_check.is_none_or(|t| t.elapsed() > Duration::from_secs(2)) {
                    self.check_all();
                }
            }
            WindowEvent::Focused(false) => {
                self.main_focused = false;
                self.main_blur_at = Some(Instant::now());
            }
            _ => {}
        }
    }

    fn on_menu(&mut self, e: MenuEvent) {
        let id = e.id().clone();
        self.menu_id(&id);
    }

    /// 펫 옆 메뉴 판(pet.html)이 고른 것 — 트레이 메뉴와 같은 길로 처리(켜고 끄는 것은 체크를 뒤집은 뒤)
    fn menu_do(&mut self, act: &str, n: u32) {
        // 펫 메뉴 [사진으로 펫 만들기] — 대화창의 만들기 화면
        if act == "make" {
            self.studio_want = true;
            return;
        }
        if act == "pet_size" {
            if let Some(id) = self.menu_pet.clone() {
                self.set_one_pet_size(&id, n);
            }
            return;
        }
        // 펫 메뉴 크기 [모든 펫]: 트레이 크기 칸에 없는 값도 받음
        if act == "all_size" {
            if n > 0 {
                self.set_pet_size(n);
            }
            return;
        }
        let flip = |it: &tray_icon::menu::CheckMenuItem| {
            it.set_checked(!it.is_checked());
            it.id().clone()
        };
        let m = &self.menu;
        let id = match act {
            "wander" => flip(&m.wander),
            "names" => flip(&m.names),
            "fullscreen" => flip(&m.fullscreen),
            "mouse_ignore" => flip(&m.mouse_ignore),
            "voice" => flip(&m.voice),
            "autostart" => flip(&m.autostart),
            "size" => match m.sizes.iter().find(|(v, _)| *v == n) {
                Some((_, it)) => it.id().clone(),
                None => return,
            },
            "chat" => m.chat.id().clone(),
            "set" => m.pet_set.id().clone(),
            "add" => m.add.id().clone(),
            "setup" => m.setup.id().clone(),
            "monitor" => m.monitor.id().clone(),
            "hide" => m.show.id().clone(),
            "folder" => m.folder.id().clone(),
            "logs" => m.logs.id().clone(),
            "update" => m.update.id().clone(),
            "quit" => m.quit.id().clone(),
            _ => return,
        };
        self.menu_id(&id);
    }

    fn menu_id(&mut self, id: &tray_icon::menu::MenuId) {
        if let Some(&(size, _)) = self.menu.sizes.iter().find(|(_, it)| *it.id() == id) {
            self.set_pet_size(size);
        } else if id == self.menu.fullscreen.id() {
            let on = self.menu.fullscreen.is_checked();
            self.set_fullscreen_show(on);
        } else if id == self.menu.mouse_ignore.id() {
            let on = self.menu.mouse_ignore.is_checked();
            self.set_mouse_ignore(on);
        } else if id == self.menu.voice.id() {
            let on = self.menu.voice.is_checked();
            self.set_voice(on);
        } else if id == self.menu.names.id() {
            let on = self.menu.names.is_checked();
            self.set_names(on);
        } else if id == self.menu.wander.id() {
            let on = self.menu.wander.is_checked();
            self.set_wander(on);
        } else if id == self.menu.monitor.id() {
            self.next_monitor();
        } else if let Some(&(mood, _)) = self.menu.shows.iter().find(|(_, it)| *it.id() == id) {
            // 표현 보기 — 오른쪽 클릭한 그 펫(트레이에서는 지금 고른 펫)이 해 보임
            let pet = self.menu_pet.clone().filter(|id| self.settings.pet(id).is_some()).unwrap_or_else(|| self.settings.active.clone());
            self.to_pet(json!({ "type": "show", "pet": pet, "mood": mood }));
        } else if id == self.menu.pet_set.id() {
            // 그 펫의 설정 — 아이콘 펫은 누르면 프로그램이 열려서 설정으로 갈 길이 없었음
            let pet = self.menu_pet.take().filter(|id| self.settings.pet(id).is_some()).unwrap_or_else(|| self.settings.active.clone());
            self.select(&pet);
            self.open_main(Some("pet_settings"));
        } else if id == self.menu.chat.id() {
            self.open_main(Some("chat"));
        } else if id == self.menu.add.id() {
            self.open_main(Some("new_pet"));
        } else if id == self.menu.setup.id() {
            self.open_main(Some("setup"));
        } else if id == self.menu.show.id() {
            let h = !self.settings.pet_hidden;
            self.set_pet_hidden(h);
        } else if id == self.menu.folder.id() {
            self.open_work_dir();
        } else if id == self.menu.autostart.id() {
            self.autostart_set(self.menu.autostart.is_checked());
        } else if id == self.menu.logs.id() {
            platform::open_path(&home::root()); // 아이콘펫 폴더(프로그램·펫·앱 자료가 다 여기)
        } else if id == self.menu.update.id() {
            self.update_now();
        } else if id == self.menu.quit.id() {
            log("끝내기");
            self.quit = true;
        }
    }

    fn on_ipc(&mut self, from: View, body: &str) {
        let Ok(v) = serde_json::from_str::<Value>(body) else { return };
        let cmd = v.get("cmd").and_then(Value::as_str).unwrap_or("");
        let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
        let b = |k: &str| v.get(k).and_then(Value::as_bool).unwrap_or(false);
        // 시험(디버그 빌드에서만): 펫 화면이 시험 중에 본 것을 기록에
        if cfg!(debug_assertions) && cmd == "test_log" {
            log(format!("시험 펫 화면 결과: {}", s("text")));
            return;
        }
        // 펫 하나만 보는 대화창: 창에 딸린 것만 여기서, 나머지는 대화창과 같게(대상 펫 = 그 창 펫)
        let mut from = from;
        let mut side_pet: Option<String> = None;
        if let View::Side(wid) = from {
            // 기본 펫 업데이트 묻기 창: [시작]·[나중에] 한 번 — 답하면 닫음
            if self.ask.as_ref().is_some_and(|(w, _)| w.id() == wid) {
                if matches!(cmd, "official_yes" | "official_later") {
                    official::answer(cmd == "official_yes");
                    self.ask = None;
                }
                return;
            }
            // 펫 만들기 창(대화창이 아님): [AI 연결] 안내 단추 — 앱 본창의 AI 연결 화면으로 · 창을 숨긴 뒤의 알림 둘
            if let Some((w, _)) = self.studio.as_ref().filter(|(w, _)| w.id() == wid) {
                let hidden = !w.is_visible();
                match cmd {
                    "open_setup" => self.open_main(Some("setup")),
                    // 다 열림(처음·새로 고침) — 그 사이 닫은 창이면 숨었다고 다시 알림
                    "studio_on" if hidden => self.studio_hidden(true),
                    // 숨은 창이 내 펫 목록에 있고 하던 일이 없음 — 통째로 내려놓음(다음에 열면 목록부터)
                    "studio_free" if hidden => {
                        self.studio = None;
                        log("펫 만들기 창을 내려놓음(하던 일 없음)");
                    }
                    _ => {}
                }
                return;
            }
            let Some(i) = self.sides.iter().position(|sd| sd.win.id() == wid) else { return };
            match cmd {
                "ready" => {
                    self.sides[i].ready = true;
                    let pet = self.sides[i].pet.clone();
                    let msg = self.init_msg(&pet, "chat");
                    let _ = self.sides[i].view.evaluate_script(&format!("window.app&&app.on({msg})"));
                    return;
                }
                "hide" => return self.close_side(i),
                "composer" => {
                    self.sides[i].composer = css_rect(&v);
                    return;
                }
                "select" | "setup_done" => return,
                _ => {}
            }
            side_pet = Some(self.sides[i].pet.clone());
            from = View::Main;
        }
        // 대상 펫(없거나 모르면 그 창이 보는 펫)
        let pet = Some(s("pet")).filter(|p| self.settings.pet(p).is_some()).or(side_pet).unwrap_or_else(|| self.settings.active.clone());
        match (from, cmd) {
            (View::Pet, "ready") => {
                if !self.pet_ready {
                    log(format!("펫 화면 준비됨({}, {}마리)", if self.board.is_some() { "화면 판" } else { "작은 창" }, self.settings.pets.len()));
                }
                self.pet_ready = true;
                self.pet_init();
                self.pet_conn();
                self.chat_note();
                self.to_pet(json!({ "type": "mouse_ignore", "on": self.settings.mouse_ignore }));
            }
            // 판: 펫을 누름(끌지 않음) — 그 펫 대화창을 열고 닫음
            (View::Pet, "tap") => {
                self.anchor_from(&v);
                self.on_pet_click(&pet);
            }
            (View::Pet, "hit") => self.on_hits(&v),
            (View::Pet, "spots") => {
                if let Some(o) = v.get("spots").and_then(Value::as_object) {
                    for (k, x) in o {
                        if let Some(f) = x.as_f64().filter(|f| (0.0..=1.0).contains(f)) {
                            if self.settings.pet(k).is_some() {
                                self.settings.spots.insert(k.clone(), f);
                            }
                        }
                    }
                    self.settings.save();
                }
            }
            (View::Pet, "board_bad") => self.board_bad(&s("why")),
            // 게임 모드에서 부순 바탕화면 아이콘을 휴지통으로(사람이 펫 화면에서 [휴지통으로]를 누름) — 따로 된 실에서, 답은 펫 화면에.
            // id 는 world 메시지 icons 의 첫 값. 맥은 "아직 안 돼요"
            (View::Pet, "icon_trash") => {
                let Some(id) = v.get("id").and_then(|x| x.as_u64().or_else(|| x.as_f64().filter(|f| *f >= 0.0 && f.fract() == 0.0).map(|f| f as u64)))
                else {
                    return self.to_pet(json!({ "type": "icon_trash", "id": v.get("id"), "ok": false, "msg": lang::t("어느 아이콘인지 몰라 지우지 않았어요") }));
                };
                let p = self.proxy.clone();
                std::thread::spawn(move || {
                    let (ok, msg) = platform::trash_icon(id);
                    let _ = p.send_event(UserEvent::ToPet(json!({ "type": "icon_trash", "id": id, "ok": ok, "msg": msg })));
                });
            }
            // 작은 창: 누르기 시작 — 앱이 마우스를 따라가며 끌기인지 누르기인지 가름
            (View::Pet, "press") => {
                if self.board.is_none() {
                    self.start_track();
                }
            }
            (View::Pet, "menu") => {
                let p_opt = self.settings.pet(&pet).cloned();
                let name = p_opt.as_ref().map(|p| p.name.clone());
                self.menu_pet = name.is_some().then(|| pet.clone());
                self.menu.pet_set.set_text(match &name { Some(n) => lang::tf("{name} 설정…", &[("name", n)]), None => lang::t("펫 설정…").to_owned() });
                // 화면 판이면 펫 옆에 우리 메뉴 판, 작은 창이면 자리가 없어 시스템 메뉴
                if self.board.is_some() && name.is_some() {
                    self.pet_win.set_focus(); // Esc·밖을 누르면 닫히게(초점을 잃으면 판이 닫음)
                    let m = &self.menu;
                    let size = self.settings.pet_size.clamp(config::PET_SIZE_MIN, config::PET_SIZE_MAX); // 설정창에서 고른 115% 같은 값도(트레이 칸에 없는 값이면 예전엔 0 이 감)
                    let (psize, tone, launcher, sub) = match &p_opt {
                        Some(p) => {
                            let tone = config::base_character(p.character());
                            let sub = if p.is_icon() {
                                match open_short_name(&p.open) {
                                    Some(short) => lang::tf("아이콘 펫 · {short}", &[("short", &short)]),
                                    None => lang::t("아이콘 펫").to_owned(),
                                }
                            } else {
                                let prov = Provider::from_id(&p.provider).map_or("Claude", Provider::label);
                                lang::tf("AI 펫 · {prov}", &[("prov", &prov)])
                            };
                            (p.size, tone, p.is_icon(), sub)
                        }
                        None => (0, "rooki", false, lang::t("AI 펫").to_owned()),
                    };
                    self.to_pet(json!({ "type": "menu", "pet": pet, "name": name, "tone": tone, "launcher": launcher, "sub": sub,
                        "size": size, "psize": psize, "sizes": tray::SIZES,
                        "on": { "wander": m.wander.is_checked(), "names": m.names.is_checked(), "fullscreen": m.fullscreen.is_checked(),
                            "mouse_ignore": m.mouse_ignore.is_checked(), "voice": m.voice.is_checked(), "autostart": m.autostart.is_checked() } }));
                } else {
                    platform::show_menu(&self.pet_win, &self.menu.menu)
                }
            }
            // 게임 모드(펫 메뉴 · 게임 모드 펫을 누름): 키를 받으려면 펫 창이 초점을 가져야 함 — 전역 키 갈고리·단축키 등록 없이 이 창이 앞일 때만.
            // 윈도우는 SetForegroundWindow 만(tao set_focus 는 못 받으면 Alt 키를 흉내 내 앞 프로그램 메뉴를 건드릴 수 있어 안 씀).
            // 창이 앞에 오면 wry 가 WM_SETFOCUS 에서 웹뷰로 초점을 넘김. 못 오면 페이지가 "펫을 눌러야 조작돼요"를 보임
            (View::Pet, "focus") => {
                #[cfg(windows)]
                {
                    use tao::platform::windows::WindowExtWindows;
                    let hwnd = windows::Win32::Foundation::HWND(self.pet_win.hwnd() as *mut core::ffi::c_void);
                    let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow(hwnd) };
                }
                #[cfg(not(windows))]
                self.pet_win.set_focus();
                let _ = self.pet_view.focus();
            }
            (View::Pet, "menu_do") if s("act") == "stop" => self.stop_run(&pet),
            // 펫 옆 남은 시간 표시를 누름 → 맡긴 움직임 그만("그만"이라고 한 것과 같음 — 펫 화면은 이미 멈추고 한마디 함)
            (View::Pet, "order_stop") => {
                if self.settings.pet(&pet).is_some_and(|p| p.order.is_some()) {
                    self.apply_order(&pet, order::Req::Stop, &chrono::Local::now());
                }
            }
            (View::Pet, "menu_do") => {
                self.menu_pet = self.settings.pet(&pet).is_some().then(|| pet.clone());
                let n = v.get("n").and_then(Value::as_u64).unwrap_or(0) as u32;
                self.menu_do(&s("act"), n);
            }
            (View::Pet, "size") => {
                if self.board.is_none() {
                    let min = self.small_css();
                    let w = v.get("w").and_then(Value::as_f64).unwrap_or(min.0).clamp(min.0, 480.0);
                    let h = v.get("h").and_then(Value::as_f64).unwrap_or(min.1).clamp(min.1, 480.0);
                    self.resize_pet((w.ceil(), h.ceil()));
                }
            }
            // 말풍선을 누름 — 그 펫 대화창을 엶(닫지는 않음)
            (View::Pet, "open") => {
                self.anchor_from(&v);
                self.chat_for(&pet, false);
            }
            (View::Main, "ready") => {
                if !self.main_ready {
                    match self.main_made_at.take() {
                        Some(t) => log(format!("대화창 화면 준비됨({}ms)", t.elapsed().as_millis())),
                        None => log("대화창 화면 준비됨"),
                    }
                }
                self.main_ready = true;
                let kept = self.main_keep.get("view").and_then(Value::as_str).filter(|v| matches!(*v, "chat" | "setup")).map(str::to_owned);
                let view = self.main_want.take().or(kept).unwrap_or_else(|| (if self.settings.setup_seen { "chat" } else { "setup" }).to_owned());
                let active = self.settings.active.clone();
                let mut msg = self.init_msg(&active, &view);
                msg["keep"] = self.main_keep.clone();
                self.to_main(msg);
                self.send_reminders();
            }
            // 말로 맡긴 알림 지우기(설정 '알림' 칸의 ✕)
            (View::Main, "remind_delete") => {
                let rid = s("id");
                self.settings.reminders.retain(|r| r.id != rid);
                self.settings.save();
                self.send_reminders();
            }
            // 대화창이 맡기는 것(쓰던 글·안 읽음·보던 화면·스크롤 자리) — 웹뷰를 없앴다 다시 만들 때 돌려줌
            (View::Main, "keep") => {
                let mut k = v.clone();
                if let Some(o) = k.as_object_mut() {
                    o.remove("cmd");
                }
                self.main_keep = k;
            }
            // 대화창 입력 칸 자리(펫이 가리지 않게) · 거기서 치는 중(펫이 후다닥 비킴)
            (View::Main, "composer") => self.main_composer = css_rect(&v),
            (View::Main, "typing") => {
                let now = Instant::now();
                self.chat_key_at = Some(now);
                self.typing_last = Some(now);
                if let Some(ov) = self.board.as_mut() {
                    ov.typing_at = ov.typing_at.min(now);
                }
            }
            (View::Main, "mouse_ignore") => self.set_mouse_ignore(b("on")),
            (View::Main, "chat_many") => self.set_chat_many(b("on")),
            (View::Main, "check") => self.check_all(),
            (View::Main, "install") => {
                if let Some(p) = Provider::from_id(&s("provider")) {
                    self.install(p);
                }
            }
            // 연결 가이드의 [설치 페이지 열기] — 그 프로그램의 설치 페이지를 브라우저로(Claude 의 [로그인]은 공식 설치까지 한 창에서)
            (View::Main, "install_page") => {
                if let Some(p) = Provider::from_id(&s("provider")) {
                    platform::open_url(p.install_url());
                    self.watch(p);
                }
            }
            (View::Main, "login") => {
                if let Some(p) = Provider::from_id(&s("provider")) {
                    self.login(p);
                }
            }
            // [연결]·[연결 끊기]·[이 컴퓨터에서 로그아웃] — 앱이 쓰는 AI 는 사람이 여기서 고른 것만
            (View::Main, "connect") => {
                if let Some(p) = Provider::from_id(&s("provider")) {
                    self.ai_connect(p);
                }
            }
            (View::Main, "disconnect") => {
                if let Some(p) = Provider::from_id(&s("provider")) {
                    self.ai_disconnect(p);
                }
            }
            (View::Main, "logout") => {
                if let Some(p) = Provider::from_id(&s("provider")) {
                    self.ai_logout(p);
                }
            }
            (View::Main, "setup_done") => {
                self.settings.setup_seen = true;
                self.settings.save();
                self.to_main(json!({ "type": "settings", "settings": self.settings_json() }));
                self.to_main(json!({ "type": "view", "view": "chat" }));
            }
            (View::Main, "select") => self.select(&pet),
            (View::Main, "pet_save") => self.pet_save(&v),
            (View::Main, "pet_delete") => self.pet_delete(&pet),
            // 넣은 펫(캐릭터) 폴더 열기 — 목록에 있는 것만(화면이 준 번호를 길로 쓰지 않음)
            (View::Main, "char_folder") => match pack::find(&s("id")) {
                Some(c) => platform::open_path(&c.dir),
                None => self.to_main(json!({ "type": "toast", "text": lang::t("없는 캐릭터예요") })),
            },
            (View::Main, "char_delete") => {
                let text = match self.char_delete(&s("id")) {
                    Ok(t) | Err(t) => t,
                };
                self.to_main(json!({ "type": "toast", "text": text }));
            }
            (View::Main, "model") => {
                let model: String = s("model").trim().chars().take(120).collect();
                if let (Some(p), Some(prov)) = (self.settings.pet_mut(&pet), Provider::from_id(&s("provider"))) {
                    let changed = p.provider != prov.id() && !p.provider.is_empty();
                    p.provider = prov.id().to_owned();
                    set_model(p, prov.id(), &model);
                    log(format!("모델 {} {}: {}", p.name, prov.id(), if model.is_empty() { "기본" } else { &model }));
                    self.settings.save();
                    if changed {
                        let label = prov.label();
                        self.push(&pet, Msg { role: "note".into(), text: lang::tf("이제 {label} 가 답해요. 기억과 앞 대화는 그대로 이어져요.", &[("label", &label)]), ok: true, at: now_secs(), ..Default::default() });
                    }
                    self.send_pets();
                }
            }
            (View::Main, "reload_models") => {
                for p in Provider::ALL {
                    if self.statuses.get(p.id()).is_some_and(Status::usable) {
                        self.models.remove(p.id());
                        self.load_models(p);
                    }
                }
            }
            (View::Main, "send") => {
                let text = s("text");
                if !text.trim().is_empty() {
                    self.ask(&pet, Ask::Chat(text));
                }
            }
            (View::Main, "stop") => self.stop_run(&pet),
            (View::Main, "new_chat") => {
                if !self.runs.contains_key(&pet) {
                    self.new_chat(&pet);
                }
            }
            (View::Main, "schedule_save") => {
                let Ok(mut sc) = serde_json::from_value::<config::Schedule>(v.get("schedule").cloned().unwrap_or_default()) else { return };
                sc = pets::clean_schedule(sc);
                sc.last = now_secs(); // 이미 지난 시각이 바로 돌지 않게
                if let Some(p) = self.settings.pet_mut(&pet) {
                    if sc.id.is_empty() {
                        sc.id = config::new_id("s");
                    }
                    log(format!("예약 {}: {} {} {:?}{}", p.name, sc.title, sc.at, sc.days, if sc.on { "" } else { " (꺼짐)" }));
                    match p.schedules.iter_mut().find(|x| x.id == sc.id) {
                        Some(x) => *x = sc,
                        None => p.schedules.push(sc),
                    }
                    self.settings.save();
                    self.send_pets();
                }
            }
            (View::Main, "schedule_delete") => {
                let sid = s("id");
                if let Some(p) = self.settings.pet_mut(&pet) {
                    p.schedules.retain(|x| x.id != sid);
                    self.settings.save();
                    self.send_pets();
                }
            }
            (View::Main, "schedule_run") => {
                let sid = s("id");
                let found = self.settings.pet_mut(&pet).and_then(|p| p.schedules.iter_mut().find(|x| x.id == sid)).map(|sc| {
                    sc.last = now_secs();
                    if sc.kind == "retro" { Ask::Retro } else { Ask::Schedule { title: sc.title.clone(), prompt: sc.prompt.clone() } }
                });
                if let Some(a) = found {
                    self.settings.save();
                    self.ask(&pet, a);
                }
            }
            (View::Main, "retro") => self.ask(&pet, Ask::Retro),
            (View::Main, "memory") => self.send_memory(&pet),
            (View::Main, "memory_save") => {
                let text = s("text");
                let _ = std::fs::create_dir_all(config::pet_dir(&pet));
                match std::fs::write(config::memory_path(&pet), text.as_bytes()) {
                    Ok(()) => self.to_main(json!({ "type": "toast", "text": lang::t("기억을 저장했어요") })),
                    Err(e) => self.to_main(json!({ "type": "toast", "text": lang::tf("기억을 저장하지 못했어요: {e}", &[("e", &e)]) })),
                }
                self.send_memory(&pet);
            }
            (View::Main, "retros") => {
                let items: Vec<Value> = pets::retros(&pet).into_iter().map(|(date, text)| json!({ "date": date, "text": text })).collect();
                self.to_main(json!({ "type": "retros", "pet": pet, "items": items }));
            }
            (View::Main, "pet_flags") => self.pet_flags(&pet, &v),
            (View::Main, "pet_icon") => self.pet_icon(&pet, &v),
            (View::Main, "pet_game") => self.pet_game(&pet, &v),
            (View::Main, "pet_voice") => self.pet_voice(&pet, v.get("voice").and_then(Value::as_str).unwrap_or_default()),
            (View::Main, "voice_try") => self.voice_try(&pet, v.get("voice").and_then(Value::as_str).unwrap_or_default()),
            (View::Main, "pick_open") => self.pick_open(b("folder")),
            (View::Main, "pick_url") => self.pick_url(&s("url")),
            (View::Main, "open_target") => {
                self.launch(&pet);
            }
            // 바로 열기: 바탕화면 아이콘·바로가기 목록 · 누른 것 열기 — AI 연결과 상관없음
            (View::Main, "quick_list") => self.quick_list(),
            (View::Main, "quick_open") => self.quick_open(&s("id")),
            (View::Main, "open_pet_folder") => {
                let d = config::pet_dir(&pet);
                let _ = std::fs::create_dir_all(&d);
                platform::open_path(&d);
            }
            (View::Main, "wander") => self.set_wander(b("on")),
            (View::Main, "names") => self.set_names(b("on")),
            (View::Main, "voice") => self.set_voice(b("on")),
            (View::Main, "lang") => self.set_lang(&s("lang")),
            (View::Main, "voice_reply") => {
                self.settings.voice_reply = b("on");
                self.settings.save();
                self.to_main(json!({ "type": "settings", "settings": self.settings_json() }));
            }
            (View::Main, "fullscreen") => self.set_fullscreen_show(b("on")),
            (View::Main, "social") => {
                self.settings.social = b("on");
                self.set_prefs();
            }
            (View::Main, "care") => {
                self.settings.care = b("on");
                self.set_prefs();
            }
            (View::Main, "pet_size") => {
                if let Some(n) = v.get("size").and_then(Value::as_f64).filter(|n| n.is_finite()) {
                    self.set_pet_size(n.round().clamp(0.0, 1000.0) as u32);
                }
            }
            (View::Main, "effort") => {
                let effort: String = s("effort").trim().chars().take(20).collect();
                if let (Some(p), Some(prov)) = (self.settings.pet_mut(&pet), Provider::from_id(&s("provider"))) {
                    if effort.is_empty() {
                        p.efforts.remove(prov.id());
                    } else {
                        p.efforts.insert(prov.id().to_owned(), effort.clone());
                    }
                    log(format!("노력 {} {}: {}", p.name, prov.id(), if effort.is_empty() { "기본" } else { &effort }));
                    self.settings.save();
                    self.send_pets();
                }
            }
            (View::Main, "pick_folder") => self.pick_folder(),
            (View::Main, "import_pack") => self.import_pack(),
            (View::Main, "make_pick") => self.make_pick(),
            (View::Main, "make_photo_data") => self.make_photo_data(&s("name"), &s("data")),
            (View::Main, "make_start") => self.make_start(&v),
            (View::Main, "studio_open") => self.studio_want = true,
            (View::Main, "make_stop") => {
                if let Some(j) = &self.make_job {
                    j.stop();
                }
            }
            (View::Main, "make_state") => self.make_state(),
            // [다른 사진으로 또 만들기] — 지난 진행·사진을 비움(만드는 중엔 그대로)
            (View::Main, "make_clear") => {
                if self.make_job.is_none() {
                    self.make_log.clear();
                    self.make_photo = None;
                    self.make_dir = None;
                }
            }
            (View::Main, "make_folder") => {
                if let Some(d) = &self.make_dir {
                    platform::open_path(d);
                }
            }
            (View::Main, "open_folder") => self.open_work_dir(),
            // 오픈소스 라이선스(설정 → 앱) — 글은 실행 파일 안에 있음, [파일로 열기]는 앱 자료 폴더의 THIRD-PARTY-NOTICES.txt
            (View::Main, "licenses") => self.to_main(json!({ "type": "licenses", "text": config::NOTICES })),
            (View::Main, "licenses_open") => platform::open_path(&config::write_notices()),
            // 아이콘펫 지우기 — 윈도우는 지우기 프로그램(같은 질문 창, 이 앱을 끄고 지움), 맥은 여기서 묻고 휴지통으로
            (View::Main, "uninstall") => self.uninstall_app(),
            (View::Main, "official_kick") => official::kick(),
            (View::Main, "open_pets_home") => platform::open_path(&home::pets_home()),
            (View::Main, "pick_pets_home") => {
                let picked = rfd::FileDialog::new().set_title(lang::t("펫 자료를 둘 곳 고르기")).set_directory(home::root()).pick_folder();
                if let Some(p) = picked {
                    self.move_pets_to(home::pets_target(&p));
                }
                self.main_win.set_focus();
            }
            (View::Main, "reset_pets_home") => self.move_pets_to(home::default_pets_home()),
            (View::Main, "reset_folder") => {
                self.settings.work_dir = None;
                self.after_folder_change();
            }
            (View::Main, "autostart") => self.autostart_set(b("on")),
            #[cfg(target_os = "macos")]
            (View::Main, "move_app") => self.move_app(),
            (View::Main, "hide") => self.hide_main(),
            (View::Main, "update_now") => self.update_now(),
            (View::Main, "open_url") => platform::open_link(&s("url")),
            _ => {}
        }
    }

    fn send_memory(&self, id: &str) {
        self.to_main(json!({ "type": "memory", "pet": id, "text": pets::memory_text(id), "path": config::memory_path(id).to_string_lossy() }));
    }

    fn watch(&mut self, p: Provider) {
        self.watch_for = Some(p);
        self.watch_until = Some(Instant::now() + WATCH_FOR);
        self.next_watch = Some(Instant::now() + WATCH_EVERY);
    }

    /// 없는 프로그램: Claude 는 공식 설치에 이어 웹 로그인까지 한 창에서, 나머지(Codex·Gemini·OpenCode·Orca)는 설치 안내 페이지
    fn install(&mut self, p: Provider) {
        if p == Provider::Claude {
            match platform::open_claude_install_terminal(agent::child_path()) {
                Ok(()) => log("Claude Code 설치·로그인 창 띄움"),
                Err(e) => {
                    log(format!("설치 창을 띄우지 못했습니다: {e}"));
                    self.to_main(json!({ "type": "toast", "text": lang::tf("설치 창을 띄우지 못했어요: {e}", &[("e", &e)]) }));
                    platform::open_url(p.install_url());
                }
            }
        } else if matches!(p, Provider::Gemini | Provider::OpenCode) {
            // 공식 설치 스크립트가 있는 것은 창에서 바로 깔기(없으면 설치 페이지)
            match platform::open_cli_install_terminal(p.id(), agent::child_path()) {
                Ok(()) => log(format!("{} 설치 창 띄움", p.id())),
                Err(e) => {
                    log(format!("{} 설치 창 대신 설치 페이지: {e}", p.id()));
                    platform::open_url(p.install_url());
                }
            }
        } else {
            platform::open_url(p.install_url());
        }
        self.watch(p);
    }

    /// 연결 목록이 바뀜 → 저장·알림, 그 AI 상태를 새 연결 값으로 다시 그림
    fn ai_on_changed(&mut self, p: Provider) {
        self.settings.save();
        agent::set_connected(self.settings.ai_on.as_deref().unwrap_or(&[]));
        media::ai_changed();
        if let Some(st) = self.statuses.get(p.id()).cloned() {
            self.on_status(st);
        }
        // 열려 있는 펫 만들기 창도 새 연결 상태로(머리 줄·크레딧·에이전트 AI)
        if let Some((_, v)) = &self.studio {
            let _ = v.evaluate_script("window.appAiChanged && window.appAiChanged()");
        }
    }

    /// [연결]: 앱이 이 AI 를 쓰기 시작. 이 컴퓨터에 로그인돼 있으면 계정 한 줄로 알리고, 아니면 그 AI 의 로그인(없으면 설치)부터
    fn ai_connect(&mut self, p: Provider) {
        let on = self.settings.ai_on.get_or_insert_with(Vec::new);
        if !on.iter().any(|x| x == p.id()) {
            on.push(p.id().to_owned());
        }
        log(format!("AI 연결: {}", p.id()));
        match self.statuses.get(p.id()).cloned() {
            Some(s) if s.logged_in => {
                let what = if s.plan.is_empty() { lang::t("로그인 확인됨").to_owned() } else { s.plan.clone() };
                self.to_main(json!({ "type": "toast", "text": lang::tf("{ai} 연결했어요 — 이 컴퓨터의 {what}", &[("ai", &p.label()), ("what", &what)]) }));
            }
            Some(_) => {
                self.connecting = Some(p);
                self.login(p);
            }
            None => {
                // 켤 때 확인이 아직 안 끝남 — 로그인돼 있는 AI 에 로그인 창을 띄우지 않게 확인부터
                self.connecting = Some(p);
                self.connect_wait = Some(p);
                if self.checking.insert(p.id()) {
                    let proxy = self.proxy.clone();
                    std::thread::spawn(move || {
                        let _ = proxy.send_event(UserEvent::Status(agent::check(p)));
                    });
                }
            }
        }
        self.ai_on_changed(p);
    }

    /// [연결 끊기]: 앱이 이 AI 를 더 쓰지 않음(이 컴퓨터의 로그인은 그대로 — 지우려면 [이 컴퓨터에서 로그아웃])
    fn ai_disconnect(&mut self, p: Provider) {
        if let Some(on) = self.settings.ai_on.as_mut() {
            on.retain(|x| x != p.id());
        }
        if self.connecting == Some(p) {
            self.connecting = None;
        }
        if self.connect_wait == Some(p) {
            self.connect_wait = None;
        }
        log(format!("AI 연결 끊음: {}", p.id()));
        let users: Vec<String> = self.settings.pets.iter().filter(|x| !x.is_icon() && x.provider == p.id()).map(|x| x.name.clone()).collect();
        let tail = if users.is_empty() { String::new() } else { lang::tf(" · {users}{j_t} 다른 AI 를 고르거나 다시 연결할 때까지 대화를 쉬어요", &[("users", &users.join("·")), ("j_t", &josa(users.last().map_or("", |s| s.as_str()), "은", "는"))]) };
        self.to_main(json!({ "type": "toast", "text": lang::tf("{ai} 연결을 끊었어요 — 앱이 더는 {ai} 를 쓰지 않아요{tail}", &[("ai", &p.label()), ("tail", &tail)]) }));
        self.ai_on_changed(p);
    }

    /// 이 컴퓨터에서 그 AI 로그아웃까지(연결을 끊은 뒤 사람이 고를 때만) — 끝나면 상태를 다시 읽음
    fn ai_logout(&mut self, p: Provider) {
        if agent::is_connected(p) {
            self.ai_disconnect(p);
        }
        let proxy = self.proxy.clone();
        self.checking.insert(p.id());
        std::thread::spawn(move || {
            let r = agent::logout(p);
            log(format!("AI 로그아웃 {}: {}", p.id(), r.as_ref().map_or_else(|e| e.as_str(), |_| "됨")));
            let _ = proxy.send_event(UserEvent::Status(agent::check(p)));
            if let Err(e) = r {
                let _ = proxy.send_event(UserEvent::Toast(e));
            }
        });
        self.to_main(json!({ "type": "toast", "text": lang::tf("이 컴퓨터에서 {program} 로그아웃하는 중이에요", &[("program", &p.program())]) }));
    }

    fn login(&mut self, p: Provider) {
        // 이미 찾아 둔 자리 먼저(찾기는 판 묻기로 오래 걸릴 수 있어 창 실에서 하지 않게)
        let known = self.statuses.get(p.id()).filter(|s| s.installed).map(|s| std::path::PathBuf::from(&s.path)).filter(|x| x.is_file());
        let Some(program) = known.or_else(|| agent::find(p)) else {
            self.install(p);
            return;
        };
        if p == Provider::Orca {
            // Orca 는 계정을 앱이 관리 — 앱을 켜고 상태를 다시 읽음
            let path = agent::child_path().to_owned();
            std::thread::spawn(move || {
                let mut c = std::process::Command::new(&program);
                c.args(["open", "--json"]).env("PATH", path).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
                platform::prepare_child(&mut c);
                let _ = c.status();
            });
            log("Orca 앱 켜기");
            self.watch(p);
            return;
        }
        match platform::open_login_terminal(p.id(), &program, p.login_args(), agent::child_path()) {
            Ok(()) => {
                log(format!("로그인 창 띄움: {}", p.id()));
                self.watch(p);
            }
            Err(e) => {
                log(format!("로그인 창을 띄우지 못했습니다({}): {e}", p.id()));
                self.to_main(json!({ "type": "toast", "text": lang::tf("로그인 창을 띄우지 못했어요: {e}", &[("e", &e)]) }));
            }
        }
    }

    // ---------- 대화 기록 ----------

    fn hist(&mut self, id: &str) -> &mut Vec<Msg> {
        self.histories.entry(id.to_owned()).or_insert_with(|| config::load_history(id))
    }

    fn push(&mut self, id: &str, mut m: Msg) {
        let h = self.hist(id);
        m.seq = h.last().map_or(1, |x| x.seq + 1);
        h.push(m.clone());
        let missed = m.role != "user" && !(self.main_view.is_some() && self.main_ready);
        self.to_main(json!({ "type": "push", "pet": id, "msg": m }));
        if missed {
            // 대화창 웹 화면이 없는 동안 온 답 — 다시 열 때 안 읽음 표시가 붙게 남겨 둠
            if !self.main_keep.is_object() {
                self.main_keep = json!({});
            }
            let list = self.main_keep.as_object_mut().map(|o| o.entry("unread").or_insert_with(|| json!([])));
            if let Some(Value::Array(a)) = list {
                if !a.iter().any(|x| x.as_str() == Some(id)) {
                    a.push(json!(id));
                }
            }
        }
        self.mark_dirty(id);
    }

    fn mark_dirty(&mut self, id: &str) {
        self.dirty.insert(id.to_owned());
        if self.save_at.is_none() {
            self.save_at = Some(Instant::now() + Duration::from_secs(1));
        }
    }

    /// 저장하면서 메모리에는 최근 것만 남김. 일하는 중엔 답 자리 번호(Run::idx)가 어긋나지 않게 끝난 뒤에 자름
    fn save_hist(&mut self, id: &str) {
        let busy = self.runs.contains_key(id);
        let Some(h) = self.histories.get_mut(id) else { return };
        if !busy {
            config::trim_history(id, h);
        }
        config::save_history(id, h);
    }

    /// 새 대화 — 이어 말하기를 끊고 대화 기록은 펫 폴더 `지난 대화/` 로 옮김. 기억은 그대로.
    /// 옮긴 것이 확인된 뒤에만 지금 대화를 비움 — 못 옮겼으면(디스크 참·권한 없음·폴더 자리에 파일 …) 대화를 그대로 두고 알림
    fn new_chat(&mut self, id: &str) {
        let h = self.hist(id).clone();
        let saved = if h.is_empty() { Ok(()) } else { config::archive_chat(id, &h) }.and_then(|()| config::clear_history(id));
        if let Err(why) = saved {
            let why = match why {
                config::ChatSaveFail::Full => lang::t("디스크가 가득 찼어요").to_owned(),
                config::ChatSaveFail::Denied => lang::t("쓸 권한이 없어요").to_owned(),
                config::ChatSaveFail::FileInPlace => lang::t("'지난 대화' 자리에 파일이 있어요").to_owned(),
                config::ChatSaveFail::Other(e) => e,
            };
            config::log(format!("새 대화: 지난 대화를 옮기지 못해 대화를 그대로 둠 — {why}"));
            self.to_main(json!({ "type": "toast", "text": lang::tf("지난 대화를 저장하지 못해 대화를 그대로 뒀어요: {why}", &[("why", &why)]) }));
            return;
        }
        self.hist(id).clear();
        agent::drop_warm(&config::pet_dir(id));
        if let Some(p) = self.settings.pet_mut(id) {
            p.sessions.clear();
            p.seen.clear();
        }
        self.settings.save();
        self.send_history(id);
    }

    // ---------- 일 시키기 ----------

    /// 펫에게 일을 시킴(사람 말·예약·회고). 그 펫이 일하는 중이면 예약·회고는 줄 세움
    fn ask(&mut self, id: &str, ask: Ask) {
        let Some(pet) = self.settings.pet(id).cloned() else { return };
        if pet.is_icon() {
            return; // 아이콘 펫은 AI 일을 하지 않음
        }
        if self.runs.contains_key(id) {
            if !matches!(ask, Ask::Chat(_) | Ask::Pet { .. }) {
                self.queue.push((id.to_owned(), ask));
            }
            return;
        }
        let provider = self.provider_of(&pet);
        if !self.models.contains_key(provider.id()) {
            self.refresh_models(provider); // 받아 둔 목록이 없으면 일하는 김에
        }
        let tag = ask.tag();
        let before = self.hist(id).clone();
        self.push(id, Msg { role: "user".into(), provider: provider.id().into(), text: ask.shown(), ok: true, at: now_secs(), tag: tag.clone(), ..Default::default() });
        let program = provider.program();
        let blocked = match self.statuses.get(provider.id()) {
            Some(s) if !s.installed => Some(lang::tf("{program} 를 이 컴퓨터에서 찾지 못했어요. AI 연결에서 [설치 안내]를 봐 주세요.", &[("program", &program)])),
            Some(s) if !s.connected => Some(lang::tf("{ai} 는 아직 연결 안 됐어요. AI 연결에서 [연결]을 눌러 주세요.", &[("ai", &provider.label())])),
            Some(s) if !s.logged_in => Some(lang::tf("{program} 로그인이 필요해요. AI 연결에서 [로그인]을 눌러 주세요.", &[("program", &program)])),
            _ => None,
        };
        let model = pet.model(provider.id());
        let effort = self.effort_for(provider, model.as_deref(), pet.effort(provider.id()));
        let shown_model = model.clone().or_else(|| self.models.get(provider.id()).map(|l| l.current.clone()).filter(|c| !c.is_empty())).unwrap_or_default();
        let mut ai = Msg { role: "ai".into(), provider: provider.id().into(), model: shown_model, at: now_secs(), tag: tag.clone(), ..Default::default() };
        if let Some(why) = blocked {
            ai.error = why;
            self.push(id, ai);
            let ev = AgentEvent::Done { ok: false, stopped: false, error: Some(lang::t("연결이 필요해요").into()) };
            self.to_pet(json!({ "type": "agent", "pet": id, "tag": tag, "ev": ev }));
            return;
        }
        self.push(id, ai);
        let idx = self.hist(id).len() - 1;
        let session = pet.sessions.get(provider.id()).cloned();
        let seen = pet.seen.get(provider.id()).copied().unwrap_or(0);
        // 지금 시각(AI 프로그램은 시각을 몰라 "몇 시야?"에 못 답하거나 지어냄) + 말로 맡긴 알림(앱이 먼저 함)
        let note = match &ask {
            Ask::Chat(t) => {
                let n = self.remind_from(id, t);
                if n.is_empty() { self.order_from(id, t) } else { n }
            }
            _ => String::new(),
        };
        let lead = format!("[지금: {}]{}\n", pets::now_line(), if note.is_empty() { String::new() } else { format!("\n{note}") });
        let prompt = match &ask {
            Ask::Chat(t) => pets::with_carryover(&format!("{lead}{t}"), &before, session.is_some(), seen),
            Ask::Schedule { title, prompt } => pets::with_carryover(&format!("[예약: {title}] {prompt}"), &before, session.is_some(), seen),
            Ask::Retro => pets::retro_prompt(&pet, &pets::today()),
            Ask::Pet { from, text } => pets::with_carryover(
                &format!("[펫 {from}{} 보낸 말] {text}\n(네 대답이 {from}에게 그대로 전해져. 짧게 대답해.)", josa(from, "이", "가")),
                &before,
                session.is_some(),
                seen,
            ),
        };
        let others: Vec<String> = self
            .settings
            .pets
            .iter()
            .filter(|p| p.id != pet.id)
            .map(|p| {
                if p.is_icon() {
                    format!("{}(아이콘 펫 — 부르면 {} 열림)", p.name, open_name(std::path::Path::new(p.open.trim())))
                } else {
                    format!("{}(AI 펫 · {})", p.name, self.provider_of(p).label())
                }
            })
            .collect();
        // Orca·Gemini·OpenCode 는 부르기 도구를 붙일 수 없음(그 프로그램이 정한 도구 그대로 — 그 사람의 설정 파일을 고치지 않으려고)
        let tools = matches!(provider, Provider::Claude | Provider::Codex);
        let system = pets::system_prompt(&pet, program, &others, &pets::memory_text(&pet.id), tools);
        // 다른 펫이 있으면 부르기 도구(이 실행 파일)를 덧붙임
        let mcp = if others.is_empty() || !tools { None } else { std::env::current_exe().ok().map(|exe| (exe, bridge::mcp_args(&pet.id, &config::data_dir()))) };
        let dir = config::pet_dir(&pet.id);
        let _ = std::fs::create_dir_all(config::retro_dir(&pet.id));
        let job_id = self.next_job;
        self.next_job += 1;
        let proxy = std::sync::Mutex::new(self.proxy.clone());
        let pet_id = id.to_owned();
        let mut tried: Vec<String> = Vec::new();
        if let Some(m) = model.clone().or_else(|| self.models.get(provider.id()).map(|l| l.current.clone()).filter(|c| !c.is_empty())) {
            tried.push(m);
        }
        let again = Again {
            prompt: prompt.clone(),
            system: system.clone(),
            session: session.clone(),
            cwd: self.settings.work_dir(),
            add_dirs: vec![dir.clone()],
            tried,
            effort: pet.effort(provider.id()),
            mcp: mcp.clone(),
        };
        let task = agent::Task { provider, prompt, cwd: self.settings.work_dir(), session, model, effort, system, add_dirs: vec![dir], mcp, name: pet.name.clone(), look: false };
        match agent::start(task, move |ev| {
            if let Ok(p) = proxy.lock() {
                let _ = p.send_event(UserEvent::Agent { pet: pet_id.clone(), job: job_id, ev });
            }
        }) {
            Ok(job) => {
                log(format!("{} 일 시작({})", pet.name, if tag.is_empty() { "대화" } else { &tag }));
                self.runs.insert(id.to_owned(), Run { id: job_id, provider, job, idx, tag: tag.clone(), retro: matches!(ask, Ask::Retro), again, switched: None, after_step: false });
                self.to_main(json!({ "type": "busy", "pet": id, "on": true }));
                self.to_pet(json!({ "type": "busy", "pet": id, "on": true }));
            }
            Err(e) => {
                log(format!("일을 시작하지 못했습니다: {e}"));
                self.hist(id)[idx].error = e.clone();
                self.mark_dirty(id);
                let ev = AgentEvent::Done { ok: false, stopped: false, error: Some(e) };
                self.to_main(json!({ "type": "agent", "pet": id, "ev": ev }));
                self.to_pet(json!({ "type": "agent", "pet": id, "tag": tag, "ev": ev }));
            }
        }
    }

    /// 멈추기 — 생각 중·도구 실행 중·멈춘 듯한 때 어디서든 바로 먹게.
    /// 자식 프로그램이 끝났다는 소식(출력 끝)을 기다리지 않고 앱이 먼저 '멈췄어요'로 끝냄 — 출력 줄을 쥔 손자 프로그램이
    /// 남거나(따로 떨어져 나간 명령) 프로그램이 안 죽으면 그 소식이 오지 않아 화면이 '생각 중'에 갇혔음.
    /// 그 뒤에 오는 그 일의 소식은 번호가 달라 버려짐(on_agent). 줄 서 있던 예약·회고도 지움.
    fn stop_run(&mut self, id: &str) {
        self.queue.retain(|(p, _)| p != id);
        let Some(r) = self.runs.get(id) else { return };
        log("멈춤 누름");
        r.job.stop();
        let job = r.id;
        self.voice_runs.remove(id);
        voice::hush(id); // 그 펫이 말하던 소리도
        self.on_agent(id, job, AgentEvent::Done { ok: false, stopped: true, error: None });
    }

    fn on_agent(&mut self, id: &str, job: u64, ev: AgentEvent) {
        let Some(run) = self.runs.get(id).filter(|r| r.id == job) else { return };
        let (provider, idx, tag, retro, switched) = (run.provider, run.idx, run.tag.clone(), run.retro, run.switched.clone());
        // 이 계정으로 못 쓰는 모델 → 목록의 다음 모델로 다시(되면 그 펫에 기억)
        if let AgentEvent::Done { ok: false, stopped: false, error: Some(e) } = &ev {
            if e.contains("model_not_found") || e.contains("not supported when using Codex with a ChatGPT account") {
                if self.retry_other_model(id) {
                    return;
                }
            }
        }
        let ev = match ev {
            AgentEvent::Done { ok, stopped, error } => AgentEvent::Done { ok, stopped, error: error.map(|e| friendly_error(&e)) },
            e => e,
        };
        let mut fresh = false;
        match &ev {
            AgentEvent::Session { id: sid } => {
                if let Some(p) = self.settings.pet_mut(id) {
                    if p.sessions.get(provider.id()) != Some(sid) {
                        p.sessions.insert(provider.id().to_owned(), sid.clone());
                        self.settings.save();
                    }
                }
            }
            AgentEvent::Model { name } => self.hist(id)[idx].model = name.clone(),
            // 답은 마지막 글만 — 한 일 뒤에 새 글이 오면 앞 글은 ctx 로
            AgentEvent::Text { text } => {
                let after = self.runs.get_mut(id).is_some_and(|r| std::mem::take(&mut r.after_step));
                let m = &mut self.hist(id)[idx];
                if after && !m.text.trim().is_empty() {
                    let prev = std::mem::take(&mut m.text);
                    if !m.ctx.is_empty() {
                        m.ctx.push_str("\n\n");
                    }
                    m.ctx.push_str(prev.trim());
                    m.text.push_str(text.trim_start());
                    fresh = true;
                } else {
                    m.text.push_str(if m.text.is_empty() { text.trim_start() } else { text });
                }
            }
            AgentEvent::Step { label, detail } => {
                if let Some(r) = self.runs.get_mut(id) {
                    r.after_step = true;
                }
                let line = if detail.is_empty() { label.clone() } else { format!("{label} · {detail}") };
                self.hist(id)[idx].steps.push(line);
            }
            AgentEvent::Notice { text, .. } => self.hist(id)[idx].steps.push(format!("!{text}")),
            AgentEvent::Done { ok, stopped, error } => {
                // AI 가 답 끝에 적은 움직임 한 줄(앱이 말에서 못 알아들은 것 — order.rs from_ai): 읽어 움직이고 화면 글에선 지움
                if *ok && !retro {
                    let now = chrono::Local::now();
                    if let Some((req, rest)) = order::from_ai(&self.hist(id)[idx].text, &now) {
                        // 그만은 맡긴 움직임이 있을 때만(괜히 저장·알림하지 않게) — 그 줄은 어느 쪽이든 답에서 뺌
                        if req != order::Req::Stop || self.settings.pet(id).is_some_and(|p| p.order.is_some()) {
                            let _ = self.apply_order(id, req, &now);
                        }
                        self.hist(id)[idx].text = rest.clone();
                        let fix = json!({ "kind": "text", "text": rest, "replace": true }); // 지금 글을 통째로 바꿈(앞 글을 "일하는 동안 한 말"로 옮기지 않음)
                        self.to_main(json!({ "type": "agent", "pet": id, "ev": fix }));
                        self.to_pet(json!({ "type": "agent", "pet": id, "tag": tag, "ev": fix }));
                    }
                }
                let seq = {
                    let m = &mut self.hist(id)[idx];
                    m.ok = *ok;
                    m.error = if *stopped { "멈췄어요".into() } else { error.clone().unwrap_or_default() };
                    m.seq
                };
                let lost_session = error.as_deref().is_some_and(|e| e.starts_with(LOST_SESSION) || e.starts_with(lang::t("앞 대화를 찾지 못했어요")));
                let mut switched_note = None;
                if let Some(p) = self.settings.pet_mut(id) {
                    if *ok {
                        p.seen.insert(provider.id().to_owned(), seq);
                        if retro {
                            p.retro_at = now_secs();
                        }
                        if let Some(m) = &switched {
                            set_model(p, provider.id(), m);
                            switched_note = Some(lang::tf("{name} 는 앞으로 {m} 모델로 답해요(먼저 고른 모델은 이 계정으로 못 써요). 펫 설정에서 바꿀 수 있어요.", &[("name", &p.name), ("m", &m)]));
                        }
                    }
                    if lost_session {
                        p.sessions.remove(provider.id());
                        p.seen.remove(provider.id());
                    }
                }
                self.settings.save();
                self.runs.remove(id);
                if self.voice_runs.remove(id) && *ok {
                    self.voice_reply(id, idx);
                }
                // 다른 펫이 보낸 말이었으면 대답을 그 펫(AI)에게 돌려줌
                if let Some(tx) = self.pet_calls.remove(id) {
                    let name = self.settings.pet(id).map(|p| p.name.clone()).unwrap_or_default();
                    let m = &self.hist(id)[idx];
                    let (text, err) = (m.text.trim().chars().take(4000).collect::<String>(), m.error.clone());
                    let r = if !*ok {
                        Err(format!("{name}{} 대답하지 못했어요: {}", josa(&name, "이", "가"), if err.is_empty() { "까닭 모름".into() } else { err }))
                    } else if text.is_empty() {
                        Ok(format!("{name}{} 말없이 끝냈어요", josa(&name, "이", "가")))
                    } else {
                        Ok(format!("{name}의 대답: {text}"))
                    };
                    let _ = tx.send(r);
                }
                self.save_hist(id);
                self.dirty.remove(id);
                if let Some(n) = switched_note {
                    log(&n);
                    self.send_pets();
                    self.push(id, Msg { role: "note".into(), text: n, ok: true, at: now_secs(), ..Default::default() });
                }
            }
        }
        let done = matches!(ev, AgentEvent::Done { .. });
        if !done && !matches!(ev, AgentEvent::Session { .. }) {
            self.mark_dirty(id);
        }
        let mut evj = serde_json::to_value(&ev).unwrap_or(Value::Null);
        if fresh {
            // 새 답의 첫 글 — 화면도 앞 글(일하는 동안 한 말)을 거두고 새로
            evj["fresh"] = json!(true);
            if let AgentEvent::Text { text } = &ev {
                evj["text"] = json!(text.trim_start());
            }
        }
        self.to_main(json!({ "type": "agent", "pet": id, "ev": evj }));
        self.to_pet(json!({ "type": "agent", "pet": id, "tag": tag, "ev": evj }));
        if done {
            self.to_main(json!({ "type": "busy", "pet": id, "on": false }));
            self.to_pet(json!({ "type": "busy", "pet": id, "on": false }));
            if let Some(i) = self.queue.iter().position(|(p, _)| p == id) {
                let (p, a) = self.queue.remove(i);
                self.ask(&p, a);
            }
        }
    }

    /// 모델을 못 써서 끝난 일을 목록의 다음 모델로 다시 시작(쓸 모델이 없거나 너무 여러 번이면 false)
    fn retry_other_model(&mut self, id: &str) -> bool {
        let Some(run) = self.runs.get(id) else { return false };
        let failed = run.switched.clone().or_else(|| run.again.tried.last().cloned());
        if let Some(f) = &failed {
            self.bad_models.insert(f.clone());
        }
        let provider = run.provider;
        let next = self.models.get(provider.id()).and_then(|l| {
            l.models
                .iter()
                .map(|m| m.id.clone())
                .filter(|m| m.starts_with("gpt-") || provider == Provider::Claude)
                .find(|m| !run.again.tried.contains(m) && !self.bad_models.contains(m))
        });
        let Some(next) = next.filter(|_| run.again.tried.len() < 6) else { return false };
        let Some(mut run) = self.runs.remove(id) else { return false };
        run.again.tried.push(next.clone());
        let a = run.again.clone();
        let notice = lang::tf("{model} 모델은 이 계정으로 못 써서 {next} 로 다시 해요", &[("model", &failed.as_deref().unwrap_or(lang::t("기본"))), ("next", &next)]);
        log(&notice);
        {
            let m = &mut self.hist(id)[run.idx];
            m.text.clear();
            m.ctx.clear();
            m.error.clear();
            m.model = next.clone();
            m.steps.push(format!("!{notice}"));
        }
        let ev = AgentEvent::Notice { text: notice, reset_at: None };
        self.to_main(json!({ "type": "agent", "pet": id, "ev": ev }));
        let job_id = self.next_job;
        self.next_job += 1;
        let proxy = std::sync::Mutex::new(self.proxy.clone());
        let pet_id = id.to_owned();
        let effort = self.effort_for(provider, Some(&next), a.effort.clone());
        let task = agent::Task {
            provider,
            prompt: a.prompt.clone(),
            cwd: a.cwd.clone(),
            session: a.session.clone(),
            model: Some(next.clone()),
            effort,
            system: a.system.clone(),
            add_dirs: a.add_dirs.clone(),
            mcp: a.mcp.clone(),
            name: self.settings.pet(id).map(|p| p.name.clone()).unwrap_or_default(),
            look: false,
        };
        match agent::start(task, move |ev| {
            if let Ok(p) = proxy.lock() {
                let _ = p.send_event(UserEvent::Agent { pet: pet_id.clone(), job: job_id, ev });
            }
        }) {
            Ok(job) => {
                self.runs.insert(id.to_owned(), Run { id: job_id, job, switched: Some(next), after_step: false, ..run });
                true
            }
            Err(e) => {
                log(format!("다른 모델로 다시 하지 못했습니다: {e}"));
                false
            }
        }
    }

    // ---------- 말로 맡긴 움직임(order.rs — "오후 6시까지 달려" · "계속 날아다녀") ----------

    /// 사람 말에서 움직임 부탁을 알아들으면 그 펫을 움직이고, AI 에게 붙일 한 줄([앱이 한 일])을 돌려줌. 아니면 빈 글
    fn order_from(&mut self, id: &str, text: &str) -> String {
        let now = chrono::Local::now();
        let Some(req) = order::parse(text, &now) else { return String::new() };
        // "그만"은 맡긴 움직임이 있을 때만 앱이 받음(아니면 그냥 대화)
        if req == order::Req::Stop && self.settings.pet(id).and_then(|p| p.order.as_ref()).is_none() {
            return String::new();
        }
        self.apply_order(id, req, &now)
    }

    /// 움직임 맡기기·그만 → 저장하고 펫 화면에 알림. AI 에게 붙일 한 줄을 돌려줌
    fn apply_order(&mut self, id: &str, req: order::Req, now: &chrono::DateTime<chrono::Local>) -> String {
        let tail = "다른 앱에 맡기라고 하거나 못 한다고 하지 마 — 앱이 이미 했어.";
        let Some(ch) = self.settings.pet(id).map(|p| p.character().to_owned()) else { return String::new() };
        let note = match req {
            order::Req::Stop => {
                if let Some(p) = self.settings.pet_mut(id) {
                    p.order = None;
                }
                log(format!("움직임 그만({id})"));
                self.to_pet(json!({ "type": "order", "pet": id, "order": null }));
                format!("[앱이 한 일] 주인 말을 듣고 아이콘펫 앱이 맡긴 움직임을 그만두고 너를 평소대로 다니게 했어. 주인에게 짧게 확인해 줘. {tail}")
            }
            order::Req::Set { act, area, until, bar } => {
                let (art, sub) = order::art_for(&act, &char_moves(&ch));
                // 타임바는 달리기·걷기 그림이 있을 때만(없어서 제자리에 있게 되면 타임바가 아님)
                let bar = if matches!(art.as_str(), "run" | "walk") && until.is_some() { bar } else { String::new() };
                let o = order::Order { act: art, area, until: until.map(|t| t.timestamp()).unwrap_or(0), since: now.timestamp(), bar };
                let line = if o.bar.is_empty() { format!("{} {} {}", order::until_ko(o.until, now), order::area_ko(&o.area), order::act_ko(&act)) } else { order::bar_line(&o) };
                log(format!("움직임 맡김({id}): {line} → {}", o.act));
                self.to_pet(json!({ "type": "order", "pet": id, "order": o }));
                let timebar = !o.bar.is_empty();
                let done_say = order::bar_done_say(&order::Order { until: o.until, ..o.clone() }, o.until).unwrap_or_default();
                if let Some(p) = self.settings.pet_mut(id) {
                    p.order = Some(o);
                }
                let sub = sub.map(|s| format!(" 다만 {s} — 주인에게 그렇게 말해 줘.")).unwrap_or_default();
                let fly = if act == "fly" { " 바탕화면에서 한꺼번에 날 수 있는 펫은 두 마리까지라, 이미 둘이 날고 있으면 먼저 날던 펫이 내려와." } else { "" };
                if timebar {
                    format!("[앱이 한 일] 주인 말을 듣고 아이콘펫 앱이 너를 움직이기 시작했어: {line}. 타임바처럼 출발한 쪽 화면 끝에서 정한 시각에 딱 맞춰 반대쪽 끝에 닿도록 일정한 속도로 한 방향으로만 가고(왔다 갔다 하지 않아, 아주 느려도 계속 나아가), 끝나면 멈춰서 기뻐하며 \"{done_say}\"라고 말한 뒤 평소대로 돌아가. 주인이 \"그만\"이라고 하면 그 자리에서 멈춰.{sub} 주인에게 확인할 땐 꼭 시작·끝 시각을 넣어 말해 줘(예: \"{line} 할게요\"). {tail}")
                } else {
                    format!("[앱이 한 일] 주인 말을 듣고 아이콘펫 앱이 너를 움직이기 시작했어: {line}.{sub}{fly} 때가 되거나 주인이 \"그만\"이라고 하면 평소대로 돌아가. 주인에게 짧게 확인해 줘. {tail}")
                }
            }
        };
        self.settings.save();
        self.remind_at = Instant::now(); // 끝 시각에 깨어나도록 다시 셈
        note
    }

    /// 때가 지난 움직임은 평소대로(펫이 한마디)
    fn check_orders(&mut self) {
        let ts = chrono::Local::now().timestamp();
        let done: Vec<(String, order::Order)> = self.settings.pets.iter().filter_map(|p| p.order.clone().filter(|o| o.until > 0 && o.until <= ts).map(|o| (p.id.clone(), o))).collect();
        for (id, o) in &done {
            if let Some(p) = self.settings.pet_mut(id) {
                p.order = None;
            }
            log(format!("움직임 끝({id}) — 평소대로"));
            // 타임바는 끝 자리에서 기뻐하며 "1시간 다 달렸어요!"(펫 화면이 그 자리로 놓음)
            let say = order::bar_done_say(o, ts).unwrap_or_default();
            self.to_pet(json!({ "type": "order", "pet": id, "order": null, "done": true, "bar": if say.is_empty() { "" } else { o.bar.as_str() }, "say": say }));
        }
        if !done.is_empty() {
            self.settings.save();
        }
    }

    // ---------- 말로 맡긴 알림(remind.rs — "3시 55분 되면 알려 줘") ----------

    /// 사람 말에서 알림 부탁을 알아들으면 예약·목록·지우기를 하고, AI 에게 붙일 한 줄([앱이 한 일])을 돌려줌. 아니면 빈 글
    fn remind_from(&mut self, id: &str, text: &str) -> String {
        let now = chrono::Local::now();
        let Some(req) = remind::parse(text, &now) else { return String::new() };
        let tail = "휴대폰·다른 앱에 맡기라고 하거나 못 한다고 하지 마 — 앱이 이미 했어.";
        let note = match req {
            remind::Req::Add { at, what, every, days } => {
                let r = remind::Reminder { id: config::new_id("r"), pet: id.to_owned(), at: at.timestamp(), what, every, days, hm: at.format("%H:%M").to_string(), made: now.timestamp() };
                let line = remind::line(&r, &now);
                log(format!("알림 맡김({id}): {line}"));
                self.settings.reminders.push(r);
                format!("[앱이 한 일] 주인 말을 듣고 아이콘펫 앱이 알림을 예약했어: {line}. 그때 네가 화면 가운데로 와서 말풍선(소리를 켜 뒀으면 소리도)과 컴퓨터 알림으로 알려 줘. 주인에게 \"{line}에 알려 줄게\"처럼 짧게 확인해 줘. {tail}")
            }
            remind::Req::List => {
                let list: Vec<String> = self.settings.reminders.iter().map(|r| remind::line(r, &now)).collect();
                if list.is_empty() {
                    format!("[앱이 한 일] 지금 예약된 알림이 없어. 주인에게 그렇게 말하고, 시각을 말해 주면 맡을 수 있다고 해 줘. {tail}")
                } else {
                    format!("[앱이 한 일] 지금 예약된 알림({}개): {}. 이 목록 그대로 짧게 알려 줘. {tail}", list.len(), list.join(" / "))
                }
            }
            remind::Req::Delete { hm, all } => {
                let before: Vec<remind::Reminder> = self.settings.reminders.clone();
                let gone: Vec<remind::Reminder> = if all {
                    before.clone()
                } else if let Some(hm) = hm {
                    before.iter().filter(|r| remind::matches(r, hm)).cloned().collect()
                } else if before.len() == 1 {
                    before.clone()
                } else {
                    Vec::new()
                };
                self.settings.reminders.retain(|r| !gone.iter().any(|g| g.id == r.id));
                let left: Vec<String> = self.settings.reminders.iter().map(|r| remind::line(r, &now)).collect();
                if gone.is_empty() {
                    format!("[앱이 한 일] 지울 알림을 못 골랐어(맞는 시각 없음). 남은 알림: {}. 어느 것을 지울지 시각으로 다시 말해 달라고 해 줘. {tail}", if left.is_empty() { "없음".into() } else { left.join(" / ") })
                } else {
                    log(format!("알림 지움({id}): {}개", gone.len()));
                    format!("[앱이 한 일] 알림을 지웠어: {}. 남은 알림: {}. 짧게 확인해 줘. {tail}", gone.iter().map(|r| remind::line(r, &now)).collect::<Vec<_>>().join(" / "), if left.is_empty() { "없음".into() } else { left.join(" / ") })
                }
            }
        };
        self.settings.save();
        self.send_reminders();
        self.remind_at = Instant::now();
        note
    }

    /// 대화창(설정 '알림' 칸)에 알림 목록
    fn send_reminders(&self) {
        let now = chrono::Local::now();
        let names: HashMap<&str, &str> = self.settings.pets.iter().map(|p| (p.id.as_str(), p.name.as_str())).collect();
        let mut list: Vec<&remind::Reminder> = self.settings.reminders.iter().collect();
        list.sort_by_key(|r| r.at);
        let v: Vec<Value> = list.iter().map(|r| json!({ "id": r.id, "line": remind::line(r, &now), "pet": names.get(r.pet.as_str()).copied().unwrap_or("") })).collect();
        self.to_main(json!({ "type": "reminders", "list": v }));
    }

    /// 때가 된 알림을 울림(꺼진 사이 지난 것도 켜자마자 한 번) → 되풀이는 다음 때로. 다음 볼 때를 다음 알림에 맞춤(길어도 20초)
    fn check_reminders(&mut self) {
        self.check_orders();
        let now = chrono::Local::now();
        let ts = now.timestamp();
        let due: Vec<remind::Reminder> = self.settings.reminders.iter().filter(|r| r.at <= ts).cloned().collect();
        if !due.is_empty() {
            self.settings.reminders.retain(|r| r.at > ts);
            for r in &due {
                if let Some(n) = remind::after_fire(r, &now) {
                    self.settings.reminders.push(n);
                }
            }
            self.settings.save();
            self.send_reminders();
            for r in &due {
                self.ring(r, ts - r.at > 120);
            }
        }
        let wait = self.settings.reminders.iter().map(|r| r.at - chrono::Local::now().timestamp()).min().unwrap_or(20).clamp(1, 20);
        let mut wait_ms = wait as u64 * 1000 - 500;
        // 맡긴 움직임(타임바)은 끝 시각에 딱 맞춰 마무리("1시간 다 달렸어요!") — 끝 시각에 깨어남
        let now_ms = chrono::Local::now().timestamp_millis();
        for o in self.settings.pets.iter().filter_map(|p| p.order.as_ref()).filter(|o| o.until > 0) {
            wait_ms = wait_ms.min((o.until * 1000 - now_ms + 30).max(30) as u64);
        }
        self.remind_at = Instant::now() + Duration::from_millis(wait_ms);
    }

    /// 알림 울리기 — 맡긴 펫이 화면 가운데로 와서 큰 말풍선(펫 화면), 대화 기록 한 줄, 컴퓨터 알림, 앱 소리가 켜져 있으면 목소리.
    /// 맡긴 펫이 없어졌으면 다른 AI 펫이, 펫을 숨겼으면 컴퓨터 알림·소리만
    fn ring(&mut self, r: &remind::Reminder, late: bool) {
        use chrono::{TimeZone, Timelike};
        let Some(at) = chrono::Local.timestamp_opt(r.at, 0).single() else { return };
        let pet = self.settings.pet(&r.pet).filter(|p| !p.is_icon()).or_else(|| self.settings.pets.iter().find(|p| !p.is_icon())).cloned();
        let hm = remind::hm_ui(at.hour(), at.minute());
        let text = match (late, r.what.is_empty()) {
            (true, true) => lang::tf("{hm} 알림이었어 — 앱이 꺼져 있던 사이 지났어", &[("hm", &hm)]),
            (true, false) => lang::tf("{hm} 알림이었어: {what} — 앱이 꺼져 있던 사이 지났어", &[("hm", &hm), ("what", &r.what)]),
            (false, true) => lang::tf("{hm}이야! 알려 달라던 시간이야", &[("hm", &hm)]),
            (false, false) => lang::tf("{hm} — {what} 시간이야!", &[("hm", &hm), ("what", &r.what)]),
        };
        let sound = self.settings.voice_reply && pet.as_ref().is_none_or(|p| !p.voice_off);
        log(format!("알림 울림: {} ({})", remind::line(r, &chrono::Local::now()), pet.as_ref().map_or("펫 없음", |p| p.name.as_str())));
        let name = pet.as_ref().map_or(lang::t(config::DISPLAY_NAME).to_owned(), |p| p.name.clone());
        platform::notify(&lang::tf("{name} · 알림", &[("name", &name)]), &text, sound);
        let Some(p) = pet else { return };
        if !self.settings.pet_hidden {
            // 여러 모니터: 마우스가 있는 화면으로 판을 옮겨 그 가운데로(판이 아니면 펫 창 자리 그대로)
            if let (Some(ov), Some((mx, my, _))) = (self.board.as_ref(), platform::mouse()) {
                let screens = platform::screens();
                if let Some(i) = screens.iter().position(|s| s.work.contains((mx, my))) {
                    if screens[i].work != ov.work {
                        self.board_to(screens[i].work, i, screens.len());
                    }
                }
            }
            self.to_pet(json!({ "type": "alarm", "pet": p.id, "text": text, "ms": 30000 }));
        }
        self.push(&p.id, Msg { role: "ai".into(), text: format!("⏰ {text}"), ok: true, at: now_secs(), tag: "알림".into(), ..Default::default() });
        if sound {
            let mute = self.voice.as_ref().map(voice::Voice::mute_flag).unwrap_or_default();
            let v = voice_of(&p);
            if tts::needs_model(&v) {
                self.tts_ensure();
            }
            let (px, pid) = (self.proxy.clone(), p.id.clone());
            voice::speak(text, v, pid.clone(), voice::Kind::Reply, mute, move |why| {
                let _ = px.send_event(UserEvent::Voice(voice::Event::SpeakFail(pid, why)));
            });
        }
    }

    /// 예약 때가 된 것들을 돌림(자동 회고는 지난 회고 뒤 나눈 말이 있을 때만)
    fn check_schedules(&mut self) {
        let now = chrono::Local::now();
        let mut todo: Vec<(String, Ask, bool)> = Vec::new();
        for p in &mut self.settings.pets {
            for sc in &mut p.schedules {
                if pets::due(sc, &now) {
                    sc.last = now_secs();
                    let a = if sc.kind == "retro" { Ask::Retro } else { Ask::Schedule { title: sc.title.clone(), prompt: sc.prompt.clone() } };
                    todo.push((p.id.clone(), a, sc.kind == "retro"));
                }
            }
        }
        if todo.is_empty() {
            return;
        }
        self.settings.save();
        for (id, a, retro) in todo {
            if retro {
                let Some(p) = self.settings.pet(&id).cloned() else { continue };
                if !pets::retro_needed(&p, self.hist(&id)) {
                    log(format!("{} 회고 건너뜀(지난 회고 뒤 나눈 말 없음)", p.name));
                    continue;
                }
            }
            log(format!("예약 때: {id} {}", a.tag()));
            self.ask(&id, a);
        }
    }

    // ---------- 작업 폴더 ----------

    /// 펫 자료(펫·캐릭터·지운 것)를 다른 곳으로 — 쓰는 중인 파일이 없게 다시 켜면서 옮김(켤 때 pets_move_now). 안 되는 곳이면 그 자리에서 까닭
    fn move_pets_to(&mut self, to: std::path::PathBuf) {
        if let Err(e) = home::pets_move_check(&home::pets_home(), &to) {
            self.to_main(json!({ "type": "toast", "text": lang::tf("옮기지 못해요: {e}", &[("e", &e)]) }));
            return;
        }
        log(format!("펫 자료 옮기기: {} → {} (다시 켜며)", home::pets_home().display(), to.display()));
        self.settings.pets_move_to = Some(to);
        self.settings.pets_move_err.clear();
        self.settings.save();
        self.to_main(json!({ "type": "toast", "text": lang::t("펫 자료를 옮기려고 잠깐 다시 켜요") }));
        if let Ok(exe) = std::env::current_exe() {
            let _ = std::process::Command::new(exe).env("MYPET_RELAUNCH", "1").spawn();
        }
        std::process::exit(0);
    }

    fn uninstall_app(&mut self) {
        // 스토어 판 — 지우기는 윈도우 설정 › 설치된 앱(스토어가 지움). 펫·자료 폴더는 그대로 남음
        #[cfg(windows)]
        if store::on() {
            platform::open_path(std::path::Path::new("ms-settings:appsfeatures"));
            return;
        }
        #[cfg(windows)]
        {
            let exe = Some(install::app_exe()).filter(|e| e.is_file() && !install::dev_run()).or_else(|| std::env::current_exe().ok());
            match exe.map(|e| std::process::Command::new(e).arg(install::UNINSTALL_ARG).spawn()) {
                Some(Ok(_)) => log("지우기 창을 띄움"),
                Some(Err(e)) => self.to_main(json!({ "type": "toast", "text": lang::tf("지우기 창을 띄우지 못했어요: {e}", &[("e", &e)]) })),
                None => {}
            }
        }
        #[cfg(target_os = "macos")]
        if let Some(all) = install::ask_uninstall_mac() {
            self.stop_work();
            log("끝내기(지움)");
            install::uninstall_mac(all);
            self.quit = true;
        }
    }

    fn open_work_dir(&self) {
        let d = self.settings.work_dir();
        let _ = std::fs::create_dir_all(&d);
        platform::open_path(&d);
    }

    /// 펫 묶음 넣기 — 펫 만들기 창에서 받은 zip 을 골라 이 컴퓨터 캐릭터로.
    /// 그림 바꾸기는 몇 초 걸릴 수 있어 다른 실에서(그동안 펫·마우스 통과는 그대로)
    fn import_pack(&mut self) {
        let dir = platform::downloads_dir();
        let mut d = rfd::FileDialog::new().set_title(lang::t("펫 묶음 고르기(zip)")).add_filter(lang::t("펫 묶음"), &["zip"]);
        if let Some(dir) = dir.filter(|d| d.is_dir()) {
            d = d.set_directory(dir);
        }
        let Some(path) = d.pick_file() else {
            self.to_main(json!({ "type": "pack", "state": "cancel" }));
            return;
        };
        self.to_main(json!({ "type": "pack", "state": "busy" }));
        let p = self.proxy.clone();
        let _ = std::thread::Builder::new().name("pet-pack".into()).spawn(move || {
            let r = pack::import(&path).map(|c| (c.id, c.name));
            let _ = p.send_event(UserEvent::Pack(r));
        });
    }

    /// 기본 펫 받기 소식: 묻기 창 · 진행(설정 화면·트레이) · 펫 그림 새로 읽기(토스트 없이)
    fn on_official(&mut self, ev: official::Ev) {
        match ev {
            official::Ev::Ask(mb) => self.ask_want = Some(mb),
            official::Ev::Progress => {
                if let Some(t) = &self.tray {
                    let _ = t.set_tooltip(Some(official::tray_text().unwrap_or_else(|| config::DISPLAY_NAME.to_owned())));
                }
                self.to_main(json!({ "type": "settings", "settings": self.settings_json() }));
            }
            official::Ev::Changed(id, name, replaced) => {
                // 지운 예전 공식 펫·앱 안 예전 그림을 쓰던 펫은 받은 공식 펫으로 — 받은 펫부터 바로 새 그림
                let moved = self.adopt_official(&replaced);
                self.to_main(json!({ "type": "pack", "state": "done", "id": id, "name": name, "quiet": true, "characters": characters_json() }));
                if moved {
                    self.after_pets_change();
                } else {
                    self.pet_init();
                    self.studio_pets_changed();
                }
            }
        }
    }

    fn on_pack(&mut self, r: Result<(String, String), String>) {
        match r {
            Ok((id, name)) => {
                self.to_main(json!({ "type": "pack", "state": "done", "id": id, "name": name, "characters": characters_json() }));
                self.pet_init(); // 펫 화면에 새 그림 목록(다시 넣은 묶음이면 새 그림으로)
                self.studio_pets_changed();
            }
            Err(e) => {
                log(format!("펫 묶음 못 넣음: {e}"));
                self.to_main(json!({ "type": "pack", "state": "error", "text": e }));
            }
        }
    }

    // ---------- 사진으로 펫 만들기(make.rs) ----------

    /// 화면에 만들기 진행 한 가지를 보내고 기억(대화창을 닫았다 열어도 그대로 보이게)
    fn make_send(&mut self, mut v: Value) {
        v["type"] = json!("make");
        if v["state"] == "start" {
            self.make_log.clear();
        }
        self.make_log.push(v.clone());
        self.to_main(v);
    }

    /// 지금 만들기 상태 전부(화면이 열릴 때 부름)
    fn make_state(&mut self) {
        let painters = self.painters();
        self.to_main(json!({ "type": "make_info", "painters": painters, "busy": self.make_job.is_some(), "photo": self.make_photo.as_ref().map(|p| p.to_string_lossy().into_owned()), "dir": self.make_dir.as_ref().map(|p| p.to_string_lossy().into_owned()), "log": self.make_log }));
        if let Some(p) = self.make_photo.clone() {
            self.make_photo_preview(p);
        }
    }

    /// 그림을 그릴 수 있는 연결(화면 [그림] 칸): [{id, name, ok, why}]
    fn painters(&self) -> Vec<Value> {
        make::Painter::ALL
            .iter()
            .map(|&p| {
                // 이미 확인해 둔 연결 상태로(여기서 프로그램을 다시 찾으면 화면 실이 멈출 수 있음)
                let st = self.statuses.get(p.id());
                let tools: Vec<String> = st.map(|s| s.image_tools.clone()).unwrap_or_default();
                let (ok, why) = match st {
                    None => (false, lang::tf("{ai} 연결을 확인하는 중이에요", &[("ai", &p.name())])),
                    Some(s) if !s.installed => (false, lang::tf("{ai} 가 이 컴퓨터에 없어요", &[("ai", &p.name())])),
                    Some(s) if !s.connected => (false, lang::tf("{ai} 는 아직 연결 안 됐어요 — AI 연결에서 [연결]", &[("ai", &p.name())])),
                    Some(s) if !s.logged_in => (false, lang::tf("{ai} 로그인이 필요해요", &[("ai", &p.name())])),
                    Some(_) => (true, String::new()),
                };
                // Gemini·Codex 는 그림 도구가 들어 있음. Claude·OpenCode 는 붙인 그림 도구가 보일 때만 '확인됨'(안 보여도 골라서 해 볼 수 있음)
                let tool_based = matches!(p, make::Painter::Claude | make::Painter::OpenCode);
                let sure = ok && (!tool_based || !tools.is_empty());
                let why = if ok && !sure { lang::tf("{ai} 에 그림 도구가 안 보여요(힉스필드 같은 그림 커넥터를 붙이면 돼요) — 골라서 해 볼 수는 있어요", &[("ai", &p.name())]) } else { why };
                let name = if tool_based && !tools.is_empty() { format!("{}({})", p.name(), tools.join("·")) } else { p.name().to_owned() };
                json!({ "id": p.id(), "name": name, "ok": ok, "sure": sure, "why": why, "tools": tools })
            })
            .collect()
    }

    /// 그림 AI 고르기: 사람이 고른 것(연결만 돼 있으면 해 봄), 아니면 그림 도구가 확인된 것 중 먼저(Claude+그림 커넥터 → ChatGPT → OpenCode → Gemini(안티그래비티))
    fn painter_for(&self, want: &str) -> Result<(make::Painter, std::path::PathBuf), String> {
        let list = self.painters();
        let picked = make::Painter::from_id(want).is_some();
        let ok = |p: make::Painter| list.iter().any(|x| x["id"] == p.id() && x["ok"] == true && (picked || x["sure"] == true));
        let order: Vec<make::Painter> = match make::Painter::from_id(want) {
            Some(p) => vec![p],
            None => make::Painter::ALL.to_vec(),
        };
        for p in order.iter().copied() {
            if ok(p) {
                let known = self.statuses.get(p.id()).map(|s| std::path::PathBuf::from(&s.path)).filter(|x| x.is_file());
                if let Some(path) = known.or_else(|| p.find()) {
                    return Ok((p, path));
                }
            }
        }
        if let [p] = order.as_slice() {
            let why = list.iter().find(|x| x["id"] == p.id()).and_then(|x| x["why"].as_str()).unwrap_or("").to_owned();
            return Err(if why.is_empty() { lang::tf("{ai} 로 그릴 수 없어요", &[("ai", &p.name())]) } else { why });
        }
        Err(lang::t("그림을 그릴 수 있는 AI 가 연결돼 있지 않아요 — 안티그래비티(Gemini)·ChatGPT(Codex)를 [AI 연결]에서 [연결]하거나, Claude·OpenCode 에 그림 도구(예: 힉스필드)를 붙여 주세요").into())
    }

    /// 계획 AI(몸·이름·생김새 — 글만): 고른 것, 아니면 Claude → OpenCode → 그림 AI 자신(Gemini) 차례
    fn planner_for(&self, want: &str, model: &str, painter: make::Painter) -> Option<make::Planner> {
        let on = |p: Provider| self.statuses.get(p.id()).is_some_and(Status::usable);
        let get = |p: Provider| -> Option<make::Planner> {
            if !on(p) {
                return None;
            }
            let path = self.statuses.get(p.id()).map(|s| std::path::PathBuf::from(&s.path)).filter(|x| x.is_file()).or_else(|| agent::find(p))?;
            Some(match p {
                Provider::Claude => make::Planner::Claude(path),
                Provider::Gemini => make::Planner::Gemini(path),
                Provider::OpenCode => make::Planner::OpenCode(path, Some(model.to_owned()).filter(|m| !m.is_empty())),
                _ => return None,
            })
        };
        if let Some(p) = Provider::from_id(want).and_then(get) {
            return Some(p);
        }
        let mut order = vec![Provider::Claude, Provider::OpenCode];
        if painter == make::Painter::Gemini {
            order.push(Provider::Gemini);
        }
        order.into_iter().find_map(get)
    }

    fn make_pick(&mut self) {
        let mut d = rfd::FileDialog::new().set_title(lang::t("펫으로 만들 사진 고르기")).add_filter(lang::t("사진"), &["png", "jpg", "jpeg", "webp", "heic", "heif"]);
        if let Some(dir) = platform::downloads_dir().filter(|d| d.is_dir()) {
            d = d.set_directory(dir);
        }
        let Some(path) = d.pick_file() else { return };
        self.make_set_photo(path);
    }

    /// 화면에 끌어 놓거나 붙여 넣은 사진(base64)
    fn make_photo_data(&mut self, name: &str, data: &str) {
        let b64 = data.split_once(',').map_or(data, |(_, b)| b);
        let Some(bytes) = make::b64_decode(b64) else {
            self.to_main(json!({ "type": "toast", "text": lang::t("사진을 읽지 못했어요") }));
            return;
        };
        let ext = std::path::Path::new(name).extension().and_then(|e| e.to_str()).filter(|e| e.len() <= 5 && e.chars().all(|c| c.is_ascii_alphanumeric())).unwrap_or("png").to_ascii_lowercase();
        let dir = config::data_dir().join("만든 펫");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join(format!("받은사진.{ext}"));
        if std::fs::write(&path, bytes).is_err() {
            self.to_main(json!({ "type": "toast", "text": lang::t("사진을 저장하지 못했어요") }));
            return;
        }
        self.make_set_photo(path);
    }

    fn make_set_photo(&mut self, path: std::path::PathBuf) {
        self.make_photo = Some(path.clone());
        self.make_photo_preview(path);
    }

    /// 사진 미리 보기(읽기·줄이기 — 큰 사진·heic 는 시간이 걸려 뒤 실에서) → 화면 make_photo
    fn make_photo_preview(&self, path: std::path::PathBuf) {
        let p = self.proxy.clone();
        let _ = std::thread::Builder::new().name("make-photo".into()).spawn(move || {
            let name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            let url = make::photo_url(&path);
            let _ = p.send_event(UserEvent::Make(make::Ev::Json(json!({ "state": "photo", "path": path.to_string_lossy(), "name": name, "url": url, "ok": !url.is_empty() }))));
        });
    }

    /// [만들기] — {name, painter, body, persona, again(마지막 작업 폴더에서 이어)}
    fn make_start(&mut self, v: &Value) {
        let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").trim().to_owned();
        if self.make_job.is_some() {
            self.to_main(json!({ "type": "toast", "text": lang::t("이미 만들고 있어요") }));
            return;
        }
        let again = v.get("again").and_then(Value::as_bool).unwrap_or(false);
        let resume = if again { self.make_dir.clone() } else { None };
        let Some(photo) = self.make_photo.clone().or_else(|| resume.as_ref().map(|d| d.join("photo.png"))) else {
            self.make_send(json!({ "state": "error", "text": lang::t("사진을 먼저 골라 주세요") }));
            return;
        };
        let (painter, painter_path) = match self.painter_for(&s("painter")) {
            Ok(x) => x,
            Err(e) => {
                self.make_send(json!({ "state": "error", "text": e }));
                return;
            }
        };
        let planner = self.planner_for(&s("planner"), &s("plannerModel"), painter);
        self.make_persona = s("persona");
        let taken: Vec<String> = characters_json().iter().filter_map(|c| c["name"].as_str().map(str::to_owned)).collect();
        let req = make::Request { photo, name: s("name"), painter, painter_path, planner, body: make::Body::from_id(&s("body")), resume, taken };
        log(format!("사진으로 펫 만들기 시작: 그림 {} · 계획 {} · 다시 {}", painter.id(), req.planner.as_ref().map_or("그림 AI", |p| p.id()), again));
        self.make_send(json!({ "state": "start", "painter": painter.id(), "painterName": painter.name(), "total": make::MOTIONS.len(), "again": again }));
        let p = self.proxy.clone();
        self.make_job = Some(make::start(req, move |ev| {
            let _ = p.send_event(UserEvent::Make(ev));
        }));
    }

    fn on_make(&mut self, ev: make::Ev) {
        match ev {
            make::Ev::Json(mut v) => {
                // 사진 미리 보기는 진행 기록이 아님 — 지금 고른 사진일 때만 화면에
                if v["state"] == "photo" {
                    if self.make_photo.as_ref().is_some_and(|p| v["path"] == p.to_string_lossy().as_ref()) {
                        v["type"] = json!("make_photo");
                        self.to_main(v);
                    }
                    return;
                }
                if let Some(d) = v.get("dir").and_then(Value::as_str) {
                    self.make_dir = Some(d.into());
                }
                self.make_send(v);
            }
            make::Ev::Done(r) => {
                self.make_job = None;
                match r {
                    Ok(m) => {
                        self.make_dir = Some(m.dir.clone());
                        self.pet_init(); // 펫 화면에 새 그림 목록
                        let persona = std::mem::take(&mut self.make_persona);
                        // 새 펫 — 펫 추가와 같은 길(바로 바탕화면에 나옴). 다시 만들기면 그 캐릭터를 쓰던 펫이 새 그림으로 바뀌므로 또 만들지 않음
                        if !m.replaced || !self.settings.pets.iter().any(|p| p.character() == m.char_id) {
                            self.pet_save(&json!({ "pet": "", "name": m.name, "character": m.char_id, "persona": persona, "provider": "" }));
                        }
                        let failed: Vec<Value> = m.failed.iter().map(|(id, why)| json!({ "id": id, "ko": make::motion(id).map_or(id.as_str(), |x| x.ko), "why": why })).collect();
                        let stand: Vec<&str> = m.stand_in.iter().map(|id| make::motion(id).map_or(id.as_str(), |x| x.ko)).collect();
                        self.make_send(json!({ "state": "done", "name": m.name, "char": m.char_id, "secs": m.secs, "images": m.images, "failed": failed, "standIn": stand, "body": m.body.id(), "characters": characters_json() }));
                        self.studio_pets_changed();
                    }
                    Err(e) => self.make_send(json!({ "state": "error", "text": e })),
                }
            }
        }
    }

    /// 기본 펫에 동작을 더한 캐릭터가 있으면 그 기본 펫을 쓰던 펫은 그 캐릭터로(목록에서 기본 펫 자리를 대신함) → 바꿨나
    fn adopt_overrides(&mut self) -> bool {
        let overs: Vec<(&'static str, String)> = pack::list().into_iter().filter_map(|c| c.over.map(|o| (o, c.id))).collect();
        let mut changed = false;
        for p in &mut self.settings.pets {
            if let Some((_, id)) = overs.iter().find(|(o, _)| *o == p.character) {
                p.character = id.clone();
                changed = true;
            }
        }
        if changed {
            self.settings.save();
        }
        changed
    }

    /// 받은 공식 펫으로 옮김(official.rs): 지운 예전 공식 펫 번호를 쓰던 펫 → 새 번호, 앱 안 기본 그림(루키·냥키·멍키)을 쓰던 펫 →
    /// 받은 공식 펫(없으면 그 기본 펫 자리를 대신하는 펫). 받기 전이면 그대로 → 바꿨나
    fn adopt_official(&mut self, replaced: &[(String, String)]) -> bool {
        let list = pack::list();
        let mut changed = false;
        for p in &mut self.settings.pets {
            let to = replaced.iter().find(|(o, _)| *o == p.character).map(|(_, n)| n.clone()).or_else(|| {
                let b = pack::builtin(&p.character)?;
                official::for_builtin(b, &list).or_else(|| list.iter().find(|c| c.over == Some(b)).map(|c| c.id.clone()))
            });
            if let Some(to) = to.filter(|t| *t != p.character) {
                log(format!("펫 그림 옮김: {} {} → {to}", p.name, p.character));
                p.character = to;
                changed = true;
            }
        }
        if changed {
            self.settings.save();
        }
        changed
    }

    /// 넣은 캐릭터 지우기 — 지우면 목록에서 사라짐(기본 그림으로 되돌리는 것이 아님):
    /// 공식 펫은 아주 지우고 다시 받지 않음(펫갤러리에서 손으로 넣으면 다시), 사람이 넣은 펫은 `지운 그림` 폴더로. 기본 펫 자리를 대신하던 것이면
    /// 앱 안 기본 그림으로 되돌리지 않고 그것도 목록에서 뺌. 그 캐릭터를 쓰던 펫은 남은 캐릭터(같은 바탕 먼저)로 → 보일 한 줄
    fn char_delete(&mut self, id: &str) -> Result<String, String> {
        let c = pack::find(id).ok_or_else(|| lang::t("없는 캐릭터예요").to_string())?;
        let c = match c.official.clone() {
            Some(gid) => {
                let c = pack::purge(id)?;
                official::forget(&gid);
                c
            }
            None => pack::remove(id)?,
        };
        if let Some(o) = c.over {
            official::hide_builtin(o);
        }
        let chars = characters_json();
        let same = |v: &&Value| v["from"].as_str() == Some(c.from) || v["id"].as_str() == Some(c.from);
        let back_id = chars.iter().find(same).or(chars.first()).and_then(|v| v["id"].as_str()).map_or_else(|| c.from.to_owned(), str::to_owned);
        let back_name = config::character_name(&back_id);
        let mut users = Vec::new();
        for p in &mut self.settings.pets {
            if p.character == id {
                p.character = back_id.clone();
                users.push(p.name.clone());
            }
        }
        self.settings.save();
        self.after_pets_change();
        self.to_main(json!({ "type": "pack", "state": "removed", "id": id, "back": back_id, "characters": characters_json() }));
        Ok(if users.is_empty() && c.official.is_some() {
            lang::tf("{name}{j_eul} 지웠어요", &[("name", &c.name), ("j_eul", &josa(&c.name, "을", "를"))])
        } else if users.is_empty() {
            lang::tf("{name} 그림을 지웠어요('지운 그림' 폴더에 남아 있어요)", &[("name", &c.name)])
        } else {
            lang::tf("{name} 그림을 지웠어요 — {users} 펫은 {back_name}{j_r} 바뀌었어요", &[("name", &c.name), ("users", &users.join("·")), ("back_name", &back_name), ("j_r", &josa(&back_name, "으로", "로"))])
        })
    }

    /// 펫 만들기 창에서 바로 넣음 — 그 캐릭터를 쓰는 펫은 새 그림으로 바로 바뀌고 한마디. 공방에 보일 한 줄을 돌려줌
    fn on_studio(&mut self, id: String, name: String, tx: std::sync::mpsc::Sender<String>) {
        let over = pack::find(&id).and_then(|c| c.over);
        let same = STUDIO_SAME.lock().is_ok_and(|s| s.contains(&id));
        let adopted = self.adopt_overrides();
        let users: Vec<(String, String)> = self.settings.pets.iter().filter(|p| p.character() == id).map(|p| (p.id.clone(), p.name.clone())).collect();
        self.on_pack(Ok((id, name.clone())));
        if adopted {
            self.after_pets_change();
        }
        for (pid, _) in users.iter().filter(|_| !same) {
            self.to_pet(json!({ "type": "say", "pet": pid, "text": lang::t("새 모습이에요!"), "ms": 3000, "delay": 600, "hello": true }));
        }
        let note = if same {
            lang::t("앱에 든 그림과 같아요 — 바뀐 것 없음").to_owned()
        } else if over.is_some() && users.is_empty() {
            lang::tf("{name}에 동작을 더했어요 — 새 캐릭터는 만들지 않았어요", &[("name", &name)])
        } else if over.is_some() {
            let names: Vec<&str> = users.iter().map(|(_, n)| n.as_str()).collect();
            lang::tf("{name}에 동작을 더했어요 — {names} 펫이 바로 바뀌었어요", &[("name", &name), ("names", &names.join("·"))])
        } else if users.is_empty() {
            lang::tf("새 캐릭터예요 — 아이콘펫 펫 설정 › 캐릭터에서 '{name}'{j_o} 고르면 돼요", &[("name", &name), ("j_o", &josa(&name, "을", "를"))])
        } else {
            let names: Vec<&str> = users.iter().map(|(_, n)| n.as_str()).collect();
            lang::tf("{names} 펫이 새 그림으로 바로 바뀌었어요", &[("names", &names.join("·"))])
        };
        let _ = tx.send(note);
    }

    fn pick_folder(&mut self) {
        let cur = self.settings.work_dir();
        let picked = rfd::FileDialog::new().set_title(lang::t("작업 폴더 고르기")).set_directory(&cur).pick_folder();
        if let Some(p) = picked {
            self.settings.work_dir = if p == config::default_work_dir() { None } else { Some(p) };
            self.after_folder_change();
        }
        self.main_win.set_focus();
    }

    fn after_folder_change(&mut self) {
        // 폴더가 바뀌면 이어 말하기는 새로(앞 대화는 다른 폴더에서 한 것 — 기억·대화 기록은 그대로 이어 붙음)
        for p in &mut self.settings.pets {
            p.sessions.clear();
            p.seen.clear();
        }
        self.settings.save();
        let d = self.settings.work_dir();
        let _ = std::fs::create_dir_all(&d);
        log(format!("작업 폴더: {}", d.display()));
        self.to_main(json!({ "type": "settings", "settings": self.settings_json() }));
        let a = self.settings.active.clone();
        if !self.hist(&a).is_empty() {
            self.push(&a, Msg { role: "note".into(), text: lang::tf("작업 폴더를 바꿨어요: {dir}", &[("dir", &d.display())]), ok: true, at: now_secs(), ..Default::default() });
        }
    }

    // ---------- 작은 창 크기·끌기 ----------

    /// 말풍선이 생기거나 사라질 때 — 펫 발은 그 자리, 작업 영역 밖으로 나가지 않게
    fn resize_pet(&mut self, css: (f64, f64)) {
        if (css.0 - self.pet_css.0).abs() < 1.0 && (css.1 - self.pet_css.1).abs() < 1.0 {
            return;
        }
        self.pet_css = css;
        let k = self.factor();
        let cur = platform::window_frame(&self.pet_win);
        let mut r = geom::resize_keep_feet(cur, (css.0 * k).round(), (css.1 * k).round());
        if let Some(s) = geom::screen_for(&platform::screens(), &cur) {
            r = geom::clamp_into(r, &s.work);
        }
        platform::set_window_frame(&self.pet_win, r.round());
    }

    fn start_track(&mut self) {
        let Some((x, y, pressed)) = platform::mouse() else { return };
        if !pressed {
            // 벌써 뗐음(아주 짧은 클릭) → 누름으로
            self.pet_anchor = None;
            let a = self.settings.active.clone();
            self.on_pet_click(&a);
            return;
        }
        self.track = Some(Track { start_mouse: (x, y), start: platform::window_frame(&self.pet_win), moved: false });
    }

    fn track_step(&mut self) {
        let Some((mx, my, pressed)) = platform::mouse() else {
            self.track = None;
            return;
        };
        let Some(t) = self.track.as_mut() else { return };
        let (dx, dy) = (mx - t.start_mouse.0, my - t.start_mouse.1);
        if !t.moved && dx.abs() + dy.abs() >= 4.0 {
            t.moved = true;
            self.to_pet(json!({ "type": "drag", "on": true }));
        }
        if let Some(t) = self.track.as_ref().filter(|t| t.moved) {
            platform::set_window_pos(&self.pet_win, t.start.x + dx, t.start.y + dy);
        }
        if pressed {
            return;
        }
        let t = self.track.take().expect("끌기");
        if !t.moved {
            self.pet_anchor = None;
            let a = self.settings.active.clone();
            self.on_pet_click(&a);
            return;
        }
        self.to_pet(json!({ "type": "drag", "on": false }));
        // 놓은 모니터 안으로
        let cur = platform::window_frame(&self.pet_win);
        if let Some(s) = geom::screen_for(&platform::screens(), &cur) {
            let c = geom::clamp_into(cur, &s.work);
            if c != cur {
                platform::set_window_pos(&self.pet_win, c.x, c.y);
            }
        }
        self.remember_pet_spot();
    }

    // ---------- 시계 ----------

    fn tick(&mut self) -> Option<Instant> {
        #[cfg(debug_assertions)]
        self.test_ipc();
        let now = Instant::now();
        let mut next: Option<Instant> = None;
        let mut at = |t: Instant| next = Some(next.map_or(t, |n| n.min(t)));
        #[cfg(debug_assertions)]
        if std::env::var_os("MYPET_TEST_IPC").is_some() {
            at(now + Duration::from_millis(150)); // 시험 입력 파일을 자주 봄(디버그 빌드에서만)
        }
        if self.track.is_some() {
            self.track_step();
            if self.track.is_some() {
                at(now + FRAME);
            }
        }
        if let Some((poll, check, mouse, world, typing)) = self.board.as_ref().map(|b| (b.poll_at, b.check_at, b.mouse_at, b.world_at, b.typing_at)) {
            if now >= poll {
                self.board_poll(now);
            }
            if now >= mouse {
                self.mouse_feed(now);
            }
            if now >= world {
                self.world_feed(now);
            }
            if now >= typing {
                self.typing_feed(now);
            }
            if now >= check {
                if let Some(b) = self.board.as_mut() {
                    b.check_at = now + CHECK_EVERY;
                }
                self.board_check();
            }
            if let Some(b) = &self.board {
                at(b.poll_at);
                at(b.check_at);
                at(b.mouse_at);
                at(b.world_at);
                at(b.typing_at);
            }
        }
        if let Some(until) = self.watch_until {
            let done = self.watch_for.is_some_and(|p| self.statuses.get(p.id()).is_some_and(Status::usable));
            if now >= until || done {
                self.watch_until = None;
                self.next_watch = None;
            } else if let Some(t) = self.next_watch {
                if now >= t {
                    if self.checking.is_empty() {
                        self.check_all();
                    }
                    self.next_watch = Some(now + WATCH_EVERY);
                }
                at(self.next_watch.unwrap_or(now + WATCH_EVERY));
            }
        }
        // 지우기 창이 떠 있는 동안 묻기 창을 접어 두고, 닫히면 다시 보임(맥의 지우기 창은 늘 더 위에 뜸)
        if cfg!(windows)
            && let Some((w, _)) = &self.ask
        {
            if now >= self.ask_look {
                self.ask_look = now + Duration::from_millis(500);
                let hide = install::uninstalling();
                if w.is_visible() == hide {
                    w.set_visible(!hide);
                }
            }
            at(self.ask_look);
        }
        if let Some(t) = self.update_at {
            if now >= t && !self.updating {
                self.update_at = Some(now + update::CHECK_EVERY);
                self.start_update_check(false);
            }
            at(self.update_at.unwrap_or(now + update::CHECK_EVERY));
        }
        if self.update_ready.is_some() && self.runs.is_empty() && self.queue.is_empty() {
            self.apply_update();
        }
        if let Some(t) = self.main_drop_at {
            if now >= t {
                self.main_drop_at = None;
                self.drop_main_view();
            } else {
                at(t);
            }
        }
        if let Some(t) = self.settings_save_at {
            if now >= t {
                self.settings_save_at = None;
                self.settings.save();
            } else {
                at(t);
            }
        }
        if now >= self.fs_at {
            self.fs_at = now + FULLSCREEN_EVERY;
            self.fullscreen_check();
        }
        at(self.fs_at);
        if now >= self.presence_at {
            self.presence_at = now + PRESENCE_EVERY;
            self.presence(now);
        }
        at(self.presence_at);
        if now >= self.schedule_at {
            self.schedule_at = now + SCHEDULE_EVERY;
            self.check_schedules();
        }
        at(self.schedule_at);
        if now >= self.remind_at {
            self.check_reminders();
        }
        at(self.remind_at);
        if let Some(t) = self.save_at {
            if now >= t {
                self.save_at = None;
                for id in std::mem::take(&mut self.dirty) {
                    self.save_hist(&id);
                }
            } else {
                at(t);
            }
        }
        next
    }
}

/// 아이콘 펫 이름 기본값: 프로그램·파일·폴더 이름(확장자 뺌)
fn open_name(p: &std::path::Path) -> String {
    let stem = p.file_stem().or_else(|| p.file_name()).map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let n: String = stem.trim().chars().take(20).collect();
    if n.is_empty() { p.to_string_lossy().chars().take(20).collect() } else { n }
}

/// 마우스(화면 점)가 판 바닥 띠(펫 키 3.2배) 안이면 판 안 CSS 자리 — 단추를 누르고 있으면(다른 앱에서 끄는 중) 없음
/// 대화창 캐릭터 목록: 루키·냥키·멍키 + 이 컴퓨터에 넣은 펫 묶음(v = 넣은 때 — 그림 주소에 붙여 새로 읽게).
/// 기본 펫에 동작을 더한 것(over)은 그 기본 펫 자리에 대신 들어감
fn characters_json() -> Vec<Value> {
    let custom = pack::list();
    // moves·labels: 펫 설정 '게임 모드 동작'에서 고를 수 있는 그 캐릭터의 동작과 더한 동작 이름
    // missing·broken: 있어야 할 24동작 중 없거나 디스크 파일이 깨진 동작(펫 칸에 색·아이콘으로 표시)
    let one = |c: &pack::Custom| json!({
        "id": c.id, "name": c.name, "v": c.ver, "from": c.from, "custom": true, "over": c.over,
        "official": c.official, "moves": c.live_moves(), "labels": c.labels, "missing": c.missing, "broken": c.broken
    });
    let slot = |b: &str| official::REFS.iter().position(|r| r.base == Some(b)).unwrap_or(official::REFS.len());
    // 앱 안 기본 그림(루키·냥키·멍키): 그 자리를 대신하는 펫이 있으면 그것. 공식 펫을 받았거나 사람이 지웠으면 목록에서 뺌 —
    // 예전 그림은 되살리지 않고, 지운 것은 지운 채로 둠. 아직 받기 전인 PC 만 앱 안 그림이 자리를 지킴
    let mut out: Vec<(usize, Value)> = CHARACTERS
        .iter()
        .filter_map(|(id, name)| match custom.iter().find(|c| c.over == Some(*id)) {
            Some(c) => Some((slot(id), one(c))),
            None if official::builtin_hidden(id, &custom) => None,
            None => {
                let mv = assets::moves(id);
                let miss = pack::missing_motions_in(&mv);
                Some((slot(id), json!({ "id": id, "name": name, "moves": mv, "missing": miss })))
            }
        })
        .collect();
    out.extend(custom.iter().filter(|c| c.over.is_none()).map(|c| (official::rank(c), one(c))));
    // 공식 펫은 복댕이·루키·냥키·멍키 차례로 맨 앞, 나머지는 넣은 차례 그대로
    out.sort_by_key(|(r, _)| *r);
    out.into_iter().map(|(_, v)| v).collect()
}

/// 다른 프로그램 창·바탕화면 아이콘을 판(fr, 물리 점 → CSS 는 ÷f)에 걸친 것만. 창 [번호, x, y, w, h, 작업 창] 은 앞에서부터 24개까지,
/// 아이콘 [번호, x, y, w, h, 보이는 이름] — 이름은 펫 화면 안에서만 씀(게임 모드 휴지통 묻기)
fn world_msg(wins: &[(u64, Rect, bool)], icons: &[(u64, Rect, String)], fr: Rect, f: f64) -> Value {
    let on = |r: &Rect| r.right() > fr.x && r.x < fr.right() && r.bottom() > fr.y && r.y < fr.bottom();
    let css = |r: &Rect| [((r.x - fr.x) / f).round(), ((r.y - fr.y) / f).round(), (r.w / f).round(), (r.h / f).round()];
    let w: Vec<Value> = wins.iter().filter(|(_, r, _)| on(r)).take(24).map(|(id, r, act)| {
        let [x, y, ww, hh] = css(r);
        json!([id, x, y, ww, hh, *act as u8])
    }).collect();
    let i: Vec<Value> = icons.iter().filter(|(_, r, _)| on(r)).take(120).map(|(id, r, name)| {
        let [x, y, ww, hh] = css(r);
        json!([id, x, y, ww, hh, name])
    }).collect();
    json!({ "type": "world", "wins": w, "icons": i })
}

/// 페이지가 보낸 칸 {x, y, w, h}(CSS px)
fn css_rect(v: &Value) -> Option<Rect> {
    let n = |k: &str| v.get(k).and_then(Value::as_f64).filter(|x| x.is_finite());
    let r = Rect::new(n("x")?, n("y")?, n("w")?, n("h")?);
    (r.w > 0.0 && r.h > 0.0 && r.w < 10000.0 && r.h < 10000.0).then_some(r)
}

/// 창 안 페이지 CSS 자리 → 화면 단위(맥 포인트·윈도우 물리 px)
fn screen_of_css(win: &Window, c: Rect) -> Option<Rect> {
    let pos = win.inner_position().ok()?;
    let k = platform::css_factor(win);
    // tao 의 안쪽 자리는 물리 px — 맥은 화면 단위가 포인트라 배율로 나눔
    let sf = if cfg!(target_os = "macos") { win.scale_factor().max(0.1) } else { 1.0 };
    Some(Rect::new(f64::from(pos.x) / sf + c.x * k, f64::from(pos.y) / sf + c.y * k, c.w * k, c.h * k))
}

fn floor_mouse((mx, my, pressed): (f64, f64, bool), fr: Rect, f: f64, size: f64) -> Option<(i32, i32)> {
    let (x, y, w, h) = ((mx - fr.x) / f, (my - fr.y) / f, fr.w / f, fr.h / f);
    (!pressed && (0.0..=w).contains(&x) && y <= h && y >= h - size * 3.2).then(|| (x.round() as i32, y.round() as i32))
}

/// 펫 목소리 — 고르지 않았으면 캐릭터마다 기본
fn voice_of(p: &Pet) -> String {
    if tts::valid_voice(&p.voice) { p.voice.clone() } else { tts::default_voice(config::base_character(p.character())).to_owned() }
}

/// 마지막 글자에 받침이 있나("루키" → 아니오, "멍멍" → 예)
/// 부르는 말: 받침이 있으면 "아", 없으면 "야"(멍키야·복댕아). 한글로 끝나지 않으면 이름만
fn call_name(n: &str) -> String {
    match n.chars().last() {
        Some(c) if (0xAC00..=0xD7A3).contains(&(c as u32)) => format!("{n}{}", if has_batchim(n) { "아" } else { "야" }),
        _ => n.to_owned(),
    }
}

/// 받침에 맞는 토씨(이/가 · 을/를 · 은/는)
fn josa(n: &str, with: &'static str, without: &'static str) -> &'static str {
    if has_batchim(n) { with } else { without }
}

fn has_batchim(s: &str) -> bool {
    s.chars().last().is_some_and(|c| (0xAC00..=0xD7A3).contains(&(c as u32)) && (c as u32 - 0xAC00) % 28 != 0)
}

/// 펫을 눌러 대화창을 열 때 보일 화면: 처음 시작하기를 아직 안 지났고 AI 도 없을 때만 AI 연결 화면.
/// 시작하기를 지난 뒤에는 AI 가 없어도 대화창 그대로 — 설정·펫 고르기를 막지 않음(바로 가기만으로도 쓸 수 있게)
/// 아이콘 크기(%): 50~250, 안 정했으면 100
fn clamp_icon_size(n: u64) -> u32 {
    n.clamp(50, 250) as u32
}
fn icon_size(p: &Pet) -> u32 {
    if p.icon_size == 0 { 100 } else { clamp_icon_size(p.icon_size as u64) }
}
fn valid_icon_pos(s: &str) -> &'static str {
    match s {
        "left" => "left",
        "right" => "right",
        "top" => "top",
        _ => "",
    }
}

fn click_view(setup_seen: bool, connected: bool, all_checked: bool) -> Option<&'static str> {
    if setup_seen || connected || !all_checked { None } else { Some("setup") }
}

fn png_url(png: &[u8]) -> String {
    format!("data:image/png;base64,{}", voice::base64(png))
}

fn on_off(on: bool) -> &'static str {
    if on { "켬" } else { "끔" }
}

/// 이어 말하기 번호를 못 찾았을 때 알리는 말의 앞부분(이걸로 그 번호를 버림)
const LOST_SESSION: &str = "앞 대화를 찾지 못했어요";

/// AI 가 낸 오류를 사람이 알아듣게(할 일을 함께)
fn friendly_error(e: &str) -> String {
    let l = e.to_ascii_lowercase();
    if l.contains("model_not_found") || l.contains("not supported when using codex with a chatgpt account") || l.contains("invalid model") {
        return lang::tf("이 모델은 지금 계정으로 못 써요 — 펫 설정에서 다른 모델을 골라 주세요.\n({detail})", &[("detail", &agent::clip(e, 160))]);
    }
    if l.contains("no conversation found") || l.contains("thread not found") || l.contains("session not found") || (l.contains("conversation") && l.contains("not found")) {
        return lang::t("앞 대화를 찾지 못했어요 — 기억과 대화 기록으로 이어서 할게요. 한 번 더 보내 주세요.").to_owned();
    }
    e.to_owned()
}

/// 펫의 그 AI 모델("" 이면 기본)
fn set_model(p: &mut Pet, provider: &str, model: &str) {
    if model.is_empty() {
        p.models.remove(provider);
    } else {
        p.models.insert(provider.to_owned(), model.to_owned());
    }
}

/// 펫 메뉴 머리의 "아이콘 펫 · ○○" 에 쓸 짧은 이름: 웹 주소면 호스트(www. 뺌), 파일·폴더면 마지막 이름에서
/// .app·.exe·.lnk·.url 을 뺌(대소문자 가리지 않음 — 윈도우는 CHROME.EXE 처럼 씀). 비었으면 None
fn open_short_name(open: &str) -> Option<String> {
    let t = open.trim();
    let lower = t.to_ascii_lowercase();
    if let Some(rest) = ["https://", "http://"].iter().find_map(|s| lower.starts_with(s).then(|| &t[s.len()..])) {
        let host = rest.split(['/', '?', '#']).next().unwrap_or("");
        let host = host.strip_prefix("www.").unwrap_or(host);
        return (!host.is_empty()).then(|| host.to_owned());
    }
    let t = t.trim_end_matches(['/', '\\']);
    let last = t.rsplit(['/', '\\']).next().unwrap_or(t);
    let l = last.to_ascii_lowercase();
    let cut = [".app", ".exe", ".lnk", ".url"].iter().find(|x| l.ends_with(*x)).map_or(last.len(), |x| last.len() - x.len());
    let short = &last[..cut];
    (!short.is_empty()).then(|| short.to_owned())
}

#[cfg(test)]
mod tests {
    /// 화면이 부르는 앱 주소로는 실행 파일 안의 것과 정해진 꼴의 그림만 — 폴더를 벗어나는 길은 모두 404
    #[test]
    fn own_address_stays_inside() {
        use crate::{config, own_file, pack};
        let pet = config::pet_dir("p0sec1");
        config::make_dir(&pet).unwrap();
        for f in [pet.join("icon.png"), pet.join("secret.png"), pet.parent().unwrap().join("icon.png"), config::data_dir().join("move-idle.png"), config::data_dir().join("face.png"), pack::root().join("face.png")] {
            let _ = config::make_dir(f.parent().unwrap());
            std::fs::write(f, b"x").unwrap();
        }
        assert_eq!(own_file("/icons/p0sec1.png").status(), 200, "그 펫 그림");
        assert_eq!(own_file("/app.html").status(), 200);
        let up = ["..", "%2e%2e", "..%2f", "..\\", "....//", ".", ""];
        let tail = ["icon.png", "face.png", "move-idle.png", "secret.png", "settings.json", "etc/passwd"];
        for head in ["/", "//", "/icons/", "/icons/p0sec1/", "/characters/", "/characters/u", "/characters/u0123456789/", "/characters/rooki/", "/studio/", "/assets/", "/assets/assets/", "/C:/", "/\\\\server\\"] {
            for u in up {
                for t in tail {
                    for path in [format!("{head}{u}/{t}"), format!("{head}{u}/{u}/{t}"), format!("{head}p0sec1/{u}/{t}"), format!("{head}{u}{t}"), format!("{head}{u}/p0sec1/{t}"), format!("{head}{u}/{t}\0.png")] {
                        let r = own_file(&path);
                        assert!(r.status() == 404 || crate::assets::get(&path).is_some_and(|(b, _)| b == &r.body()[..]), "{path} → {}", r.status());
                    }
                }
            }
        }
        for path in ["/icons/p0sec1/secret.png", "/icons/../icon.png", "/icons/..png", "/icons/.png", "/characters/u/../face.png", "/characters/u../face.png", "/characters/u0123456789/../face.png"] {
            assert_eq!(own_file(path).status(), 404, "{path}");
        }
        let _ = std::fs::remove_dir_all(&pet);
    }

    /// 펫 메뉴 머리의 아이콘 펫 짧은 이름
    #[test]
    fn open_short_names() {
        use super::open_short_name as f;
        assert_eq!(f("/Applications/Google Chrome.app").as_deref(), Some("Google Chrome"));
        assert_eq!(f("/Applications/Google Chrome.app/").as_deref(), Some("Google Chrome"));
        assert_eq!(f(r"C:\Program Files\Google\CHROME.EXE").as_deref(), Some("CHROME"));
        assert_eq!(f(r"C:\Users\me\Desktop\메모.LNK").as_deref(), Some("메모"));
        assert_eq!(f("/Users/me/Pictures/여행 사진").as_deref(), Some("여행 사진"));
        assert_eq!(f("https://www.youtube.com/watch?v=abc").as_deref(), Some("youtube.com"));
        assert_eq!(f("HTTP://example.com").as_deref(), Some("example.com"));
        assert_eq!(f(""), None);
        assert_eq!(f(".exe"), None);
    }

    #[test]
    fn icon_settings_are_bounded() {
        assert_eq!(super::clamp_icon_size(10), 50);
        assert_eq!(super::clamp_icon_size(180), 180);
        assert_eq!(super::clamp_icon_size(9999), 250);
        let mut p = super::Pet::default();
        assert_eq!(super::icon_size(&p), 100);
        p.icon_size = 30;
        assert_eq!(super::icon_size(&p), 50);
        assert_eq!(super::valid_icon_pos("top"), "top");
        assert_eq!(super::valid_icon_pos("../x"), "");
    }

    #[test]
    fn no_ai_does_not_block_after_start() {
        // AI 가 하나도 없는 컴퓨터: 처음엔 시작 화면, 시작하기를 지나면 펫을 눌러도 대화창(설정·바로가기 등록이 막히지 않음)
        assert_eq!(super::click_view(false, false, true), Some("setup"));
        assert_eq!(super::click_view(true, false, true), None);
        assert_eq!(super::click_view(true, true, true), None);
        assert_eq!(super::click_view(false, false, false), None);
    }

    use super::*;

    /// 대화창이 보낸 입력 칸 자리: 숫자 넷이 다 있고 넓이가 있을 때만(숨긴 화면은 0 → 없음)
    #[test]
    fn composer_rect() {
        assert_eq!(css_rect(&json!({ "x": 10, "y": 500, "w": 600, "h": 120 })), Some(Rect::new(10.0, 500.0, 600.0, 120.0)));
        assert_eq!(css_rect(&json!({ "x": 0, "y": 0, "w": 0, "h": 0 })), None);
        assert_eq!(css_rect(&json!({ "x": 1, "y": 2, "w": 3 })), None);
        assert_eq!(css_rect(&json!({ "x": "a", "y": 2, "w": 3, "h": 4 })), None);
    }

    /// 키를 누른 뒤 지난 초는 권한 없이 읽히고(맥) 무슨 키인지는 없음 — 숫자 하나뿐
    #[cfg(target_os = "macos")]
    #[test]
    fn key_secs_reads() {
        let s = platform::key_secs().expect("키 시간을 못 읽음");
        assert!(s.is_finite() && s >= 0.0);
        assert!(platform::caret_rect().is_none());
    }

    #[test]
    fn floor_band() {
        let fr = Rect { x: 100.0, y: 0.0, w: 1000.0, h: 800.0 };
        // 바닥 가까이(펫 96 → 띠 307) → 판 안 자리
        assert_eq!(floor_mouse((600.0, 750.0, false), fr, 1.0, 96.0), Some((500, 750)));
        assert_eq!(floor_mouse((600.0, 500.0, false), fr, 1.0, 96.0), Some((500, 500)));
        // 위쪽·판 밖·단추 누름 → 없음
        assert_eq!(floor_mouse((600.0, 400.0, false), fr, 1.0, 96.0), None);
        assert_eq!(floor_mouse((50.0, 750.0, false), fr, 1.0, 96.0), None);
        assert_eq!(floor_mouse((600.0, 820.0, false), fr, 1.0, 96.0), None);
        assert_eq!(floor_mouse((600.0, 750.0, true), fr, 1.0, 96.0), None);
        // 윈도우 150%: 화면 점 → CSS 점
        let fr = Rect { x: 0.0, y: 0.0, w: 3000.0, h: 1500.0 };
        assert_eq!(floor_mouse((1500.0, 1440.0, false), fr, 1.5, 96.0), Some((1000, 960)));
    }

    #[test]
    fn world_css() {
        // 윈도우 150%, 판은 두 번째 모니터(3000,0 부터)
        let fr = Rect { x: 3000.0, y: 0.0, w: 3000.0, h: 1500.0 };
        let wins = [
            (7u64, Rect { x: 3300.0, y: 600.0, w: 900.0, h: 900.0 }, true),
            (8, Rect { x: 0.0, y: 0.0, w: 1200.0, h: 800.0 }, false), // 다른 모니터 → 뺌
            (9, Rect { x: 5700.0, y: -30.0, w: 600.0, h: 400.0 }, false), // 판에 걸침 → 넣음
        ];
        let icons = [
            (5u64, Rect { x: 3015.0, y: 30.0, w: 105.0, h: 120.0 }, "보고서".to_owned()),
            (6, Rect { x: 15.0, y: 30.0, w: 105.0, h: 120.0 }, "다른 모니터".to_owned()), // 판 밖 → 뺌
        ];
        let m = world_msg(&wins, &icons, fr, 1.5);
        assert_eq!(m["type"], "world");
        assert_eq!(m["wins"], json!([[7, 200.0, 400.0, 600.0, 600.0, 1], [9, 1800.0, -20.0, 400.0, 267.0, 0]]));
        // 아이콘 = [번호, x, y, w, h, 보이는 이름](화면 작업자와 정한 모양)
        assert_eq!(m["icons"], json!([[5, 10.0, 20.0, 70.0, 80.0, "보고서"]]));
    }

    /// 이 컴퓨터에서 지금 보이는 다른 프로그램 창·바탕화면 아이콘(눈으로 확인): cargo test other_windows_now -- --ignored --nocapture
    #[test]
    #[ignore]
    fn other_windows_now() {
        for (id, r, act) in platform::other_windows() {
            println!("창 {id}: {:.0},{:.0} {:.0}×{:.0}{}", r.x, r.y, r.w, r.h, if act { " (작업 창)" } else { "" });
        }
        let t = std::time::Instant::now();
        for _ in 0..50 {
            let _ = platform::other_windows();
        }
        println!("창 목록 한 번 읽는 데 {:.2}ms", t.elapsed().as_secs_f64() * 1000.0 / 50.0);
        let icons = platform::desktop_icons();
        std::thread::sleep(std::time::Duration::from_secs(2));
        println!("아이콘 {}개(처음 부를 땐 비어 있을 수 있음) → 2초 뒤 {}개", icons.len(), platform::desktop_icons().len());
    }
}

/// 캐릭터의 움직이는 그림 이름 — 넣은 펫 묶음이면 그 묶음, 기본 펫에 동작을 더한 묶음이 있으면 그것
fn char_moves(ch: &str) -> Vec<String> {
    pack::list().into_iter().find(|c| c.id == ch || c.over.as_deref() == Some(ch)).map(|c| c.moves).unwrap_or_else(|| assets::moves(ch))
}

/// 아직 안 끝난 맡긴 움직임(펫 화면에 넘김)
fn live_order(p: &Pet) -> Value {
    let ts = chrono::Local::now().timestamp();
    match &p.order {
        Some(o) if o.until <= 0 || o.until > ts => json!(o),
        _ => Value::Null,
    }
}
