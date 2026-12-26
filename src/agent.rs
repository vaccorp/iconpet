//! 구독 AI 연결(이음오피스 방식) — 사람이 깐 원래 프로그램(Claude Code·Codex)을 찾아 상태를 읽고, 일을 시키고,
//! 줄 단위 JSON 답을 펫이 보일 말(글·한 일·알림·끝)로 바꾼다.
//!
//! - 로그인 정보·토큰은 읽지도 저장하지도 않는다. 로그인 여부는 각 프로그램의 상태 명령
//!   (`claude auth status --json` · `codex login status`)에서 필요한 칸만 읽는다(이메일 등은 버림).
//! - 로그인은 각 프로그램의 로그인 명령을 사람이 보는 터미널에 띄울 뿐이다(platform::open_login_terminal) — 브라우저에서 웹 로그인.
//!   Claude Code 가 없으면 같은 창에서 공식 설치(claude.ai/install)부터 하고 이어서 로그인.
//! - Claude 데스크톱 앱 안의 Claude Code 는 쓰지 않는다(윈도우에서 데스크톱 앱이 먹통·로그인 못 알아봄).
//!   데스크톱 앱(Electron) 실행 파일은 이름이 claude.exe 여도 부르지 않고, `--version` 이 진짜 그 프로그램이라고 답할 때만 쓴다.
//! - 사람이 말을 걸 때와 사람이 걸어 둔 예약(메일 확인·회고 등) 때만 부른다.
//! - 펫 하나 = 그 사람의 평소 세션 하나 — 앱이 따로 한계를 두지 않고 그 프로그램을 직접 켠 것과 같게.
//!   앱이 도구·MCP·폴더를 막지 않는다: 그 사람이 Claude·Codex 에 붙여 둔 연결(구글 메일·일정 등)·플러그인이 그대로 실린다.
//!   여기선 사람에게 물어볼 수 없으니 묻지 않고 한다(Claude `--permission-mode bypassPermissions`,
//!   Codex `--dangerously-bypass-approvals-and-sandbox`) — 사람이 터미널에서 "다 허락"으로 쓰는 것과 같음.
//! - 펫 이름·성격·기억은 앱이 덧붙이는 지시로(Claude `--append-system-prompt-file`, Codex `-c developer_instructions=`).
//! - Orca: Orca 앱의 대화(chat) 하나 = 펫 하나. `orca` 명령으로 대화를 열고(agent launch --surface chat)
//!   말을 넣고(agent send) 끝날 때까지 기다리며(agent wait) 답을 읽는다(agent read). 에이전트·계정·도구는 Orca 가 정한 그대로.
//!   펫 안내(이름·성격·기억)는 대화를 열 때 첫 말 앞에. 대화는 Orca 창에도 펫 이름으로 보인다.

use crate::config::log;
use crate::{connector, platform};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provider {
    Claude,
    Codex,
    /// Gemini — 구글 안티그래비티 CLI(`agy`)
    Gemini,
    OpenCode,
    Orca,
}

impl Provider {
    pub const ALL: [Provider; 5] = [Provider::Claude, Provider::Codex, Provider::Gemini, Provider::OpenCode, Provider::Orca];

    pub fn id(self) -> &'static str {
        match self {
            Provider::Claude => "claude",
            Provider::Codex => "codex",
            Provider::Gemini => "gemini",
            Provider::OpenCode => "opencode",
            Provider::Orca => "orca",
        }
    }

    /// 실행 파일 이름(확장자 빼고) — 대부분 id 와 같지만 Gemini 는 안티그래비티 CLI 의 `agy`
    pub fn exe(self) -> &'static str {
        match self {
            Provider::Gemini => "agy",
            p => p.id(),
        }
    }

    /// 사람이 보는 이름
    pub fn label(self) -> &'static str {
        match self {
            Provider::Claude => "Claude",
            Provider::Codex => "ChatGPT",
            Provider::Gemini => crate::lang::t("안티그래비티"),
            Provider::OpenCode => "OpenCode",
            Provider::Orca => "Orca",
        }
    }

    /// 프로그램 이름
    pub fn program(self) -> &'static str {
        match self {
            Provider::Claude => "Claude Code",
            Provider::Codex => "Codex",
            Provider::Gemini => "Antigravity CLI",
            Provider::OpenCode => "OpenCode",
            Provider::Orca => "Orca",
        }
    }

    pub fn from_id(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.id() == s)
    }

    /// 공식 설치 안내(그 회사 문서)
    pub fn install_url(self) -> &'static str {
        match self {
            Provider::Claude => "https://code.claude.com/docs/en/setup",
            Provider::Codex => "https://developers.openai.com/codex/cli",
            Provider::Gemini => "https://antigravity.google",
            Provider::OpenCode => "https://opencode.ai",
            Provider::Orca => "https://orca.dev",
        }
    }

    /// 이 컴퓨터의 로그인까지 지우는 명령(앱에서 [연결 끊기] 뒤 사람이 원할 때만). OpenCode 는 모델 회사마다 따로라, Orca 는 계정을 앱이 관리해 없음
    pub fn logout_args(self) -> Option<&'static [&'static str]> {
        match self {
            Provider::Claude => Some(&["auth", "logout"]),
            Provider::Codex => Some(&["logout"]),
            Provider::Gemini => Some(&["logout"]),
            Provider::OpenCode | Provider::Orca => None,
        }
    }

    /// 로그인 명령(각 프로그램 자기 것)
    pub fn login_args(self) -> &'static [&'static str] {
        match self {
            Provider::Claude => &["auth", "login"],
            Provider::Codex => &["login"],
            Provider::Gemini => &["login"],
            // OpenCode 는 모델 회사마다 따로 — 연결할 곳을 고르는 로그인(무료 모델은 로그인 없이도 됨)
            Provider::OpenCode => &["auth", "login"],
            // Orca 는 계정을 앱이 관리 — "로그인" 자리는 앱 켜기
            Provider::Orca => &["open"],
        }
    }
}

/// `claude auth` 가 생긴 판(2.1.248 이상)
const CLAUDE_MIN: (u64, u64, u64) = (2, 1, 248);

#[derive(Debug, Clone, Serialize, Default)]
pub struct Status {
    pub provider: &'static str,
    pub installed: bool,
    /// 찾은 프로그램 자리(사람이 어느 것을 쓰는지 볼 수 있게)
    pub path: String,
    pub version: String,
    pub logged_in: bool,
    /// 사람이 읽는 한 줄: "Max 구독" · "ChatGPT 로그인" · "API 키(쓴 만큼 요금)"
    pub plan: String,
    /// 문제가 있을 때 한 줄(판이 낮음, 상태를 못 읽음 등)
    pub problem: String,
    /// 그 AI 에 붙은 그림 도구(Claude·OpenCode 의 MCP — 예: "Higgsfield"). 비면 못 찾음
    pub image_tools: Vec<String>,
    /// 사람이 앱의 [AI 연결]에서 [연결]했는지 — 아니면 깔려 있고 로그인돼 있어도 앱이 쓰지 않음
    pub connected: bool,
}

impl Status {
    /// 앱이 지금 쓸 수 있나: 사람이 연결했고 로그인돼 있음
    pub fn usable(&self) -> bool {
        self.connected && self.logged_in
    }
}

/// 사람이 앱의 [AI 연결]에서 [연결]한 AI — 이 밖의 AI 는
/// 이 컴퓨터에 깔려 있고 로그인돼 있어도 앱(펫 대화·예약·공방·에이전트)이 띄우지 않음. None = 아직 안 정함(시험) — 앱은 켤 때 설정으로 정함
static ON: std::sync::RwLock<Option<Vec<String>>> = std::sync::RwLock::new(None);

pub fn set_connected(list: &[String]) {
    if let Ok(mut g) = ON.write() {
        *g = Some(list.to_vec());
    }
}

pub fn is_connected(p: Provider) -> bool {
    ON.read().map(|g| g.as_ref().is_none_or(|l| l.iter().any(|x| x == p.id()))).unwrap_or(false)
}

// ---------- 프로그램 찾기 ----------

/// 자식 프로그램에 줄 PATH — 맥은 로그인 셸의 PATH(파인더에서 켠 앱은 PATH 가 짧아 npm 으로 깐 claude·node 를 못 찾음),
/// 윈도우는 레지스트리의 지금 PATH(앱을 켠 뒤 깐 agy·OpenCode 설치 스크립트가 더한 자리 — 켤 때 물려받은 PATH 엔 없음)
/// + 지금 PATH + 흔히 까는 자리. 30초 지나면 다시 셈(예전엔 켤 때 한 번만 세어, 켠 뒤 깐 프로그램을 끝내 못 찾았음).
pub fn child_path() -> &'static str {
    static P: std::sync::Mutex<Option<(Instant, &'static str)>> = std::sync::Mutex::new(None);
    let mut g = P.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((t, p)) = *g {
        if t.elapsed() < Duration::from_secs(30) {
            return p;
        }
    }
    let mut dirs: Vec<PathBuf> = Vec::new();
    #[cfg(target_os = "macos")]
    if let Some(p) = login_path_cached() {
        dirs.extend(std::env::split_paths(&p));
    }
    #[cfg(windows)]
    if let Some(p) = platform::registry_path() {
        dirs.extend(std::env::split_paths(&p));
    }
    if let Some(p) = std::env::var_os("PATH") {
        dirs.extend(std::env::split_paths(&p));
    }
    dirs.extend(extra_dirs());
    let dirs = whole_dirs(dirs);
    let joined = std::env::join_paths(dirs).map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    // 전에 만든 같은 글이 있으면 그대로(새로 셀 때마다 새는 것을 막음 — 글이 몇 가지 사이를 오가도)
    static MADE: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(Vec::new());
    let mut made = MADE.lock().unwrap_or_else(|e| e.into_inner());
    let p: &'static str = match made.iter().find(|x| **x == joined) {
        Some(x) => x,
        None => {
            let x: &'static str = Box::leak(joined.into_boxed_str());
            made.push(x);
            x
        }
    };
    *g = Some((Instant::now(), p));
    p
}

/// 온 경로인 자리만, 겹치지 않게. PATH 의 `.`·`node_modules/.bin` 같은 자리는 펫이 일하는 폴더를 가리켜, 거기 있는 같은 이름의 파일이 돌 수 있음
fn whole_dirs(mut dirs: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    dirs.retain(|d| d.is_absolute() && seen.insert(d.clone()));
    dirs
}

/// 맥: 로그인 셸 PATH — 처음 한 번은 기다려 받고, 그 뒤엔 마지막으로 받은 것을 쓰며 10분마다 뒤에서 새로 받음
/// (셸이 느려 한 번 답이 없어도 예전 것을 그대로 — 창 실을 막지 않게)
#[cfg(target_os = "macos")]
fn login_path_cached() -> Option<String> {
    static L: std::sync::Mutex<(Option<String>, Option<Instant>, bool)> = std::sync::Mutex::new((None, None, false));
    let mut g = L.lock().unwrap_or_else(|e| e.into_inner());
    if g.1.is_none() {
        g.0 = login_shell_path();
        g.1 = Some(Instant::now());
        return g.0.clone();
    }
    if !g.2 && g.1.is_some_and(|t| t.elapsed() > Duration::from_secs(600)) {
        g.2 = true;
        std::thread::spawn(|| {
            let got = login_shell_path();
            let mut g = L.lock().unwrap_or_else(|e| e.into_inner());
            if got.is_some() {
                g.0 = got;
            }
            g.1 = Some(Instant::now());
            g.2 = false;
        });
    }
    g.0.clone()
}

/// 맥: 사람이 터미널에서 쓰는 PATH(로그인·대화형 셸에 물음, 5초 안에 답이 없으면 포기)
#[cfg(target_os = "macos")]
fn login_shell_path() -> Option<String> {
    const MARK: &str = "__MYPET_PATH__";
    let shell = std::env::var("SHELL").ok().filter(|s| s.starts_with('/')).unwrap_or_else(|| "/bin/zsh".into());
    let mut c = Command::new(shell);
    c.args(["-ilc", &format!("printf '\\n{MARK}%s{MARK}\\n' \"$PATH\"")]);
    let (_, out, _) = capture(c, Duration::from_secs(5))?;
    let start = out.find(MARK)? + MARK.len();
    let end = start + out[start..].find(MARK)?;
    Some(out[start..end].to_owned())
}

fn extra_dirs() -> Vec<PathBuf> {
    let mut v = Vec::new();
    let home = crate::config::home();
    if let Some(h) = &home {
        for d in [".local/bin", ".claude/local", ".npm-global/bin", ".bun/bin", ".volta/bin", ".opencode/bin", ".local/share/mise/shims"] {
            v.push(h.join(d));
        }
    }
    #[cfg(target_os = "macos")]
    {
        v.push("/opt/homebrew/bin".into());
        v.push("/usr/local/bin".into());
        // nvm 으로 깐 node — 새 판 먼저
        if let Some(h) = &home {
            let mut nodes: Vec<PathBuf> = std::fs::read_dir(h.join(".nvm/versions/node")).into_iter().flatten().flatten().map(|e| e.path().join("bin")).collect();
            nodes.sort_by(|a, b| version_key(&b.to_string_lossy()).cmp(&version_key(&a.to_string_lossy())));
            v.extend(nodes);
        }
    }
    #[cfg(windows)]
    {
        if let Ok(a) = std::env::var("APPDATA") {
            v.push(PathBuf::from(a).join("npm"));
        }
        if let Ok(p) = std::env::var("ProgramFiles") {
            v.push(PathBuf::from(p).join("nodejs"));
        }
        // 공식 설치 스크립트 자리(agy: %LOCALAPPDATA%\agy\bin) · winget 링크 · mise
        if let Ok(l) = std::env::var("LOCALAPPDATA") {
            let l = PathBuf::from(l);
            v.push(l.join(r"agy\bin"));
            v.push(l.join(r"Microsoft\WinGet\Links"));
            v.push(l.join(r"mise\shims"));
        }
        if let Some(h) = &home {
            v.push(h.join(r"scoop\shims"));
        }
        if let Ok(p) = std::env::var("ProgramData") {
            v.push(PathBuf::from(p).join(r"chocolatey\bin"));
        }
    }
    v
}

/// 글 속 첫 "숫자.숫자.숫자" 를 비교용으로(없으면 0.0.0)
fn version_key(s: &str) -> (u64, u64, u64) {
    let start = s.find(|c: char| c.is_ascii_digit()).unwrap_or(s.len());
    let mut it = s[start..].split(|c: char| !c.is_ascii_digit()).filter(|x| !x.is_empty()).map(|x| x.parse().unwrap_or(0));
    (it.next().unwrap_or(0), it.next().unwrap_or(0), it.next().unwrap_or(0))
}

/// 프로그램 자리 — 부를 때마다 찾는다(판마다 자리가 바뀔 수 있음). 시험용으로 MYPET_CLAUDE·MYPET_CODEX 로 바꿀 수 있음.
pub fn find(p: Provider) -> Option<PathBuf> {
    let env_key = match p {
        Provider::Claude => "MYPET_CLAUDE",
        Provider::Codex => "MYPET_CODEX",
        Provider::Gemini => "MYPET_GEMINI",
        Provider::OpenCode => "MYPET_OPENCODE",
        Provider::Orca => "MYPET_ORCA",
    };
    if let Some(v) = std::env::var_os(env_key) {
        let path = PathBuf::from(v);
        return path.is_file().then_some(path);
    }
    let base = p.exe();
    #[cfg(windows)]
    let names = [format!("{base}.exe"), format!("{base}.cmd")];
    #[cfg(not(windows))]
    let names = [base.to_owned()];
    for dir in std::env::split_paths(child_path()) {
        for n in &names {
            let c = dir.join(n);
            if c.is_file() && !looks_like_desktop_app(&c) && is_real_cli(p, &c) {
                return Some(c);
            }
        }
    }
    match p {
        Provider::Claude => None,
        Provider::Codex => codex_in_desktop_app().filter(|c| is_real_cli(p, c)),
        Provider::Gemini => agy_in_known_dirs().filter(|c| is_real_cli(p, c)),
        Provider::OpenCode => opencode_in_app().filter(|c| is_real_cli(p, c)),
        Provider::Orca => orca_in_app().filter(|c| is_real_cli(p, c)),
    }
}

/// OpenCode 데스크톱 앱 안의 CLI(PATH 에 안 올림 — 가상 PC 에 실제로 깔아 봄:
/// 윈도우 %LOCALAPPDATA%\Programs\ai.opencode.desktop\resources\opencode-cli.exe, 맥 OpenCode.app/Contents/Resources/opencode-cli)
fn opencode_in_app() -> Option<PathBuf> {
    let mut c: Vec<PathBuf> = Vec::new();
    #[cfg(target_os = "macos")]
    {
        c.push(PathBuf::from("/Applications/OpenCode.app/Contents/Resources/opencode-cli"));
        if let Some(h) = crate::config::home() {
            c.push(h.join("Applications/OpenCode.app/Contents/Resources/opencode-cli"));
        }
    }
    #[cfg(windows)]
    if let Some(l) = std::env::var_os("LOCALAPPDATA") {
        let base = PathBuf::from(l).join("Programs");
        for app in ["ai.opencode.desktop", "OpenCode", "opencode"] {
            c.push(base.join(app).join("resources").join("opencode-cli.exe"));
        }
    }
    c.into_iter().find(|p| p.is_file())
}

/// PATH 에 안 올라간 안티그래비티 CLI 자리(윈도우 설치 스크립트: %LOCALAPPDATA%\agy\bin\agy.exe — 가상 PC 에 실제로 깔아 봄).
/// 안티그래비티 '앱'(허브)에는 agy 가 들어 있지 않음(앱 묶음 안엔 language_server 뿐) — 앱만 깔린 PC 는 CLI 를 따로 깔아야 함
fn agy_in_known_dirs() -> Option<PathBuf> {
    let mut c: Vec<PathBuf> = Vec::new();
    #[cfg(windows)]
    if let Some(l) = std::env::var_os("LOCALAPPDATA") {
        let l = PathBuf::from(l);
        c.push(l.join(r"agy\bin\agy.exe"));
        c.push(l.join(r"Programs\Antigravity\bin\agy.exe"));
    }
    if let Some(h) = crate::config::home() {
        c.push(h.join(if cfg!(windows) { r".local\bin\agy.exe" } else { ".local/bin/agy" }));
    }
    c.into_iter().find(|p| p.is_file())
}

/// 안티그래비티 데스크톱 앱(편집기) 자리 — 찾으면 "앱은 있는데 명령줄이 없다"고 말하려고만 씀(앱으로 펫 일을 하지는 않음)
fn antigravity_app() -> Option<PathBuf> {
    let mut c: Vec<PathBuf> = Vec::new();
    #[cfg(target_os = "macos")]
    {
        c.push(PathBuf::from("/Applications/Antigravity.app"));
        if let Some(h) = crate::config::home() {
            c.push(h.join("Applications/Antigravity.app"));
        }
    }
    #[cfg(windows)]
    {
        if let Some(l) = std::env::var_os("LOCALAPPDATA") {
            c.push(PathBuf::from(l).join(r"Programs\Antigravity\Antigravity.exe"));
        }
        if let Some(pf) = std::env::var_os("ProgramFiles") {
            c.push(PathBuf::from(pf).join(r"Antigravity\Antigravity.exe"));
        }
    }
    c.into_iter().find(|p| p.exists())
}

/// Orca 앱 안의 orca 명령(PATH 에 안 깔았을 때)
fn orca_in_app() -> Option<PathBuf> {
    let mut c: Vec<PathBuf> = Vec::new();
    #[cfg(target_os = "macos")]
    {
        c.push(PathBuf::from("/Applications/Orca.app/Contents/Resources/bin/orca"));
        if let Some(h) = std::env::var_os("HOME") {
            c.push(PathBuf::from(h).join("Applications/Orca.app/Contents/Resources/bin/orca"));
        }
    }
    #[cfg(windows)]
    if let Some(l) = std::env::var_os("LOCALAPPDATA") {
        let base = PathBuf::from(l).join("Programs").join("Orca").join("resources").join("bin");
        c.push(base.join("orca.cmd"));
        c.push(base.join("orca.exe"));
    }
    c.into_iter().find(|p| p.is_file())
}

/// 데스크톱 앱(창이 뜨는 프로그램)의 실행 파일로 보이면 true — 부르면 그 앱이 뜨거나 엉킨다.
/// 윈도우 앱 실행 별칭(…\WindowsApps\), Claude 데스크톱 설치 자리(AnthropicClaude), Electron 옆 파일(resources\app.asar 등)·Squirrel Update.exe.
fn looks_like_desktop_app(path: &Path) -> bool {
    let s = path.to_string_lossy().to_ascii_lowercase().replace('\\', "/");
    if s.contains("/windowsapps/") || s.contains("/anthropicclaude/") || (s.contains(".app/contents/macos/claude") && !s.contains("claude-code")) {
        return true;
    }
    let Some(dir) = path.parent() else { return false };
    let real_dir = std::fs::canonicalize(path).ok().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_else(|| dir.to_path_buf());
    [dir, real_dir.as_path()].iter().any(|d| {
        d.join("resources").join("app.asar").exists()
            || d.join("chrome_100_percent.pak").exists()
            || d.join("icudtl.dat").exists()
            || d.join("Update.exe").exists()
    })
}

/// `--version` 이 그 프로그램이라고 답하는지(Claude: "… (Claude Code)", Codex: "codex-cli …"). 맞으면 기억해 두고 다시 묻지 않음.
fn is_real_cli(p: Provider, path: &Path) -> bool {
    static SEEN: OnceLock<std::sync::Mutex<HashMap<PathBuf, bool>>> = OnceLock::new();
    let seen = SEEN.get_or_init(Default::default);
    if let Some(&ok) = seen.lock().ok().and_then(|m| m.get(path).copied()).as_ref() {
        return ok;
    }
    let mut c = command(path);
    c.arg("--version");
    // 처음 켜는 큰 실행 파일은 백신 검사 때문에 오래 걸림(가상 PC: opencode-cli 처음 31초·두 번째 3초, agy 11~14초)
    let Some((_, out, err)) = capture(c, Duration::from_secs(90)) else {
        log(format!("{} 이(가) --version 에 답하지 않아 쓰지 않습니다: {}", p.id(), path.display()));
        return false; // 기억하지 않음(다음에 다시 봄)
    };
    let ok = version_says(p, &format!("{out}\n{err}"));
    if !ok {
        log(format!("{} 이(가) 아닌 프로그램이라 쓰지 않습니다: {}", p.id(), path.display()));
    }
    if let Ok(mut m) = seen.lock() {
        m.insert(path.to_path_buf(), ok);
    }
    ok
}

fn version_says(p: Provider, text: &str) -> bool {
    let t = text.to_ascii_lowercase();
    match p {
        Provider::Claude => t.contains("claude code"),
        Provider::Codex => t.contains("codex"),
        // `agy --version` 은 판 번호만("1.5.31")
        Provider::Gemini => t.contains("antigravity") || version_like(&t),
        Provider::OpenCode => t.contains("opencode"),
        // `orca --version` 은 판 번호만("1.4.302")
        Provider::Orca => t.contains("orca") || version_like(&t),
    }
}

/// "1.5.31" 처럼 판 번호만 있는 글
fn version_like(t: &str) -> bool {
    t.trim().split('.').count() >= 2 && t.trim().chars().next().is_some_and(|c| c.is_ascii_digit())
}

/// Codex 데스크톱 앱 안에 든 codex(PATH 에 없음 — 맥: 앱 이름이 ChatGPT.app, 번들 ID com.openai.codex)
fn codex_in_desktop_app() -> Option<PathBuf> {
    // 앱이 먼저 보는 자리와 같음
    if let Some(v) = std::env::var_os("CODEX_CLI_PATH").map(PathBuf::from) {
        let exe = if v.is_dir() { v.join(if cfg!(windows) { "codex.exe" } else { "codex" }) } else { v };
        if exe.is_file() {
            return Some(exe);
        }
    }
    #[cfg(target_os = "macos")]
    {
        let inside = |app: &Path| {
            ["Contents/Resources/codex-cli/CodexCLI.app/Contents/MacOS/codex", "Contents/Resources/codex-cli/bin/codex"]
                .iter()
                .map(|r| app.join(r))
                .find(|c| c.is_file())
        };
        let mut roots = vec![PathBuf::from("/Applications")];
        if let Some(h) = crate::config::home() {
            roots.push(h.join("Applications"));
        }
        for root in &roots {
            for name in ["ChatGPT.app", "Codex.app"] {
                if let Some(c) = inside(&root.join(name)) {
                    return Some(c);
                }
            }
        }
        // 앱 이름이 또 바뀌었을 때 — 번들 ID 로 찾음
        let mut c = Command::new("/usr/bin/mdfind");
        c.arg("kMDItemCFBundleIdentifier == 'com.openai.codex'");
        if let Some((_, out, _)) = capture(c, Duration::from_secs(4)) {
            for line in out.lines().map(str::trim).filter(|l| l.ends_with(".app")) {
                if let Some(c) = inside(Path::new(line)) {
                    return Some(c);
                }
            }
        }
        None
    }
    #[cfg(windows)]
    {
        // 스토어 앱은 원본(WindowsApps)을 바로 못 부름 → 앱이 옮겨 두는 자리들(앱 코드·이슈 #28278)
        let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
        let home = crate::config::home();
        let mut c: Vec<PathBuf> = Vec::new();
        if let Some(l) = &local {
            c.push(l.join(r"OpenAI\Codex\bin\codex.exe"));
            c.push(l.join(r"Programs\OpenAI\Codex\bin\codex.exe"));
        }
        if let Some(h) = &home {
            c.push(h.join(r".codex\plugins\.plugin-appserver\codex.exe"));
            let mut rel: Vec<PathBuf> = std::fs::read_dir(h.join(r".codex\packages\standalone\releases")).into_iter().flatten().flatten().map(|e| e.path()).collect();
            rel.sort_by_key(|p| std::cmp::Reverse(version_key(&p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())));
            c.extend(rel.into_iter().map(|r| r.join(r"bin\codex.exe")));
        }
        c.into_iter().find(|p| p.is_file())
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    None
}

/// 자식 프로그램 기본 꾸밈: PATH, 창 없이(윈도우)·따로 무리(맥), Claude Code 안에서 켠 경우 남는 표시 지우기
fn command(program: &Path) -> Command {
    let mut c = platform::program(program, child_path());
    c.env("PATH", child_path());
    for k in ["CLAUDECODE", "CLAUDE_CODE_ENTRYPOINT", "CLAUDE_CODE_SSE_PORT", "CLAUDE_AGENT_SDK_VERSION"] {
        c.env_remove(k);
    }
    platform::prepare_child(&mut c);
    c
}

/// 짧은 명령을 돌려 (성공, 표준 출력, 표준 오류). 시간을 넘기면 끝내고 None.
fn capture(mut cmd: Command, timeout: Duration) -> Option<(bool, String, String)> {
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(target_os = "macos")]
    platform::prepare_child(&mut cmd);
    let mut child = cmd.spawn().ok()?;
    let read = |s: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            if let Some(mut s) = s {
                let _ = s.read_to_end(&mut buf);
            }
            String::from_utf8_lossy(&buf).into_owned()
        })
    };
    let out = read(child.stdout.take().map(|s| Box::new(s) as Box<dyn Read + Send>));
    let err = read(child.stderr.take().map(|s| Box::new(s) as Box<dyn Read + Send>));
    let until = Instant::now() + timeout;
    let ok = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st.success(),
            Ok(None) if Instant::now() < until => std::thread::sleep(Duration::from_millis(30)),
            _ => {
                platform::kill_tree(child.id());
                let _ = child.kill();
                return None;
            }
        }
    };
    Some((ok, out.join().unwrap_or_default(), err.join().unwrap_or_default()))
}

// ---------- 상태 ----------

/// 이 컴퓨터에서 그 AI 의 로그인을 지움(앱의 [연결 끊기] 뒤 사람이 고를 때만) — 프로그램 자기 로그아웃 명령
pub fn logout(p: Provider) -> Result<(), String> {
    let args = p.logout_args().ok_or_else(|| crate::lang::tf("{ai} 는 앱에서 로그아웃할 수 없어요", &[("ai", &p.label())]))?;
    let path = find(p).ok_or_else(|| crate::lang::tf("{ai} 를 이 컴퓨터에서 찾지 못했어요", &[("ai", &p.program())]))?;
    let mut c = command(&path);
    c.args(args);
    match capture(c, Duration::from_secs(60)) {
        Some((true, _, _)) => Ok(()),
        Some((false, out, err)) => Err(crate::lang::tf("{ai} 로그아웃이 안 됐어요: {text}", &[("ai", &p.program()), ("text", &format!("{out} {err}").trim().chars().take(160).collect::<String>())])),
        None => Err(crate::lang::tf("{ai} 가 로그아웃 답을 주지 않았어요", &[("ai", &p.program())])),
    }
}

pub fn check(p: Provider) -> Status {
    let mut st = Status { provider: p.id(), connected: is_connected(p), ..Default::default() };
    let Some(path) = find(p) else {
        // 안티그래비티 앱만 깔린 PC — 앱 묶음엔 agy 가 없어 못 찾은 까닭을 한 줄로
        if matches!(p, Provider::Gemini) {
            if let Some(app) = antigravity_app() {
                st.problem = crate::lang::tf("안티그래비티 앱은 있어요({path}) — 펫이 쓰는 명령줄(agy)은 앱에 들어 있지 않아요. [연결]을 누르면 따로 깔고 로그인해요", &[("path", &app.display())]);
            }
        }
        return st;
    };
    st.installed = true;
    st.path = path.to_string_lossy().into_owned();
    let mut c = command(&path);
    c.arg("--version");
    if let Some((_, out, err)) = capture(c, Duration::from_secs(60)) {
        st.version = format!("{out}{err}").lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("").chars().take(60).collect();
    }
    match p {
        Provider::Claude => check_claude(&path, &mut st),
        Provider::Codex => check_codex(&path, &mut st),
        Provider::Gemini => check_gemini(&path, &mut st),
        Provider::OpenCode => check_opencode(&path, &mut st),
        Provider::Orca => check_orca(&path, &mut st),
    }
    if st.logged_in && matches!(p, Provider::Claude | Provider::OpenCode) {
        st.image_tools = image_servers(p, &path).iter().filter(|s| s.checked).map(|s| s.label().to_owned()).collect();
    }
    st
}

/// 그 AI 에 붙은 도구 서버 하나
#[derive(Debug, Clone, PartialEq)]
pub struct ImageServer {
    /// `mcp list` 에 적힌 이름 그대로("claude.ai Higgsfield")
    pub name: String,
    /// 힉스필드인가(이름이나 주소로 알아봄) — 쓰는 도구를 앱이 알고 있음(connector.rs)
    pub higgsfield: bool,
    /// 이름이 그림 쪽인가 — 어느 도구를 쓸지는 그 AI 에게 고르게 함(imagetool.rs)
    pub image: bool,
    /// 붙은 것이 확인됨 — 아니면 목록에는 있으나 프로그램이 붙여 보지 않은 것(Claude 는 사람이 그 폴더에서 켠 적이 없으면 손수 붙인 서버를 확인하지 않음)
    pub checked: bool,
    /// 이 컴퓨터나 같은 공유기 안에서 도는가 — 목록에 자리가 안 적히면 None
    pub near: Option<bool>,
}

impl ImageServer {
    /// 사람에게 보이는 이름
    pub fn label(&self) -> &str {
        self.name.strip_prefix("claude.ai ").unwrap_or(&self.name).trim()
    }
}

/// 그 AI 에 붙은 그림 도구 — `<cli> mcp list` 에서 이름이 그림 쪽인 연결(Claude 는 claude.ai 커넥터도 나옴: "claude.ai Higgsfield: … - ✔ Connected").
/// 못 붙은 것(✗·Needs authentication·failed)은 빼고, 붙여 보지 않은 것은 checked 없이
pub fn image_servers(p: Provider, path: &Path) -> Vec<ImageServer> {
    image_only(tool_servers(p, path))
}

fn image_only(all: Vec<ImageServer>) -> Vec<ImageServer> {
    all.into_iter().filter(|s| s.higgsfield || s.image).collect()
}

/// 그 AI 에 붙은 도구 서버 모두(그림 쪽이 아닌 것도)
pub fn tool_servers(p: Provider, path: &Path) -> Vec<ImageServer> {
    static CACHE: OnceLock<std::sync::Mutex<HashMap<PathBuf, (Instant, Vec<ImageServer>)>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    if let Some((t, v)) = cache.lock().ok().and_then(|m| m.get(path).cloned()) {
        if t.elapsed() < Duration::from_secs(600) {
            return v;
        }
    }
    let ask = || {
        let mut c = command(path);
        c.args(["mcp", "list"]);
        capture(c, Duration::from_secs(60)).map(|(_, out, _)| out)
    };
    let mut out = ask();
    // OpenCode 2 는 뒤쪽 서비스가 설정을 다 읽기 전에 물으면 "없음"이라고 답함 — 조금 뒤 한 번 더
    if p == Provider::OpenCode && out.as_ref().is_some_and(|o| o.contains("No MCP servers")) {
        std::thread::sleep(Duration::from_secs(2));
        out = ask().or(out);
    }
    let mut m = cache.lock().unwrap_or_else(|e| e.into_inner());
    let v = match out {
        Some(o) => parse_servers(&o),
        // 답이 없으면 예전 것을 그대로(잠깐 느린 것으로 그림 AI 가 사라졌다 나타나지 않게)
        None => m.get(path).map(|(_, v)| v.clone()).unwrap_or_default(),
    };
    m.insert(path.to_path_buf(), (Instant::now(), v.clone()));
    v
}

fn parse_servers(out: &str) -> Vec<ImageServer> {
    const KEYS: [&str; 19] = [
        "image", "imagen", "banana", "replicate", "midjourney", "comfy", "flux", "stability", "stable-diffusion", "stable diffusion", "dall", "ideogram",
        "leonardo", "recraft", "krea", "gpt-image", "sdxl", "fal.ai", "fal-ai",
    ];
    // 앞 기호(●·✓·│ 등) 떼기
    let bare = |line: &str| line.trim().trim_start_matches(|c: char| !c.is_alphanumeric()).trim().to_owned();
    let out = no_color(out);
    let mut v: Vec<ImageServer> = Vec::new();
    let mut lines = out.lines().peekable();
    while let Some(line) = lines.next() {
        let l = bare(line);
        let low = l.to_lowercase();
        let checked = low.contains("connected") || line.contains('✓') || line.contains('✔');
        if !(checked || low.contains("not checked")) || low.contains("needs auth") || low.contains("failed") || low.contains('✗') || low.contains("disabled") || low.contains("not connected") {
            continue;
        }
        // Claude: "이름: 명령·주소 - ✔ Connected" / OpenCode: "이름   connected"(이름에 띄어쓰기가 있을 수 있고, 로그인해 붙인 것은 뒤에 "(OAuth)"), 판에 따라 다음 줄에 주소
        let name = match l.find(": ").or_else(|| l.rfind(" connected")) {
            Some(i) => l[..i].trim(),
            None => l.as_str(),
        };
        let nl = name.to_lowercase();
        if name.is_empty() || name.len() > 60 || nl.starts_with("http") || name.contains('/') {
            continue;
        }
        let next = lines.peek().map(|n| bare(n).to_lowercase()).filter(|n| n.starts_with("http"));
        let place = l[name.len()..].strip_prefix(": ").map(str::to_owned).or_else(|| next.clone());
        // 주소가 아니면 이 컴퓨터에서 도는 명령
        let near = place.map(|x| x.to_lowercase()).map(|x| !(x.starts_with("http://") || x.starts_with("https://")) || connector::near_url(x.split_whitespace().next().unwrap_or("")));
        let higgsfield = low.contains("higgsfield") || next.is_some_and(|n| n.contains("higgsfield"));
        let image = KEYS.iter().any(|k| nl.contains(k)) || nl == "fal";
        if !v.iter().any(|x| x.name == name) {
            v.push(ImageServer { name: name.to_owned(), higgsfield, image, checked, near });
        }
    }
    v
}

/// 그 도구 서버(id — server_id 모양)가 이 컴퓨터나 같은 공유기 안에서 도는가. 모르면 아님
pub fn server_near(p: Provider, bin: &Path, id: &str) -> bool {
    let Some(s) = tool_servers(p, bin).into_iter().find(|s| server_id(p, &s.name) == id) else { return false };
    s.near.unwrap_or_else(|| {
        // OpenCode 2 의 목록에는 이름만 있어 설정에서 자리를 봄
        let mut c = command(bin);
        c.args(["debug", "config"]);
        let out = capture(c, Duration::from_secs(60)).map(|(_, out, _)| out).unwrap_or_default();
        out.find(['[', '{']).and_then(|i| serde_json::from_str::<Value>(out[i..].trim()).ok()).is_some_and(|v| near_in(&v, &s.name) == Some(true))
    })
}

/// 설정 속 그 이름의 도구 서버 자리 — 여러 곳에 적혀 있으면 모두 가까워야 함
fn near_in(v: &Value, name: &str) -> Option<bool> {
    let both = |a: Option<bool>, b: Option<bool>| match (a, b) {
        (Some(x), Some(y)) => Some(x && y),
        (a, b) => a.or(b),
    };
    let here = v.get(name).and_then(|s| match (s["url"].as_str(), s.get("command")) {
        (Some(u), _) => Some(connector::near_url(u)),
        (None, Some(_)) => Some(true),
        _ => None,
    });
    let kids: Box<dyn Iterator<Item = &Value>> = match v {
        Value::Object(o) => Box::new(o.values()),
        Value::Array(a) => Box::new(a.iter()),
        _ => return None,
    };
    kids.fold(here, |a, k| both(a, near_in(k, name)))
}

/// 터미널 색 글자(ESC [ 숫자 m)를 뺌
pub(crate) fn no_color(s: &str) -> String {
    let mut parts = s.split("\u{1b}[");
    let mut out = parts.next().unwrap_or("").to_owned();
    for p in parts {
        out += p.trim_start_matches(|c: char| c.is_ascii_digit() || c == ';').strip_prefix('m').unwrap_or(p);
    }
    out
}

/// 도구 서버 이름 → 그 AI 가 도구 이름에 쓰는 모양(영문·숫자·_·- 밖은 _). claude.ai 커넥터는 이어진 _ 를 하나로 줄이고 끝을 다듬음
pub fn server_id(p: Provider, name: &str) -> String {
    let mut id = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() || c == '-' {
            id.push(c);
        } else {
            // 두 프로그램 모두 UTF-16 자리마다 하나씩 바꿈
            id.extend(std::iter::repeat_n('_', c.len_utf16()));
        }
    }
    if p == Provider::Claude && name.starts_with("claude.ai ") {
        return id.split('_').filter(|s| !s.is_empty()).collect::<Vec<_>>().join("_");
    }
    id
}

/// 도구의 전체 이름 앞에 붙는 말(server — server_id 모양)
pub fn tool_prefix(p: Provider, server: &str) -> String {
    if p == Provider::Claude { format!("mcp__{server}__") } else { format!("{server}_") }
}

/// Gemini(안티그래비티 CLI): `agy login --status` — 로그인돼 있으면 0 으로 끝나고 "Signed in as …" 를 적음(계정 이름은 읽지 않음)
fn check_gemini(path: &Path, st: &mut Status) {
    let mut c = command(path);
    c.args(["login", "--status"]);
    let Some((ok, _, _)) = capture(c, Duration::from_secs(20)) else {
        st.problem = crate::lang::t("로그인 상태를 읽지 못했어요(답이 늦음)").into();
        return;
    };
    st.logged_in = ok;
    if ok {
        st.plan = crate::lang::t("Google 로그인").into();
    }
}

/// OpenCode: 로그인은 모델 회사마다 따로라, 깔려 있고 고를 모델이 하나라도 있으면 쓸 수 있음
fn check_opencode(path: &Path, st: &mut Status) {
    match opencode_models(path) {
        Ok(list) => {
            st.logged_in = true;
            st.plan = crate::lang::tf("모델 {n}개 · 무료·로컬 모델도 돼요", &[("n", &list.models.len())]);
        }
        Err(e) => st.problem = crate::lang::tf("고를 수 있는 모델이 없어요({e}) — OpenCode 에서 모델을 골라 주세요(무료 모델·로컬 Ollama 등)", &[("e", &e)]),
    }
}
/// Orca: 계정은 Orca 가 관리(읽지 않음). 앱이 꺼져 있어도 일 시킬 때 켜므로 쓸 수 있음으로 둠
fn check_orca(path: &Path, st: &mut Status) {
    st.logged_in = true;
    let mut c = command(path);
    c.args(["agent", "installed", "--json"]);
    st.plan = match capture(c, Duration::from_secs(20)).and_then(|(_, out, _)| orca_agents(&out)) {
        Some(list) => match list.models.iter().find(|m| m.is_default).or(list.models.first()) {
            Some(m) => crate::lang::tf("Orca 앱 · {name} 기본", &[("name", &m.name)]),
            None => crate::lang::t("Orca 앱").into(),
        },
        None => crate::lang::t("Orca 앱(꺼져 있으면 일 시킬 때 켜요)").into(),
    };
}

/// `orca agent installed --json` → 고를 수 있는 에이전트(모델 자리에 보임)
fn orca_agents(out: &str) -> Option<ModelList> {
    let v: Value = serde_json::from_str(out[out.find('{')?..].trim()).ok()?;
    let list = v.pointer("/result/agents")?.as_array()?;
    let models: Vec<ModelInfo> = list
        .iter()
        .filter_map(|a| {
            let id = a.get("id")?.as_str()?.to_owned();
            let name = a.get("name").and_then(Value::as_str).unwrap_or(&id).to_owned();
            let is_default = a.get("default").and_then(Value::as_bool).unwrap_or(false);
            Some(ModelInfo { desc: crate::lang::tf("Orca 의 {name} 대화", &[("name", &name)]), id, name, is_default, ..Default::default() })
        })
        .collect();
    let current = models.iter().find(|m| m.is_default).map(|m| m.id.clone()).unwrap_or_default();
    (!models.is_empty()).then_some(ModelList { models, current, current_effort: String::new() })
}

fn check_claude(path: &Path, st: &mut Status) {
    if !st.version.is_empty() && version_key(&st.version) < CLAUDE_MIN {
        st.problem = format!(
            "{}",
            crate::lang::tf(
                "Claude Code 판이 낮아요({ver}) — {min} 이상으로 올려 주세요",
                &[("ver", &st.version.split_whitespace().next().unwrap_or("")), ("min", &format!("{}.{}.{}", CLAUDE_MIN.0, CLAUDE_MIN.1, CLAUDE_MIN.2))]
            )
        );
    }
    let mut c = command(path);
    c.args(["auth", "status", "--json"]);
    let Some((_, out, _)) = capture(c, Duration::from_secs(20)) else {
        st.problem = crate::lang::t("로그인 상태를 읽지 못했어요(답이 늦음)").into();
        return;
    };
    match parse_claude_status(&out) {
        Some((logged_in, plan)) => {
            st.logged_in = logged_in;
            st.plan = plan;
        }
        None if st.problem.is_empty() => st.problem = crate::lang::t("로그인 상태를 읽지 못했어요 — Claude Code 를 새 판으로 올려 주세요").into(),
        None => {}
    }
}

/// `claude auth status --json` 에서 로그인 여부와 요금 방식만(이메일·조직은 읽지 않음)
fn parse_claude_status(out: &str) -> Option<(bool, String)> {
    let start = out.find('{')?;
    let v: Value = serde_json::from_str(out[start..].trim()).ok()?;
    let logged_in = v.get("loggedIn")?.as_bool()?;
    let method = v.get("authMethod").and_then(Value::as_str).unwrap_or("");
    let sub = v.get("subscriptionType").and_then(Value::as_str).unwrap_or("");
    let provider = v.get("apiProvider").and_then(Value::as_str).unwrap_or("firstParty");
    let plan = if !logged_in {
        String::new()
    } else if provider != "firstParty" {
        crate::lang::tf("{provider} 계정", &[("provider", &provider)])
    } else if method == "claude.ai" {
        match sub {
            "" => crate::lang::t("Claude 구독").into(),
            s => crate::lang::tf("{plan} 구독", &[("plan", &capitalize(s))]),
        }
    } else {
        crate::lang::t("API 키(쓴 만큼 요금)").into()
    };
    Some((logged_in, plan))
}

fn check_codex(path: &Path, st: &mut Status) {
    let mut c = command(path);
    c.args(["login", "status"]);
    let Some((ok, out, err)) = capture(c, Duration::from_secs(20)) else {
        st.problem = crate::lang::t("로그인 상태를 읽지 못했어요(답이 늦음)").into();
        return;
    };
    let (logged_in, plan) = parse_codex_status(ok, &format!("{out}\n{err}"));
    st.logged_in = logged_in;
    st.plan = plan;
}

/// `codex login status` — 로그인돼 있으면 0 으로 끝나고 "Logged in using ChatGPT" 처럼 적는다
fn parse_codex_status(ok: bool, text: &str) -> (bool, String) {
    let t = text.to_ascii_lowercase();
    let logged_in = ok && !t.contains("not logged in");
    let plan = if !logged_in {
        String::new()
    } else if t.contains("chatgpt") {
        crate::lang::t("ChatGPT 로그인").into()
    } else if t.contains("api key") {
        crate::lang::t("API 키(쓴 만큼 요금)").into()
    } else {
        crate::lang::t("로그인됨").into()
    };
    (logged_in, plan)
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

// ---------- 일 시키기 ----------

pub struct Task {
    pub provider: Provider,
    pub prompt: String,
    pub cwd: PathBuf,
    pub session: Option<String>,
    /// 고른 모델(없으면 그 프로그램 기본)
    pub model: Option<String>,
    /// 고른 노력(없으면 그 모델 기본) — 그 모델이 고를 수 있는 것만 넘김(main)
    pub effort: Option<String>,
    /// 펫 이름·성격·기억 — AI 지시에 덧붙임(빈 글이면 안 붙임)
    pub system: String,
    /// Claude 에 더 열어 둘 폴더(펫 기억 폴더 — 펫이 memory.md 를 직접 고치게)
    pub add_dirs: Vec<PathBuf>,
    /// 펫끼리 부르기 도구 서버(bridge.rs) — (실행 파일, 인자). 다른 펫이 없으면 None.
    /// 그 사람이 붙여 둔 MCP 는 그대로 두고 덧붙이기만(Claude `--mcp-config`, Codex `-c mcp_servers.…`)
    pub mcp: Option<(PathBuf, Vec<String>)>,
    /// 펫 이름(Orca 대화 탭 이름)
    pub name: String,
    /// 답 글만 받으면 되는 일(펫 만들기 에이전트) — 그 폴더의 파일 읽기만 열어 둠(look_args). 펫과의 대화는 늘 false
    pub look: bool,
}

/// 펫이 보일 말 — 대화창·펫 페이지로 그대로 넘김(JSON)
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Event {
    /// 이어 말하기 번호(Claude session_id · Codex thread_id)
    Session { id: String },
    /// 실제로 답한 모델(Claude 첫 줄에서)
    Model { name: String },
    /// 답 글(흘려 보냄 — 앞 글에 이어 붙임)
    Text { text: String },
    /// 한 일: "파일 읽기" · "hello.txt"
    Step { label: String, detail: String },
    /// 알림(한도, 권한이 없어 못 한 일 등). reset_at: 한도가 풀리는 때(유닉스 초)
    Notice { text: String, reset_at: Option<i64> },
    Done { ok: bool, stopped: bool, error: Option<String> },
}

pub struct Job {
    /// 자식 프로그램(Orca 는 없음 — 기다리기만 멈춤)
    pid: Option<u32>,
    stopped: Arc<AtomicBool>,
    /// '끝'을 이미 보냈음(두 번 보내지 않게)
    ended: Arc<AtomicBool>,
    /// 멈춘 뒤 출력 끝이 안 와도 '멈췄어요'를 보낼 곳
    fallback: Option<Arc<dyn Fn(Event) + Send + Sync>>,
}

/// 멈춘 뒤 이만큼 지나도 출력 끝이 안 오면(출력을 쥔 손자 프로그램 등) 기다리지 않고 '멈췄어요'로 끝냄
const STOP_GRACE: Duration = Duration::from_millis(2500);

impl Job {
    pub fn stop(&self) {
        self.stopped.store(true, Ordering::SeqCst);
        if let Some(pid) = self.pid {
            platform::kill_tree(pid);
        }
        if let Some(f) = self.fallback.clone() {
            let ended = self.ended.clone();
            std::thread::spawn(move || {
                std::thread::sleep(STOP_GRACE);
                if !ended.swap(true, Ordering::SeqCst) {
                    log("멈춘 뒤 출력 끝이 안 와 기다리지 않고 끝냄");
                    f(Event::Done { ok: false, stopped: true, error: None });
                }
            });
        }
    }
}

fn words(l: &[&str]) -> Vec<String> {
    l.iter().map(|s| s.to_string()).collect()
}

/// 앱이 정한 도구 설정 파일(안티그래비티) — 답 글만 받는 일의 폴더에 둠
const LOOK_AGY: &str = "look.json";
/// 앱이 정한 도구 설정 파일(OpenCode) — OpenCode 가 일하는 폴더에서 이 이름을 읽음
pub const OPENCODE_FILE: &str = "opencode.json";

/// 한 가지 일만 하는 에이전트 이름 — 그 사람의 에이전트와 겹치지 않는 이름
const ONLY: &str = "iconpet-only";

/// OpenCode 의 도구 설정(일하는 폴더의 opencode.json) — allow 에 적은 도구만.
/// 붙여 둔 도구를 코드로 부르는 칸(execute)은 닫아 둠 — 그래야 OpenCode 가 허락한 도구를 바로 보여 줌
fn opencode_only(allow: &[String]) -> Value {
    opencode_rules(allow.iter().map(|t| (t.as_str(), json!("allow"))))
}

fn opencode_rules<'a>(more: impl IntoIterator<Item = (&'a str, Value)>) -> Value {
    let mut rules = serde_json::Map::from_iter([("*".to_owned(), json!("deny"))]);
    rules.extend(more.into_iter().map(|(t, r)| (t.to_owned(), r)));
    // OpenCode 1 은 거절된 부르기가 있으면 거기서 끝냄 — 답은 끝까지 받게
    json!({ "permission": rules, "agent": { ONLY: { "mode": "primary", "description": "One job for iconpet", "permission": rules } }, "experimental": { "continue_loop_on_deny": true } })
}

/// AI 가 이 컴퓨터에서 할 수 있는 일을 정하는 인자. 펫과의 대화(look 없음)는 모두 열어 둠.
/// look 이 있으면 그 폴더의 파일 읽기만 — 안티그래비티·OpenCode 는 그 폴더의 설정 파일로 막으니 look_args 로 만들 것.
fn permit_args(p: Provider, look: Option<&Path>) -> Vec<String> {
    match (p, look) {
        (Provider::Claude, None) => words(&["--permission-mode", "bypassPermissions"]),
        // dontAsk = 물어봐야 하는 일(폴더 밖 읽기 등)은 거절. 붙여 둔 도구 서버는 싣지 않음
        (Provider::Claude, Some(_)) => words(&["--permission-mode", "dontAsk", "--tools", "Read", "--strict-mcp-config"]),
        (Provider::Gemini, None) => words(&["--dangerously-skip-permissions"]),
        (Provider::Gemini, Some(d)) => vec!["--dangerously-skip-permissions".into(), "--settings".into(), d.join(LOOK_AGY).to_string_lossy().into_owned()],
        (Provider::OpenCode, None) => words(&["--auto"]),
        (Provider::OpenCode, Some(_)) => words(&["--auto", "--agent", ONLY]),
        (_, None) => words(&["--dangerously-bypass-approvals-and-sandbox"]),
        // 읽기만 되는 모래 상자(네트워크도 막힘). 허락이 필요한 도구 서버 일은 never 라서 거절됨
        (_, Some(_)) => words(&["--sandbox", "read-only", "-c", r#"approval_policy="never""#, "-c", r#"web_search="disabled""#]),
    }
}

/// 답 글만 받으면 되는 일의 인자 — 그 폴더(dir)의 파일 읽기만 엶. 도구 설정을 못 쓰면 부르지 않음(Err)
pub fn look_args(p: Provider, dir: &Path) -> Result<Vec<String>, String> {
    let file = match p {
        Provider::Gemini => Some((LOOK_AGY, json!({ "permissions": { "deny": ["command(*)", "write_file(*)", "read_url(*)", "execute_url(*)", "mcp(*)"] } }))),
        Provider::OpenCode => Some((OPENCODE_FILE, opencode_only(&["read".into()]))),
        _ => None,
    };
    if let Some((name, v)) = file {
        std::fs::write(dir.join(name), v.to_string()).map_err(|e| crate::lang::tf("작업 폴더를 만들지 못했어요: {e}", &[("e", &e)]))?;
    }
    Ok(permit_args(p, Some(dir)))
}

/// 제 그림 도구로 그리는 AI(ChatGPT·Gemini)의 인자 — 그림 한 장에 쓰는 것만 엶.
/// 만든 그림은 AI 프로그램이 제 그림 폴더에 두고 앱이 거기서 찾아 옴
pub fn draw_args(p: Provider, bin: &Path, dir: &Path) -> Result<Vec<String>, String> {
    if p == Provider::Codex { codex_draw_args(bin, dir) } else { look_args(p, dir) }
}

/// Codex 는 그림 도구만 여는 인자가 따로 없어 나머지 기능과 붙여 둔 도구 서버를 이름으로 끔.
/// 모르는 이름을 끄라고 하면 켜지지 않으므로, 깔린 판에 있는 이름과 붙어 있는 서버를 먼저 물음
fn codex_draw_args(bin: &Path, dir: &Path) -> Result<Vec<String>, String> {
    const OFF: [&str; 13] =
        ["shell_tool", "unified_exec", "apps", "plugins", "multi_agent", "multi_agent_v2", "view_image", "js_repl", "code_mode", "code_mode_only", "browser_use", "computer_use", "tool_suggest"];
    // 목록 한 줄: 이름 · 단계(stable, under development …) · 켜져 있나. 그 사람이 켜 둔 시험 단계 기능은 그림에 쓰지 않으니 끔
    let off = |l: &str| {
        let name = l.split_whitespace().next()?;
        let trial = l.trim_end().ends_with("true") && (l.contains("under development") || l.contains("experimental")) && !name.contains("image");
        ((OFF.contains(&name) || trial) && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')).then(|| ["--disable".to_owned(), name.to_owned()])
    };
    let ask = |args: Vec<String>| {
        let mut c = command(bin);
        c.args(args).current_dir(dir);
        capture(c, Duration::from_secs(60)).filter(|(ok, ..)| *ok).map(|(_, out, _)| out)
    };
    let unsure = || crate::lang::tf("{who} 에 붙은 도구를 확인하지 못했어요 — 다시 해 보세요", &[("who", &"ChatGPT")]);
    // 그림 도구는 기능 목록보다 나중에 생김 — 목록을 못 보면 그림도 못 그리는 판이거나 잠깐 답이 없는 것
    let known = ask(words(&["features", "list"])).ok_or_else(unsure)?;
    let mut off: Vec<String> = known.lines().filter_map(off).flatten().collect();
    let list = ask([off.clone(), words(&["mcp", "list", "--json"])].concat()).and_then(|o| o.match_indices('[').find_map(|(i, _)| serde_json::from_str::<Vec<Value>>(o[i..].trim()).ok()));
    // 목록 앞에 알림 줄이 붙어 올 수 있음. 이름에 점·띄어쓰기·한글이 든 서버도 있어 따옴표로 감쌈. 나눠 적으면 뒤엣것이 앞엣것을 덮으므로 한 묶음으로
    let servers: Vec<String> = list.ok_or_else(unsure)?.iter().filter(|s| s["enabled"] != false).filter_map(|s| s["name"].as_str()).map(|n| format!("{}={{enabled=false}}", json!(n))).collect();
    if !servers.is_empty() {
        off.extend(["-c".to_owned(), format!("mcp_servers={{{}}}", servers.join(","))]);
    }
    Ok([permit_args(Provider::Codex, Some(dir)), off].concat())
}

/// 붙여 둔 도구 서버(server — server_id 모양)의 정한 도구(tools)만 여는 인자. 나머지는 AI 에게 보이지도 않음.
/// Claude 의 --allowedTools 는 값이 여럿이라 이 인자 뒤에 다른 말을 붙이지 말 것(부탁 글은 표준 입력으로)
pub fn only_args(p: Provider, dir: &Path, server: &str, tools: &[&str]) -> Result<Vec<String>, String> {
    let all: Vec<String> = tools.iter().map(|t| tool_prefix(p, server) + t).collect();
    if p == Provider::Claude {
        let mut a = claude_agent(&all);
        a.extend(["--allowedTools".into(), all.join(",")]);
        return Ok(a);
    }
    write_rules(dir, &opencode_only(&all))?;
    Ok(permit_args(p, Some(dir)))
}

/// 어떤 도구가 있는지 보고 고르게만 하는 인자 — 그 서버(None 이면 붙여 둔 서버 모두)의 도구가 보이되 부르면 거절됨
pub fn peek_args(p: Provider, dir: &Path, server: Option<&str>) -> Result<Vec<String>, String> {
    if p == Provider::Claude {
        return Ok(match server {
            Some(s) => claude_agent(&[tool_prefix(p, s) + "*"]),
            None => words(&["--permission-mode", "dontAsk", "--tools", "ToolSearch"]),
        });
    }
    // ask 는 물을 사람이 없는 실행(--auto 없이)에서 거절이 됨. OpenCode 가 본디 가진 도구는 그림 도구(OPENCODE_DRAW)만 보임
    let one = server.map(|s| tool_prefix(p, s) + "*");
    let rules = match &one {
        Some(all) => opencode_rules([(all.as_str(), json!("ask"))]),
        None => opencode_rules([("*_*", json!("ask")), ("automation_*", json!("deny")), ("generate_video", json!("deny")), ("opencode_*", json!("deny"))]),
    };
    write_rules(dir, &rules)?;
    Ok(words(&["--agent", ONLY]))
}

/// OpenCode 가 본디 가진 그림 도구 — 그림 모델이 있는 곳에 로그인해 두었으면 붙인 도구 서버 없이도 있음
pub const OPENCODE_DRAW: &str = "generate_image";

/// OpenCode 가 본디 가진 그림 도구로 그리는 인자 — 그 도구와, 그 도구가 참고 그림(refs, dir 안의 파일 이름)을 읽는 것만 엶.
/// 저장할 자리는 OpenCode 가 정함
pub fn own_draw_args(dir: &Path, refs: &[String]) -> Result<Vec<String>, String> {
    let read: serde_json::Map<String, Value> = std::iter::once(("*".to_owned(), json!("deny"))).chain(refs.iter().map(|r| (r.clone(), json!("allow")))).collect();
    write_rules(dir, &opencode_rules([(OPENCODE_DRAW, json!("allow")), ("read", Value::Object(read))]))?;
    Ok(permit_args(Provider::OpenCode, Some(dir)))
}

/// Claude: 이 도구들만 가진 전용 에이전트로
fn claude_agent(tools: &[String]) -> Vec<String> {
    let agents = json!({ ONLY: { "description": "One job for iconpet", "prompt": "Do the one job you are given with only the tools you have.", "tools": tools } });
    let mut a = words(&["--permission-mode", "dontAsk", "--tools", "", "--agent", ONLY, "--agents"]);
    a.push(agents.to_string());
    a
}

fn write_rules(dir: &Path, rules: &Value) -> Result<(), String> {
    std::fs::write(dir.join(OPENCODE_FILE), rules.to_string()).map_err(|e| crate::lang::tf("작업 폴더를 만들지 못했어요: {e}", &[("e", &e)]))
}

fn claude_args(t: &Task) -> Vec<String> {
    let mut a: Vec<String> = words(&["-p", "--output-format", "stream-json", "--verbose", "--include-partial-messages"]);
    a.extend(permit_args(t.provider, t.look.then_some(&t.cwd)));
    if !t.system.is_empty() {
        // 글이 길어도(기억) 명령줄 길이에 걸리지 않게 파일로 — 펫 폴더의 system.md
        let file = t.add_dirs.first().map(|d| d.join("system.md"));
        match file.filter(|f| std::fs::write(f, &t.system).is_ok()) {
            Some(f) => a.extend(["--append-system-prompt-file".into(), f.to_string_lossy().into_owned()]),
            None => a.extend(["--append-system-prompt".into(), t.system.clone()]),
        }
    }
    if let Some(m) = &t.model {
        a.extend(["--model".into(), m.clone()]);
    }
    if let Some(e) = &t.effort {
        a.extend(["--effort".into(), e.clone()]);
    }
    for d in &t.add_dirs {
        a.extend(["--add-dir".into(), d.to_string_lossy().into_owned()]);
    }
    if let Some((exe, args)) = &t.mcp {
        // 펫 폴더의 mcp.json(명령줄에 JSON 을 그대로 넣으면 윈도우 .cmd 를 거칠 때 따옴표가 깨짐)
        let cfg = json!({ "mcpServers": { crate::bridge::SERVER: {
            "type": "stdio", "command": exe.to_string_lossy(), "args": args,
            "timeout": crate::bridge::TOOL_TIMEOUT_SECS * 1000,
        } } });
        let file = t.add_dirs.first().map(|d| d.join("mcp.json"));
        match file.filter(|f| std::fs::write(f, cfg.to_string()).is_ok()) {
            Some(f) => a.extend(["--mcp-config".into(), f.to_string_lossy().into_owned()]),
            None => a.extend(["--mcp-config".into(), cfg.to_string()]),
        }
    }
    if let Some(s) = &t.session {
        a.extend(["--resume".into(), s.clone()]);
    }
    a
}

fn codex_args(t: &Task) -> Vec<String> {
    let mut a: Vec<String> = words(&["exec", "--json", "--skip-git-repo-check", "--color", "never"]);
    a.extend(permit_args(t.provider, t.look.then_some(&t.cwd)));
    a.extend(["-C".into(), t.cwd.to_string_lossy().into_owned()]);
    if let Some(m) = &t.model {
        a.extend(["-m".into(), m.clone()]);
    }
    if let Some(e) = &t.effort {
        a.extend(["-c".into(), format!("model_reasoning_effort={}", toml_str(e))]);
    }
    if !t.system.is_empty() {
        a.extend(["-c".into(), format!("developer_instructions={}", toml_str(&t.system))]);
    }
    if let Some((exe, args)) = &t.mcp {
        let k = format!("mcp_servers.{}", crate::bridge::SERVER);
        let list: Vec<String> = args.iter().map(|x| toml_str(x)).collect();
        a.extend([
            "-c".into(),
            format!("{k}.command={}", toml_str(&exe.to_string_lossy())),
            "-c".into(),
            format!("{k}.args=[{}]", list.join(",")),
            "-c".into(),
            format!("{k}.tool_timeout_sec={}", crate::bridge::TOOL_TIMEOUT_SECS),
            "-c".into(),
            format!("{k}.startup_timeout_sec=20"),
        ]);
    }
    if let Some(s) = &t.session {
        a.extend(["resume".into(), s.clone()]);
    }
    // 말은 표준 입력으로(윈도우 .cmd 를 거쳐도 글자가 깨지거나 잘리지 않게)
    a.push("-".into());
    a
}

/// 첫 말 앞에 붙이는 펫 안내 — 지시를 따로 받는 옵션이 없는 프로그램(agy·opencode)용. Orca 와 같은 방식:
/// 대화를 새로 열 때(이어 말하기 번호가 없을 때)만 붙이고, 이어 가는 말에는 이미 그 대화에 들어 있음.
fn with_guide(t: &Task) -> String {
    if t.session.is_some() || t.system.trim().is_empty() {
        return t.prompt.clone();
    }
    format!(
        "[{app} 안내 — 이 대화는 바탕화면 펫 \"{name}\"의 대화야. 아래대로 답해 줘]\n{sys}\n- 작업 폴더: \"{cwd}\" — 파일은 여기서 만들고 다뤄(이름에 빈칸이 있으면 명령에서 따옴표로 감싸).\n\n---\n{prompt}",
        app = crate::config::DISPLAY_NAME,
        name = t.name,
        sys = t.system.trim(),
        cwd = t.cwd.display(),
        prompt = t.prompt
    )
}

/// Gemini(`agy`): 말은 표준 입력으로 한 줄 JSON(`--input-format stream-json`, `-p=` 는 빈 인자) — 펫 안내·기억이 길어도
/// 명령줄 길이 한도(윈도우 32K·.cmd 는 더 짧음)에 걸리지 않게. 입력을 닫으면 그 한 차례로 끝남.
/// 승인 창이 뜨지 않게 `--dangerously-skip-permissions`(그 사람의 settings.json 은 건드리지 않음).
fn agy_args(t: &Task) -> Vec<String> {
    let mut a = permit_args(t.provider, t.look.then_some(&t.cwd));
    a.extend(words(&["--input-format", "stream-json", "--output-format", "stream-json"]));
    if let Some(m) = &t.model {
        a.extend(["--model".into(), m.clone()]);
    }
    for d in &t.add_dirs {
        a.extend(["--add-dir".into(), d.to_string_lossy().into_owned()]);
    }
    if let Some(s) = &t.session {
        a.extend(["--conversation".into(), s.clone()]);
    }
    a.push("-p=".into());
    a
}

/// agy 표준 입력 한 줄: {"event":"user","message":{"role":"user","content":[{"type":"text","text":…}]}}
fn agy_input(t: &Task) -> String {
    let line = json!({ "event": "user", "message": { "role": "user", "content": [{ "type": "text", "text": with_guide(t) }] } });
    format!("{line}\n")
}

/// OpenCode: 말은 표준 입력으로(`opencode run` 은 인자가 없으면 표준 입력을 읽음). `--auto` = 거부로 적히지 않은 허락은 자동으로
/// (그 사람의 opencode.json 은 건드리지 않음). 모델은 `공급자/모델`.
fn opencode_args(t: &Task) -> Vec<String> {
    let mut a = words(&["run", "--format", "json"]);
    a.extend(permit_args(t.provider, t.look.then_some(&t.cwd)));
    if let Some(m) = &t.model {
        a.extend(["--model".into(), m.clone()]);
    }
    if let Some(s) = &t.session {
        a.extend(["--session".into(), s.clone()]);
    }
    a
}

/// TOML 기본 문자열("…") — Codex `-c` 값은 TOML 로 읽힘
fn toml_str(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => {}
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 0x20 || c == '\u{7f}' => o.push_str(&format!("\\u{:04X}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// 일을 시작한다. send 는 다른 실에서 불린다(이벤트 루프로 넘기기).
pub fn start(t: Task, send: impl Fn(Event) + Send + Sync + 'static) -> Result<Job, String> {
    if !is_connected(t.provider) {
        return Err(crate::lang::tf("{ai} 는 아직 연결 안 됐어요 — 앱의 [AI 연결]에서 [연결]을 눌러 주세요", &[("ai", &t.provider.label())]));
    }
    let program = find(t.provider).ok_or_else(|| crate::lang::tf("{ai} 가 이 컴퓨터에 없어요", &[("ai", &t.provider.program())]))?;
    std::fs::create_dir_all(&t.cwd).map_err(|e| crate::lang::tf("작업 폴더를 만들지 못했어요: {e}", &[("e", &e)]))?;
    if t.look {
        look_args(t.provider, &t.cwd)?;
    }
    if t.provider == Provider::Orca {
        return start_orca(program, t, send);
    }
    let claude = t.provider == Provider::Claude;
    let key = t.add_dirs.first().map(|d| d.to_string_lossy().into_owned()).unwrap_or_else(|| t.name.clone());
    let sig = warm_sig(&program, &t);
    // Claude: 이 펫이 방금 쓴 프로그램이 같은 설정·같은 대화로 켜져 있으면 그대로(켜는 2초쯤을 건너뜀)
    let reused = if claude { take_warm(&key, &sig, t.session.as_deref()) } else { None };
    let fresh = reused.is_none();
    let mut proc = match reused {
        Some(p) => p,
        None => {
            let mut args = match t.provider {
                Provider::Claude => claude_args(&t),
                Provider::Gemini => agy_args(&t),
                Provider::OpenCode => opencode_args(&t),
                _ => codex_args(&t),
            };
            if claude {
                // 말을 줄(JSON)로 넣고 입구를 열어 둠 — 한 번 켠 프로그램에 다음 말도 넣음(잼: 첫 글자 3.7~4.7초 → 2.1~2.4초, 다시 쓰면 0.8~1.0초)
                args.splice(1..1, ["--input-format".to_owned(), "stream-json".to_owned()]);
            }
            Proc::spawn(&program, &args, &t.cwd, sig)?
        }
    };
    let pid = proc.pid;
    if let Ok(mut e) = proc.err_tail.lock() {
        e.clear(); // 앞 차례 오류 글은 이번 까닭이 아님
    }
    log(format!(
        "일 시작: {} (pid {pid}{}, 말 {}자, 이어 말하기 {}, 모델 {})",
        t.provider.id(),
        if fresh { "" } else { " · 켜 둔 것 다시 씀" },
        t.prompt.chars().count(),
        if t.session.is_some() { "예" } else { "아니오" },
        t.model.as_deref().unwrap_or("기본")
    ));
    // 말 넣기: Claude 는 한 줄(입구는 열어 둠), 그 밖은 글 전부를 넣고 입구를 닫음
    let line = if claude {
        let mut l = json!({ "type": "user", "message": { "role": "user", "content": [{ "type": "text", "text": t.prompt }] } }).to_string();
        l.push('\n');
        l
    } else {
        // 그 밖은 표준 입력으로 한 번에(Codex·OpenCode 는 글 그대로, agy 는 한 줄 JSON) 넣고 입구를 닫음
        match t.provider {
            Provider::OpenCode => with_guide(&t),
            Provider::Gemini => agy_input(&t),
            _ => t.prompt.clone(),
        }
    };
    match proc.stdin.as_mut() {
        Some(w) if line.len() < 32_000 => w.write_all(line.as_bytes()).and_then(|()| w.flush()).map_err(|e| crate::lang::tf("말을 넣지 못했어요: {e}", &[("e", &e)]))?,
        Some(_) => {
            // 긴 말: 프로그램이 읽는 동안 막히지 않게 따로 실에서(그동안 입구는 그 실이 쥠 — Claude 는 다 넣은 뒤 돌려받음)
            let mut w = proc.stdin.take().ok_or(crate::lang::t("입구가 없어요"))?;
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let _ = w.write_all(line.as_bytes()).and_then(|()| w.flush());
                let _ = tx.send(w);
            });
            if claude {
                proc.stdin_back = Some(rx);
            }
        }
        None => return Err(crate::lang::t("입구가 없어요").into()),
    }
    if !claude {
        proc.stdin = None; // 다 넣었음을 알림
    }
    let stopped = Arc::new(AtomicBool::new(false));
    let (provider, flag) = (t.provider, stopped.clone());
    let send: Arc<dyn Fn(Event) + Send + Sync> = Arc::new(send);
    let ended = Arc::new(AtomicBool::new(false));
    let (fallback, end_flag) = (send.clone(), ended.clone());
    std::thread::spawn(move || {
        let started = Instant::now();
        let mut parser = Parser::new(provider);
        let mut out = Vec::new();
        let mut got_result = false;
        while let Ok(v) = proc.rx.recv() {
            let result = claude && v.get("type").and_then(Value::as_str) == Some("result");
            parser.feed(&v, &mut out);
            for e in out.drain(..) {
                if let Event::Session { id } = &e {
                    proc.session = Some(id.clone());
                }
                send(e);
            }
            if result {
                got_result = true;
                break; // 이 차례 끝 — 프로그램은 켜 둠
            }
        }
        let stopped = flag.load(Ordering::SeqCst);
        let code = if got_result && !stopped { None } else { proc.child.wait().ok().and_then(|s| s.code()) };
        let tail = proc.err_tail.lock().map(|t| t.clone()).unwrap_or_default();
        let done = parser.finish(code, stopped, &tail);
        if let Event::Done { ok, error, .. } = &done {
            log(format!(
                "일 끝: {} {} ({:.1}초, 끝 코드 {code:?}){}",
                provider.id(),
                if stopped { "멈춤" } else if *ok { "됨" } else { "안 됨" },
                started.elapsed().as_secs_f64(),
                error.as_deref().map(|e| format!(" — {}", clip(e, 200))).unwrap_or_default()
            ));
        }
        let keep = got_result && !stopped && matches!(done, Event::Done { ok: true, .. });
        if !end_flag.swap(true, Ordering::SeqCst) {
            send(done);
        }
        if keep {
            put_warm(key, proc);
        } else if got_result {
            proc.close();
        }
    });
    Ok(Job { pid: Some(pid), stopped, ended, fallback: Some(fallback) })
}

// ---------- 켜 둔 Claude 다시 쓰기 ----------
// 미리 켜 두는 까닭: 첫 글자까지 3.7~4.7초 중 2.7초쯤이 Claude Code 를 켜는 시간(그 사람 MCP·플러그인 읽기).
// 말을 JSON 줄로 넣는 방식(--input-format stream-json)은 켜는 동안 준비를 함께 해 2.1~2.4초, 켠 프로그램에 다음 말을 넣으면 0.8~1.0초.
// 펫마다 하나만, 설정(모델·노력·지시·기억·도구·폴더)과 대화가 같을 때만 다시 씀. 5분 쉬면 끄고(자원 최소), 앱을 끌 때 모두 끔.

/// 이만큼 쉬면 켜 둔 프로그램을 끔
const WARM_IDLE: Duration = Duration::from_secs(300);
/// 켜 둘 수 있는 수(펫 수가 많아도 메모리를 너무 쓰지 않게 — 가장 오래 쉰 것부터 끔)
const WARM_MAX: usize = 3;

struct Proc {
    child: std::process::Child,
    pid: u32,
    stdin: Option<std::process::ChildStdin>,
    /// 긴 말을 넣는 실이 다 넣으면 입구를 돌려줌
    stdin_back: Option<std::sync::mpsc::Receiver<std::process::ChildStdin>>,
    rx: std::sync::mpsc::Receiver<Value>,
    err_tail: Arc<std::sync::Mutex<String>>,
    sig: String,
    session: Option<String>,
    idle_since: Instant,
}

impl Proc {
    fn spawn(program: &Path, args: &[String], cwd: &Path, sig: String) -> Result<Proc, String> {
        let mut c = command(program);
        c.args(args).current_dir(cwd).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut child = c.spawn().map_err(|e| crate::lang::tf("실행하지 못했어요: {e}", &[("e", &e)]))?;
        let pid = child.id();
        // 오류 출력 끝부분만 모아 둠(실패했을 때 까닭으로)
        let err_tail = Arc::new(std::sync::Mutex::new(String::new()));
        if let Some(stderr) = child.stderr.take() {
            let tail = err_tail.clone();
            std::thread::spawn(move || {
                for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                    if let Ok(mut t) = tail.lock() {
                        t.push_str(&line);
                        t.push('\n');
                        if t.len() > 4000 {
                            let cut = t.len() - 3000;
                            let cut = (cut..t.len()).find(|&i| t.is_char_boundary(i)).unwrap_or(0);
                            t.drain(..cut);
                        }
                    }
                }
            });
        }
        let stdout = child.stdout.take().ok_or(crate::lang::t("출력을 받지 못했어요"))?;
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                let line = line.trim();
                if !line.starts_with('{') {
                    continue;
                }
                let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
                if tx.send(v).is_err() {
                    break;
                }
            }
        });
        let stdin = child.stdin.take();
        Ok(Proc { child, pid, stdin, stdin_back: None, rx, err_tail, sig, session: None, idle_since: Instant::now() })
    }

    /// 끔 — 입구를 닫아 스스로 끝나게 하고, 남으면 무리째
    fn close(mut self) {
        self.stdin = None;
        let pid = self.pid;
        std::thread::spawn(move || {
            for _ in 0..20 {
                if matches!(self.child.try_wait(), Ok(Some(_))) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            platform::kill_tree(pid);
            let _ = self.child.wait();
        });
    }
}

static WARM: std::sync::Mutex<Vec<(String, Proc)>> = std::sync::Mutex::new(Vec::new());

fn warm_lock() -> std::sync::MutexGuard<'static, Vec<(String, Proc)>> {
    WARM.lock().unwrap_or_else(|e| e.into_inner())
}

/// 다시 쓸 수 있는지 가르는 값 — 넘기는 설정이 하나라도 다르면 새로 켬(이어 말하기 번호는 따로 비교)
fn warm_sig(program: &Path, t: &Task) -> String {
    format!(
        "{}\u{1}{}\u{1}{:?}\u{1}{:?}\u{1}{}\u{1}{:?}\u{1}{:?}\u{1}{}",
        program.display(),
        t.cwd.display(),
        t.model,
        t.effort,
        t.system,
        t.add_dirs,
        t.mcp,
        t.look
    )
}

/// 그 펫의 켜 둔 프로그램을 꺼냄(맞지 않으면 끄고 None)
fn take_warm(key: &str, sig: &str, session: Option<&str>) -> Option<Proc> {
    let mut g = warm_lock();
    let i = g.iter().position(|(k, _)| k == key)?;
    let (_, mut p) = g.remove(i);
    drop(g);
    // 긴 말을 넣던 실이 아직 입구를 쥐고 있으면 돌려받음
    if p.stdin.is_none() {
        if let Some(rx) = p.stdin_back.take() {
            p.stdin = rx.recv_timeout(Duration::from_secs(5)).ok();
        }
    }
    let alive = matches!(p.child.try_wait(), Ok(None));
    if alive && p.stdin.is_some() && p.sig == sig && session.is_some() && p.session.as_deref() == session {
        // 쉬는 동안 남은 줄(있을 리 없지만)은 버림
        while p.rx.try_recv().is_ok() {}
        return Some(p);
    }
    p.close();
    None
}

/// 차례를 마친 프로그램을 켜 둠(5분 쉬면 끔)
fn put_warm(key: String, mut p: Proc) {
    p.idle_since = Instant::now();
    let since = p.idle_since;
    let mut g = warm_lock();
    if let Some(i) = g.iter().position(|(k, _)| *k == key) {
        let (_, old) = g.remove(i);
        old.close();
    }
    g.push((key.clone(), p));
    while g.len() > WARM_MAX {
        let i = g.iter().enumerate().min_by_key(|(_, (_, p))| p.idle_since).map(|(i, _)| i).unwrap_or(0);
        let (_, old) = g.remove(i);
        old.close();
    }
    drop(g);
    std::thread::spawn(move || {
        std::thread::sleep(WARM_IDLE);
        let mut g = warm_lock();
        if let Some(i) = g.iter().position(|(k, p)| *k == key && p.idle_since == since) {
            let (_, p) = g.remove(i);
            drop(g);
            log("켜 둔 Claude 를 끔(5분 쉼)");
            p.close();
        }
    });
}

/// 앱을 끌 때 — 켜 둔 프로그램을 모두 끔
pub fn shutdown_warm() {
    let all: Vec<(String, Proc)> = std::mem::take(&mut *warm_lock());
    for (_, mut p) in all {
        p.stdin = None;
        platform::kill_tree(p.pid);
        let _ = p.child.try_wait();
    }
}

/// 그 펫의 켜 둔 프로그램을 끔(새 대화·펫 보내기·설정 바꿈)
pub fn drop_warm(pet_dir: &Path) {
    let key = pet_dir.to_string_lossy().into_owned();
    let mut g = warm_lock();
    if let Some(i) = g.iter().position(|(k, _)| *k == key) {
        let (_, p) = g.remove(i);
        drop(g);
        p.close();
    }
}

// ---------- Orca ----------
// 맥(Orca 1.4.302)에서 확인: launch → result.outcome{kind:"structured", sessionId}, send → result.receipt.requestId,
// wait → result.status(done·timed_out·shared·unproven·fenced·refused)·outcome(success…),
// read → result.entries[{kind:"message",role,text}|{kind:"tool",name,state}|{kind:"error",text}]·state(working·done).
// 실패하면 {ok:false, error:{code,message}}. orca 명령 한 번에 0.2초쯤 — 일하는 동안 4초씩 기다리며 새 줄만 읽음.

/// 저장해 두는 이어 말하기 번호: "<에이전트>|orca_session_id:<id>"(에이전트를 바꾸면 새 대화)
fn orca_session(s: &str) -> Option<(&str, &str)> {
    let (agent, sid) = s.split_once('|')?;
    (!agent.is_empty() && sid.starts_with("orca_session_id:")).then_some((agent, sid))
}

fn start_orca(program: PathBuf, t: Task, send: impl Fn(Event) + Send + Sync + 'static) -> Result<Job, String> {
    let stopped = Arc::new(AtomicBool::new(false));
    let flag = stopped.clone();
    log(format!(
        "일 시작: orca (말 {}자, 이어 말하기 {}, 에이전트 {})",
        t.prompt.chars().count(),
        if t.session.is_some() { "예" } else { "아니오" },
        t.model.as_deref().unwrap_or("기본")
    ));
    std::thread::spawn(move || {
        let started = Instant::now();
        let done = orca_turn(&program, &t, &flag, &send);
        if let Event::Done { ok, stopped, error } = &done {
            log(format!(
                "일 끝: orca {} ({:.1}초){}",
                if *stopped { "멈춤" } else if *ok { "됨" } else { "안 됨" },
                started.elapsed().as_secs_f64(),
                error.as_deref().map(|e| format!(" — {}", clip(e, 200))).unwrap_or_default()
            ));
        }
        send(done);
    });
    Ok(Job { pid: None, stopped, ended: Arc::new(AtomicBool::new(false)), fallback: None })
}

/// orca 명령 하나(--json) → result. 실패면 그 까닭(Orca 가 준 말)
fn orca_call(program: &Path, cwd: &Path, args: &[&str], secs: u64) -> Result<Value, String> {
    let mut c = command(program);
    c.args(args).current_dir(cwd);
    let (_, out, err) = capture(c, Duration::from_secs(secs)).ok_or_else(|| crate::lang::tf("Orca 가 답하지 않아요(orca {cmd})", &[("cmd", args.first().unwrap_or(&""))]))?;
    let v: Value = out.find('{').and_then(|i| serde_json::from_str(out[i..].trim()).ok()).ok_or_else(|| {
        let e = format!("{out}\n{err}");
        crate::lang::tf("Orca 답을 읽지 못했어요: {text}", &[("text", &clip(e.trim(), 200))])
    })?;
    if v.get("ok").and_then(Value::as_bool) == Some(true) {
        Ok(v.get("result").cloned().unwrap_or(Value::Null))
    } else {
        let code = v.pointer("/error/code").and_then(Value::as_str).unwrap_or("");
        let msg = v.pointer("/error/message").and_then(Value::as_str).unwrap_or(crate::lang::t("알 수 없는 까닭"));
        Err(format!("Orca: {msg}{}", if code.is_empty() { String::new() } else { format!(" ({code})") }))
    }
}

fn orca_turn(program: &Path, t: &Task, flag: &AtomicBool, send: &(impl Fn(Event) + Send + Sync)) -> Event {
    let fail = |e: String| Event::Done { ok: false, stopped: false, error: Some(e) };
    let run = |args: &[&str], secs: u64| orca_call(program, &t.cwd, args, secs);
    // 1) Orca 앱이 꺼져 있으면 켬
    // status --json: result.runtime.reachable(글로 볼 땐 runtimeReachable)
    let up = run(&["status", "--json"], 20).ok().and_then(|v| v.pointer("/runtime/reachable").or(v.get("runtimeReachable")).and_then(Value::as_bool)) == Some(true);
    if !up {
        send(Event::Notice { text: crate::lang::t("Orca 를 켜는 중이에요").into(), reset_at: None });
        if let Err(e) = run(&["open", "--json"], 120) {
            return fail(crate::lang::tf("Orca 를 켜지 못했어요 — {e}", &[("e", &e)]));
        }
    }
    // 2) 에이전트: 펫이 고른 것, 없으면 Orca 기본
    let agent = match t.model.clone() {
        Some(a) => a,
        None => run(&["agent", "installed", "--json"], 30)
            .ok()
            .and_then(|v| orca_agents(&json!({ "result": v }).to_string()))
            .map(|l| l.current)
            .filter(|c| !c.is_empty())
            .unwrap_or_else(|| "claude".into()),
    };
    let launch = || -> Result<String, String> {
        let v = run(&["agent", "launch", "--agent", &agent, "--surface", "chat", "--json"], 120)?;
        let o = v.get("outcome").cloned().unwrap_or(Value::Null);
        let sid = o.get("sessionId").and_then(Value::as_str).filter(|_| o.get("kind").and_then(Value::as_str) == Some("structured"));
        let Some(sid) = sid else {
            let why = v.pointer("/receipt/detail").and_then(Value::as_str).unwrap_or("");
            return Err(crate::lang::tf("Orca 가 {agent} 를 대화(chat)로 열지 못했어요 {why}", &[("agent", &agent), ("why", &why)]).trim().to_owned());
        };
        let name = format!("{} · {}", t.name, crate::config::DISPLAY_NAME);
        let _ = run(&["chat", "rename", "--session", sid, "--name", &name, "--json"], 20);
        let full = format!("orca_session_id:{sid}");
        send(Event::Session { id: format!("{agent}|{full}") });
        Ok(full)
    };
    // 3) 대화: 같은 에이전트로 연 대화가 있으면 거기, 없으면 새로
    let (mut sid, mut fresh) = match t.session.as_deref().and_then(orca_session) {
        Some((a, s)) if a == agent => (s.to_owned(), false),
        _ => match launch() {
            Ok(s) => (s, true),
            Err(e) => return fail(e),
        },
    };
    let text = |fresh: bool| {
        let body = if fresh && !t.system.is_empty() {
            format!(
                "[{app} 안내 — 이 대화는 바탕화면 펫 \"{name}\"의 대화야. 아래대로 답해 줘]\n{sys}\n- 작업 폴더: \"{cwd}\" — 파일은 여기서 만들고 다뤄(이름에 빈칸이 있으면 명령에서 따옴표로 감싸).\n\n---\n{prompt}",
                app = crate::config::DISPLAY_NAME,
                name = t.name,
                sys = t.system.trim(),
                cwd = t.cwd.display(),
                prompt = t.prompt
            )
        } else {
            t.prompt.clone()
        };
        // 윈도우 orca.cmd 는 줄바꿈이 든 인자를 못 넘김
        if cfg!(windows) { body.replace("\r\n", " ").replace('\n', " ") } else { body }
    };
    let post = |sid: &str, body: &str| -> Result<String, String> {
        let v = run(&["agent", "send", sid, body, "--json"], 60)?;
        v.pointer("/receipt/requestId").and_then(Value::as_str).map(str::to_owned).ok_or_else(|| crate::lang::t("Orca 가 말을 받지 않았어요").to_owned())
    };
    let mut body = text(fresh);
    let req = match post(&sid, &body) {
        Ok(r) => r,
        // 그 대화가 닫혔거나 없어졌으면 새 대화로 한 번 더
        Err(_) if !fresh => match launch() {
            Ok(s) => {
                sid = s;
                fresh = true;
                body = text(fresh);
                match post(&sid, &body) {
                    Ok(r) => r,
                    Err(e) => return fail(e),
                }
            }
            Err(e) => return fail(e),
        },
        Err(e) => return fail(e),
    };
    let _ = fresh;
    // 4) 끝날 때까지 4초씩 기다리며 새 줄만 읽어 보냄
    let mut cur = OrcaCursor { sent: body.trim().to_owned(), ..Default::default() };
    let read = |cur: &mut OrcaCursor, working: bool| {
        if let Ok(v) = run(&["agent", "read", &sid, "--limit", "100", "--json"], 30) {
            let entries = v.get("entries").and_then(Value::as_array).cloned().unwrap_or_default();
            let mut out = Vec::new();
            orca_feed(cur, &entries, working, &mut out);
            for e in out {
                send(e);
            }
        }
    };
    loop {
        if flag.load(Ordering::SeqCst) {
            send(Event::Notice { text: crate::lang::t("기다리기를 멈췄어요. Orca 에서는 하던 일이 끝까지 이어질 수 있어요(Orca 창에서 멈출 수 있어요)").into(), reset_at: None });
            return Event::Done { ok: false, stopped: true, error: None };
        }
        let w = run(&["agent", "wait", &req, "--timeout", "4", "--json"], 40);
        let status = w.as_ref().ok().and_then(|v| v.get("status").and_then(Value::as_str)).unwrap_or("").to_owned();
        if status == "timed_out" || (w.is_err() && !flag.load(Ordering::SeqCst)) && cur.reads < 3 {
            if w.is_err() {
                cur.reads += 1;
            }
            read(&mut cur, true);
            continue;
        }
        read(&mut cur, false);
        let outcome = w.as_ref().ok().and_then(|v| v.get("outcome").and_then(Value::as_str)).unwrap_or("").to_owned();
        return match status.as_str() {
            "done" if outcome == "success" => Event::Done { ok: true, stopped: false, error: None },
            "shared" | "unproven" => Event::Done { ok: cur.wrote_text, stopped: false, error: (!cur.wrote_text).then(|| crate::lang::t("Orca 에서 답을 찾지 못했어요").into()) },
            "done" => fail(crate::lang::tf("Orca 에서 일이 끝나지 못했어요({outcome})", &[("outcome", &outcome)])),
            "fenced" => fail(crate::lang::t("Orca 에서 이 대화가 바뀌었어요. 다시 말해 주면 이어 가요").into()),
            "refused" => fail(crate::lang::t("Orca 에이전트가 말을 받지 않았어요").into()),
            _ => fail(w.err().unwrap_or_else(|| crate::lang::tf("Orca 가 알 수 없는 답을 줬어요({status})", &[("status", &status)]))),
        };
    }
}

/// 읽은 대화에서 이번 말 뒤에 생긴 것만 펫 말로
#[derive(Default)]
struct OrcaCursor {
    /// 보낸 말(이번 차례의 시작 표시)
    sent: String,
    /// 이번 말 뒤 다 보낸 줄 수
    done: usize,
    /// 아직 자라는 중인 마지막 답에서 이미 보낸 글자 수
    partial: usize,
    /// 다 보낸 마지막 줄의 표시(이번 말이 100줄 밖으로 밀렸을 때 이어 찾기)
    last_sig: Option<String>,
    wrote_text: bool,
    /// 기다리기가 실패한 횟수(Orca 가 잠깐 답이 없을 때)
    reads: u32,
}

fn orca_sig(e: &Value) -> String {
    let g = |k: &str| e.get(k).and_then(Value::as_str).unwrap_or("");
    format!("{}|{}|{}|{}", g("kind"), g("role"), g("name"), g("text"))
}

fn orca_feed(cur: &mut OrcaCursor, entries: &[Value], working: bool, out: &mut Vec<Event>) {
    let s = |e: &Value, k: &str| e.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
    let anchor = entries.iter().rposition(|e| s(e, "kind") == "message" && s(e, "role") == "user" && s(e, "text").trim() == cur.sent);
    let (post, skip) = match anchor {
        Some(a) => (&entries[a + 1..], cur.done),
        None => match cur.last_sig.as_ref().and_then(|sig| entries.iter().rposition(|e| &orca_sig(e) == sig)) {
            Some(j) => (&entries[j + 1..], 0),
            None => return,
        },
    };
    for (k, e) in post.iter().enumerate().skip(skip) {
        let last = k + 1 == post.len();
        match (s(e, "kind").as_str(), s(e, "role").as_str()) {
            ("message", "assistant") => {
                let text = s(e, "text");
                let new: String = text.chars().skip(cur.partial).collect();
                if !new.trim().is_empty() || (cur.partial > 0 && !new.is_empty()) {
                    if cur.partial == 0 && cur.wrote_text {
                        out.push(Event::Text { text: "\n\n".into() });
                    }
                    out.push(Event::Text { text: new });
                    cur.wrote_text = true;
                }
                if last && working {
                    cur.partial = text.chars().count();
                    return; // 아직 자랄 수 있음 — 다 보낸 줄로 세지 않음
                }
                cur.partial = 0;
            }
            ("tool", _) => {
                let (label, detail) = claude_step(&s(e, "name"), &Value::Null);
                out.push(Event::Step { label, detail });
            }
            ("error", _) => out.push(Event::Notice { text: clip(&s(e, "text"), 300), reset_at: None }),
            _ => {}
        }
        if anchor.is_some() {
            cur.done = k + 1;
        }
        cur.last_sig = Some(orca_sig(e));
    }
}

// ---------- 모델 목록 ----------
// 구독 한도를 쓰지 않는 길로 그 프로그램에게 직접 물음(맥에서 확인):
//  Claude: `claude -p --input-format stream-json` 에 initialize 요청 한 줄 → models[](value·displayName·description). 계정 칸은 읽지 않음
//  Codex : `codex app-server` 에 initialize → model/list(숨김 빼고) + config/read(그 사람이 정해 둔 기본 모델)

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct ModelInfo {
    pub id: String,
    pub name: String,
    pub desc: String,
    /// 고를 수 있는 노력(생각 깊이) — 그 프로그램이 알려 준 것(없으면 못 고름)
    pub efforts: Vec<String>,
    /// 그 모델의 기본 노력(Codex 만 알려 줌)
    pub default_effort: String,
    /// 계정 기본 모델(Claude "default" · Codex isDefault·설정 모델)
    pub is_default: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct ModelList {
    pub models: Vec<ModelInfo>,
    /// 그 사람 설정의 기본 모델(알 때 — Codex config.model)
    pub current: String,
    /// 그 사람 설정의 기본 노력(알 때 — Codex config.model_reasoning_effort)
    pub current_effort: String,
}

impl ModelList {
    /// 그 모델(None = 계정 기본)이 고를 수 있는 노력. 모르면 None
    pub fn efforts_of(&self, model: Option<&str>) -> Option<&[String]> {
        let m = match model {
            Some(id) => self.models.iter().find(|m| m.id == id),
            None => self.models.iter().find(|m| m.is_default),
        }?;
        Some(&m.efforts)
    }
}

/// 받아 둔 모델 목록(data_dir/models.json) — 켤 때마다 AI 를 띄워 묻지 않게
pub fn cached_models() -> Vec<(Provider, ModelList)> {
    let path = crate::config::data_dir().join("models.json");
    let map: HashMap<String, ModelList> = std::fs::read_to_string(path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    map.into_iter().filter_map(|(k, v)| Some((Provider::from_id(&k)?, v))).filter(|(_, v)| !v.models.is_empty()).collect()
}

pub fn save_models<'a>(all: impl IntoIterator<Item = (&'a str, &'a ModelList)>) {
    let map: HashMap<&str, &ModelList> = all.into_iter().collect();
    if let Ok(s) = serde_json::to_string_pretty(&map) {
        crate::config::write_atomic(&crate::config::data_dir().join("models.json"), s.as_bytes());
    }
}

pub fn list_models(p: Provider) -> Result<ModelList, String> {
    let program = find(p).ok_or(crate::lang::t("프로그램이 없어요"))?;
    match p {
        Provider::Claude => claude_models(&program),
        Provider::Codex => codex_models(&program),
        Provider::Gemini => agy_models(&program),
        Provider::OpenCode => opencode_models(&program),
        Provider::Orca => {
            let mut c = command(&program);
            c.args(["agent", "installed", "--json"]);
            capture(c, Duration::from_secs(30)).and_then(|(_, out, _)| orca_agents(&out)).ok_or_else(|| crate::lang::t("Orca 에이전트 목록을 받지 못했어요(Orca 앱이 꺼져 있음)").to_owned())
        }
    }
}

/// 자식 프로그램과 줄 단위 JSON 으로 주고받음: send 를 보내고 done(받은 줄)이 참이 될 때까지 받은 줄들. 끝나면 바로 끔
fn converse(mut c: Command, send: &[String], timeout: Duration, mut done: impl FnMut(&Value) -> bool) -> Result<Vec<Value>, String> {
    c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).current_dir(crate::config::data_dir());
    let mut child = c.spawn().map_err(|e| crate::lang::tf("실행하지 못했어요: {e}", &[("e", &e)]))?;
    let pid = child.id();
    let mut stdin = child.stdin.take().ok_or(crate::lang::t("입력을 열지 못했어요"))?;
    let stdout = child.stdout.take().ok_or(crate::lang::t("출력을 받지 못했어요"))?;
    let (tx, rx) = std::sync::mpsc::channel::<Value>();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            let line = line.trim();
            if let Some(v) = line.starts_with('{').then(|| serde_json::from_str::<Value>(line).ok()).flatten() {
                if tx.send(v).is_err() {
                    break;
                }
            }
        }
    });
    for l in send {
        let _ = stdin.write_all(l.as_bytes());
        let _ = stdin.write_all(b"\n");
    }
    let _ = stdin.flush();
    let until = Instant::now() + timeout;
    let mut got = Vec::new();
    let mut finished = false;
    while let Some(left) = until.checked_duration_since(Instant::now()) {
        let Ok(v) = rx.recv_timeout(left) else { break };
        let d = done(&v);
        got.push(v);
        if d {
            finished = true;
            break;
        }
    }
    drop(stdin);
    platform::kill_tree(pid);
    let _ = child.kill();
    let _ = child.wait();
    if finished { Ok(got) } else { Err(crate::lang::t("답이 늦어요").into()) }
}

fn claude_models(program: &Path) -> Result<ModelList, String> {
    let mut c = command(program);
    c.args(["-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose", "--no-session-persistence"]);
    let req = r#"{"type":"control_request","request_id":"mypet-models","request":{"subtype":"initialize"}}"#.to_owned();
    let got = converse(c, &[req], Duration::from_secs(25), |v| v.get("type").and_then(Value::as_str) == Some("control_response"))?;
    got.last().and_then(parse_claude_models).ok_or_else(|| crate::lang::t("모델 목록이 없어요").into())
}

/// 글자 목록(["low","high"])
fn strs(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_owned).collect()).unwrap_or_default()
}

/// `agy models` — 줄마다 `id<TAB>이름`(앞에 "Fetching available models..." 같은 안내 줄이 있을 수 있음)
fn agy_models(program: &Path) -> Result<ModelList, String> {
    let mut c = command(program);
    c.arg("models");
    let (_, out, _) = capture(c, Duration::from_secs(30)).ok_or(crate::lang::t("모델 목록이 늦어요"))?;
    parse_agy_models(&out).ok_or_else(|| crate::lang::t("모델 목록이 없어요(로그인이 필요할 수 있어요)").into())
}

fn parse_agy_models(out: &str) -> Option<ModelList> {
    let models: Vec<ModelInfo> = out
        .lines()
        .filter_map(|l| {
            let (id, name) = l.trim().split_once('\t')?;
            let id = id.trim();
            (!id.is_empty() && !id.contains(char::is_whitespace)).then(|| ModelInfo { id: id.to_owned(), name: Some(name.trim()).filter(|n| !n.is_empty()).unwrap_or(id).to_owned(), ..Default::default() })
        })
        .collect();
    (!models.is_empty()).then_some(ModelList { models, ..Default::default() })
}

/// `opencode models` — 줄마다 `공급자/모델`(그 사람이 연결한 곳과 무료 모델)
fn opencode_models(program: &Path) -> Result<ModelList, String> {
    let mut c = command(program);
    c.arg("models");
    let (_, out, _) = capture(c, Duration::from_secs(30)).ok_or(crate::lang::t("모델 목록이 늦어요"))?;
    parse_opencode_models(&out).ok_or_else(|| crate::lang::t("모델 목록이 없어요").into())
}

fn parse_opencode_models(out: &str) -> Option<ModelList> {
    let models: Vec<ModelInfo> = out
        .lines()
        .map(str::trim)
        .filter(|l| l.contains('/') && !l.contains(char::is_whitespace))
        .map(|id| {
            let (provider, model) = id.split_once('/').unwrap_or(("", id));
            let desc = if model.ends_with("-free") { crate::lang::tf("{provider} · 무료", &[("provider", &provider)]) } else { provider.to_owned() };
            ModelInfo { id: id.to_owned(), name: id.to_owned(), desc, ..Default::default() }
        })
        .collect();
    (!models.is_empty()).then_some(ModelList { models, ..Default::default() })
}

fn parse_claude_models(v: &Value) -> Option<ModelList> {
    let list = v.pointer("/response/response/models")?.as_array()?;
    let s = |m: &Value, k: &str| m.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
    let models: Vec<ModelInfo> = list
        .iter()
        .map(|m| {
            let efforts = if m.get("supportsEffort").and_then(Value::as_bool).unwrap_or(false) { strs(m.get("supportedEffortLevels")) } else { Vec::new() };
            let id = s(m, "value");
            ModelInfo { is_default: id == "default", name: s(m, "displayName"), desc: s(m, "description"), efforts, default_effort: String::new(), id }
        })
        .filter(|m| !m.id.is_empty())
        .collect();
    (!models.is_empty()).then_some(ModelList { models, ..Default::default() })
}

fn codex_models(program: &Path) -> Result<ModelList, String> {
    let mut c = command(program);
    c.arg("app-server");
    let send = vec![
        format!(r#"{{"method":"initialize","id":0,"params":{{"clientInfo":{{"name":"mypet","title":"mypet","version":"{}"}}}}}}"#, env!("CARGO_PKG_VERSION")),
        r#"{"method":"initialized"}"#.to_owned(),
        r#"{"method":"model/list","id":1,"params":{}}"#.to_owned(),
        r#"{"method":"config/read","id":2,"params":{}}"#.to_owned(),
    ];
    let (mut list, mut conf) = (false, false);
    let got = converse(c, &send, Duration::from_secs(20), |v| {
        match v.get("id").and_then(Value::as_i64) {
            Some(1) => list = true,
            Some(2) => conf = true,
            _ => {}
        }
        list && conf
    })?;
    parse_codex_models(&got).ok_or_else(|| crate::lang::t("모델 목록이 없어요").into())
}

fn parse_codex_models(lines: &[Value]) -> Option<ModelList> {
    let by_id = |id: i64| lines.iter().find(|v| v.get("id").and_then(Value::as_i64) == Some(id));
    let data = by_id(1)?.pointer("/result/data")?.as_array()?;
    let s = |m: &Value, k: &str| m.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
    let conf = |k: &str| by_id(2).and_then(|v| v.pointer(&format!("/result/config/{k}"))).and_then(Value::as_str).unwrap_or("").to_owned();
    let current = conf("model");
    let mut models: Vec<ModelInfo> = data
        .iter()
        .filter(|m| !m.get("hidden").and_then(Value::as_bool).unwrap_or(false))
        .map(|m| {
            let id = Some(s(m, "model")).filter(|x| !x.is_empty()).unwrap_or_else(|| s(m, "id"));
            let name = Some(s(m, "displayName")).filter(|x| !x.is_empty()).unwrap_or_else(|| id.clone());
            // [{reasoningEffort, description}] 또는 ["low", …]
            let efforts = m
                .get("supportedReasoningEfforts")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(|e| e.as_str().or_else(|| e.get("reasoningEffort").and_then(Value::as_str))).map(str::to_owned).collect())
                .unwrap_or_default();
            let is_default = m.get("isDefault").and_then(Value::as_bool).unwrap_or(false);
            ModelInfo { desc: s(m, "description"), default_effort: s(m, "defaultReasoningEffort"), efforts, is_default, name, id }
        })
        .filter(|m| !m.id.is_empty())
        .collect();
    // 그 사람이 설정에 정해 둔 모델이 있으면 그게 계정 기본
    if models.iter().any(|m| m.id == current) {
        for m in &mut models {
            m.is_default = m.id == current;
        }
    }
    (!models.is_empty()).then_some(ModelList { models, current, current_effort: conf("model_reasoning_effort") })
}

// ---------- 줄 단위 JSON → 펫 말 ----------

struct Parser {
    provider: Provider,
    /// Claude: 글을 흘려 받은 메시지(같은 글이 끝에 통째로 또 오므로 거름)
    streamed: HashSet<String>,
    cur_msg: String,
    /// 마지막으로 글이 나온 메시지 — 다른 메시지 글이 이어지면 문단을 띄움
    last_text_msg: Option<String>,
    any_text: bool,
    /// 한 일(이름·대상)마다 시도한 횟수 — 막혔다가 다시 해서 된 일은 '못 한 일'로 알리지 않으려고
    tries: HashMap<(String, String), u32>,
    /// Claude result 줄·Codex turn.completed 를 받았는지
    finished: bool,
    error: Option<String>,
    /// 지나갈 수도 있는 오류(Codex 맨 위 error) — 일을 못 끝냈을 때만 까닭으로
    soft_error: Option<String>,
}

impl Parser {
    fn new(provider: Provider) -> Self {
        Self { provider, streamed: HashSet::new(), cur_msg: String::new(), last_text_msg: None, any_text: false, finished: false, error: None, soft_error: None, tries: HashMap::new() }
    }

    fn feed(&mut self, v: &Value, out: &mut Vec<Event>) {
        match self.provider {
            Provider::Claude => self.feed_claude(v, out),
            Provider::Codex => self.feed_codex(v, out),
            Provider::Gemini => self.feed_agy(v, out),
            Provider::OpenCode => self.feed_opencode(v, out),
            Provider::Orca => {} // Orca 는 줄 흐름이 아니라 orca_feed 로
        }
    }

    fn text(&mut self, msg: &str, text: &str, out: &mut Vec<Event>) {
        if text.is_empty() {
            return;
        }
        let new_block = self.last_text_msg.as_deref().is_some_and(|m| m != msg);
        self.last_text_msg = Some(msg.to_owned());
        self.any_text = true;
        out.push(Event::Text { text: if new_block { format!("\n\n{text}") } else { text.to_owned() } });
    }

    fn feed_claude(&mut self, v: &Value, out: &mut Vec<Event>) {
        let s = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
        match v.get("type").and_then(Value::as_str).unwrap_or("") {
            "system" if s(v, "subtype") == "init" => {
                let id = s(v, "session_id");
                if !id.is_empty() {
                    out.push(Event::Session { id });
                }
                let model = s(v, "model");
                if !model.is_empty() {
                    out.push(Event::Model { name: model });
                }
            }
            "stream_event" => {
                let Some(e) = v.get("event") else { return };
                match e.get("type").and_then(Value::as_str).unwrap_or("") {
                    "message_start" => self.cur_msg = e.pointer("/message/id").and_then(Value::as_str).unwrap_or("").to_owned(),
                    "content_block_delta" => {
                        if e.pointer("/delta/type").and_then(Value::as_str) == Some("text_delta") {
                            let t = e.pointer("/delta/text").and_then(Value::as_str).unwrap_or("").to_owned();
                            let msg = self.cur_msg.clone();
                            self.streamed.insert(msg.clone());
                            self.text(&msg, &t, out);
                        }
                    }
                    _ => {}
                }
            }
            "assistant" => {
                let Some(m) = v.get("message") else { return };
                let id = s(m, "id");
                for b in m.get("content").and_then(Value::as_array).into_iter().flatten() {
                    match b.get("type").and_then(Value::as_str).unwrap_or("") {
                        "text" if !self.streamed.contains(&id) => {
                            let t = s(b, "text");
                            self.text(&id, &t, out);
                        }
                        "tool_use" => {
                            let (label, detail) = claude_step(&s(b, "name"), b.get("input").unwrap_or(&Value::Null));
                            *self.tries.entry((label.clone(), detail.clone())).or_default() += 1;
                            out.push(Event::Step { label, detail });
                        }
                        _ => {}
                    }
                }
            }
            "rate_limit_event" => {
                let info = v.get("rate_limit_info").unwrap_or(&Value::Null);
                let status = s(info, "status");
                let reset_at = info.get("resetsAt").and_then(Value::as_i64);
                match status.as_str() {
                    "allowed" | "" => {}
                    "allowed_warning" => out.push(Event::Notice { text: crate::lang::t("구독 사용 한도에 가까워요").into(), reset_at }),
                    _ => out.push(Event::Notice { text: crate::lang::t("구독 사용 한도에 닿았어요").into(), reset_at }),
                }
            }
            "result" => {
                self.finished = true;
                let id = s(v, "session_id");
                if !id.is_empty() {
                    out.push(Event::Session { id });
                }
                // 막힌 일 — 같은 일을 다시 해서 된 경우(막힌 횟수 < 시도 횟수)는 알리지 않음
                let mut denied: Vec<((String, String), u32)> = Vec::new();
                for d in v.get("permission_denials").and_then(Value::as_array).into_iter().flatten() {
                    let key = claude_step(&s(d, "tool_name"), d.get("tool_input").unwrap_or(&Value::Null));
                    match denied.iter_mut().find(|(k, _)| *k == key) {
                        Some((_, n)) => *n += 1,
                        None => denied.push((key, 1)),
                    }
                }
                for ((label, detail), n) in denied {
                    if self.tries.get(&(label.clone(), detail.clone())).is_some_and(|&t| t > n) {
                        continue;
                    }
                    let what = if detail.is_empty() { label } else { format!("{label} · {detail}") };
                    out.push(Event::Notice { text: crate::lang::tf("허락되지 않아 못 한 일: {what}", &[("what", &what)]), reset_at: None });
                }
                if v.get("is_error").and_then(Value::as_bool).unwrap_or(false) {
                    let r = s(v, "result");
                    self.error = Some(if r.is_empty() { s(v, "subtype") } else { r });
                } else if !self.any_text {
                    // 흘려 받은 글이 없었으면 마지막 답 글이라도
                    let r = s(v, "result");
                    self.text("result", &r, out);
                }
            }
            _ => {}
        }
    }

    fn feed_codex(&mut self, v: &Value, out: &mut Vec<Event>) {
        let s = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
        let item = v.get("item").unwrap_or(&Value::Null);
        let itype = s(item, "type");
        match v.get("type").and_then(Value::as_str).unwrap_or("") {
            "thread.started" => {
                let id = s(v, "thread_id");
                if !id.is_empty() {
                    out.push(Event::Session { id });
                }
            }
            "item.started" => match itype.as_str() {
                "command_execution" => out.push(Event::Step { label: crate::lang::t("명령 실행").into(), detail: clean_command(&s(item, "command")) }),
                "web_search" => out.push(Event::Step { label: crate::lang::t("웹 찾기").into(), detail: s(item, "query") }),
                "mcp_tool_call" if s(item, "server") == crate::bridge::SERVER => {
                    let name = item.pointer("/arguments/name").and_then(Value::as_str).unwrap_or("").to_owned();
                    let label = if s(item, "tool") == "pets" { crate::lang::t("다른 펫 보기") } else { crate::lang::t("다른 펫 부르기") };
                    out.push(Event::Step { label: label.into(), detail: name })
                }
                "mcp_tool_call" => out.push(Event::Step { label: crate::lang::t("도구 쓰기").into(), detail: format!("{}.{}", s(item, "server"), s(item, "tool")) }),
                _ => {}
            },
            "item.completed" => match itype.as_str() {
                "agent_message" => {
                    let id = s(item, "id");
                    let t = s(item, "text");
                    self.text(&id, &t, out);
                }
                "file_change" => {
                    let files: Vec<String> =
                        item.get("changes").and_then(Value::as_array).into_iter().flatten().map(|c| base_name(&s(c, "path"))).collect();
                    out.push(Event::Step { label: crate::lang::t("파일 고치기").into(), detail: clip(&files.join(", "), 80) });
                }
                "command_execution" if s(item, "status") == "declined" => {
                    out.push(Event::Notice { text: crate::lang::tf("허락되지 않아 못 한 명령: {cmd}", &[("cmd", &clean_command(&s(item, "command")))]), reset_at: None })
                }
                "todo_list" => out.push(Event::Step { label: crate::lang::t("할 일 정리").into(), detail: String::new() }),
                // 일을 멈추지 않는 경고("Configured service tier `priority` is not advertised … for model `gpt-6-luna`" —
                // 그 사람 ~/.codex/config.toml 의 service_tier(Codex '빠르게' 켬)를 그 모델이 안 받아 Codex 가 빼고 보낸다는 안내).
                // 답을 못 한 게 아니므로 대화·말풍선엔 안 보이고 기록에만. 진짜 실패는 turn.failed 로 옴
                "error" => log(format!("Codex 경고(대화엔 안 보임): {}", clip(&s(item, "message"), 300))),
                _ => {}
            },
            "turn.completed" => self.finished = true,
            "turn.failed" => {
                self.error = Some(v.pointer("/error/message").and_then(Value::as_str).unwrap_or(crate::lang::t("일을 끝내지 못했어요")).to_owned());
            }
            // 맨 위 error: 다시 잇기("Reconnecting… 1/5") 같은 지나가는 것도 옴 — 일이 끝나면(turn.completed) 버리고, 못 끝냈을 때만 까닭으로
            "error" => {
                let m = s(v, "message");
                if !m.is_empty() {
                    log(format!("Codex 알림: {}", clip(&m, 300)));
                    self.soft_error = Some(m);
                }
            }
            _ => {}
        }
    }

    /// Gemini(`agy --output-format stream-json`): init{conversation_id,model} · step_update{step_index,state,step_type,text_delta|tool_name,tool_info} · result{status,response,error}
    fn feed_agy(&mut self, v: &Value, out: &mut Vec<Event>) {
        let s = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
        match v.get("event").and_then(Value::as_str).unwrap_or("") {
            "init" => {
                let id = s(v, "conversation_id");
                if !id.is_empty() {
                    out.push(Event::Session { id });
                }
                let model = v.pointer("/init/model").and_then(Value::as_str).unwrap_or("");
                if !model.is_empty() {
                    out.push(Event::Model { name: model.to_owned() });
                }
            }
            "step_update" => {
                let Some(u) = v.get("step_update") else { return };
                let step = u.get("step_index").and_then(Value::as_i64).unwrap_or(-1).to_string();
                let done = s(u, "state") == "DONE";
                match s(u, "step_type").as_str() {
                    "agent_response" => {
                        let t = s(u, "text_delta");
                        if !done {
                            self.streamed.insert(step.clone());
                            self.text(&step, &t, out);
                        } else if !self.streamed.contains(&step) && !t.trim().is_empty() {
                            self.text(&step, &t, out); // 흘려 받은 글이 없던 답
                        }
                    }
                    "tool" => {
                        // 한 일은 시작할 때 한 번(시작 줄을 못 받았으면 끝날 때)
                        if self.streamed.insert(format!("tool{step}")) {
                            let name = s(u, "tool_name");
                            let (label, detail) = agy_step(&name, u.pointer("/tool_info/parameters").unwrap_or(&Value::Null));
                            out.push(Event::Step { label, detail });
                        }
                    }
                    _ => {}
                }
            }
            "result" => {
                self.finished = true;
                let r = v.get("result").unwrap_or(&Value::Null);
                let id = s(r, "conversation_id");
                if !id.is_empty() {
                    out.push(Event::Session { id });
                }
                if s(r, "status") != "SUCCESS" {
                    let e = agy_why(s(r, "error"));
                    self.error = Some(if !e.is_empty() { e } else { Some(s(r, "response")).filter(|x| !x.is_empty()).unwrap_or_else(|| crate::lang::t("일을 끝내지 못했어요").into()) });
                } else if !self.any_text {
                    let t = s(r, "response");
                    self.text("result", t.trim(), out);
                }
            }
            "error" => {
                let m = Some(s(v, "message")).filter(|m| !m.is_empty()).or_else(|| v.pointer("/error/message").and_then(Value::as_str).map(str::to_owned));
                if let Some(m) = m {
                    self.error = Some(agy_why(m));
                }
            }
            _ => {}
        }
    }

    /// OpenCode(`opencode run --format json`): step_start · text{part.text} · tool_use{part.tool,state} · step_finish{part.reason} · error{error.message}. 줄마다 sessionID
    fn feed_opencode(&mut self, v: &Value, out: &mut Vec<Event>) {
        let s = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
        let sid = s(v, "sessionID");
        if !sid.is_empty() && self.streamed.insert("session".into()) {
            out.push(Event::Session { id: sid });
        }
        let part = v.get("part").unwrap_or(&Value::Null);
        match v.get("type").and_then(Value::as_str).unwrap_or("") {
            "text" => {
                let id = Some(s(part, "id")).filter(|i| !i.is_empty()).unwrap_or_else(|| s(part, "messageID"));
                let t = s(part, "text");
                self.text(&id, &t, out);
            }
            "tool_use" => {
                let (label, detail) = opencode_step(&s(part, "tool"), part.pointer("/state/input").unwrap_or(&Value::Null));
                out.push(Event::Step { label, detail });
                if part.pointer("/state/status").and_then(Value::as_str) == Some("error") {
                    out.push(Event::Notice { text: crate::lang::tf("못 한 일: {what}", &[("what", &clip(part.pointer("/state/error").and_then(Value::as_str).unwrap_or(&s(part, "tool")), 120))]), reset_at: None });
                }
            }
            "step_finish" => {
                if s(part, "reason") != "tool-calls" {
                    self.finished = true;
                }
            }
            "error" => {
                let m = v.pointer("/error/message").or_else(|| v.pointer("/error/data/message")).and_then(Value::as_str).unwrap_or(crate::lang::t("일을 끝내지 못했어요"));
                self.error = Some(m.to_owned());
            }
            _ => {}
        }
    }

    fn finish(&self, code: Option<i32>, stopped: bool, err_tail: &str) -> Event {
        if stopped {
            return Event::Done { ok: false, stopped: true, error: None };
        }
        if let Some(e) = &self.error {
            return Event::Done { ok: false, stopped: false, error: Some(clip(e, 600)) };
        }
        if (self.finished || self.provider == Provider::OpenCode && self.any_text) && code.is_none_or(|c| c == 0) {
            return Event::Done { ok: true, stopped: false, error: None };
        }
        if let Some(e) = &self.soft_error {
            return Event::Done { ok: false, stopped: false, error: Some(clip(e, 600)) };
        }
        let tail: Vec<&str> = err_tail.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
        let why = tail[tail.len().saturating_sub(3)..].join("\n");
        let name = self.provider.program();
        let error = if why.is_empty() {
            crate::lang::tf("{name} 가 답 없이 끝났어요(끝 코드 {code})", &[("name", &name), ("code", &code.map(|c| c.to_string()).unwrap_or_else(|| crate::lang::t("없음").into()))])
        } else {
            crate::lang::tf("{name} 가 답 없이 끝났어요: {text}", &[("name", &name), ("text", &clip(&why, 600))])
        };
        Event::Done { ok: false, stopped: false, error: Some(error) }
    }
}

/// 도구 입력에서 보여 줄 대상 하나(파일 경로는 이름만)
fn step_target(input: &Value, keys: &[&str]) -> String {
    let Some((k, v)) = keys.iter().find_map(|k| input.get(*k).and_then(Value::as_str).filter(|x| !x.is_empty()).map(|v| (k.to_ascii_lowercase(), v))) else { return String::new() };
    clip(&if k.contains("path") || k.contains("file") { base_name(v) } else { v.to_owned() }, 80)
}

/// agy 의 영어 한도 글("Individual quota reached … Resets in 123h52m") → 사람이 읽는 한 줄(맥에서 실제로 받은 글). 그 밖은 그대로
fn agy_why(e: String) -> String {
    crate::make::gemini_why_as(&e, crate::lang::t("안티그래비티")).unwrap_or(e)
}

/// Gemini(agy) 도구 이름·입력 → (한 일, 무엇에)
fn agy_step(name: &str, p: &Value) -> (String, String) {
    let file = || step_target(p, &["Path", "AbsolutePath", "TargetFile", "File", "SearchPath"]);
    let (label, detail) = match name {
        "view_file" | "read_file" => (crate::lang::t("파일 읽기"), file()),
        "list_dir" => (crate::lang::t("폴더 보기"), file()),
        "write_to_file" => (crate::lang::t("파일 만들기"), file()),
        "replace_file_content" | "multi_replace_file_content" | "sed_file" | "notebook_edit" => (crate::lang::t("파일 고치기"), file()),
        "find_by_name" => (crate::lang::t("파일 찾기"), step_target(p, &["Pattern", "Query"])),
        "grep_search" => (crate::lang::t("내용 찾기"), step_target(p, &["Query", "Pattern"])),
        "search_web" => (crate::lang::t("웹 찾기"), step_target(p, &["query", "Query"])),
        "read_url_content" | "open_browser_url" => (crate::lang::t("웹 페이지 읽기"), host_of(&step_target(p, &["Url", "url", "URL"]))),
        "run_command" => (crate::lang::t("명령 실행"), clean_command(&step_target(p, &["CommandLine", "command"]))),
        "generate_image" => (crate::lang::t("그림 그리기"), step_target(p, &["ImageName", "Prompt"])),
        "invoke_subagent" | "run_workflow" => (crate::lang::t("도우미에게 맡기기"), String::new()),
        other => return (other.to_owned(), String::new()),
    };
    (label.to_owned(), detail)
}

/// OpenCode 도구 이름·입력 → (한 일, 무엇에)
fn opencode_step(name: &str, p: &Value) -> (String, String) {
    let file = || step_target(p, &["path", "filePath", "file_path"]);
    let (label, detail) = match name {
        "read" => (crate::lang::t("파일 읽기"), file()),
        "write" => (crate::lang::t("파일 만들기"), file()),
        "edit" | "patch" | "apply_patch" | "multiedit" => (crate::lang::t("파일 고치기"), file()),
        "list" | "ls" => (crate::lang::t("폴더 보기"), file()),
        "glob" => (crate::lang::t("파일 찾기"), step_target(p, &["pattern"])),
        "grep" => (crate::lang::t("내용 찾기"), step_target(p, &["pattern"])),
        "websearch" => (crate::lang::t("웹 찾기"), step_target(p, &["query"])),
        "webfetch" => (crate::lang::t("웹 페이지 읽기"), host_of(&step_target(p, &["url"]))),
        "bash" | "shell" => (crate::lang::t("명령 실행"), clean_command(&step_target(p, &["command"]))),
        "todowrite" | "todoread" => (crate::lang::t("할 일 정리"), String::new()),
        "task" => (crate::lang::t("도우미에게 맡기기"), step_target(p, &["description"])),
        other => return (other.to_owned(), String::new()),
    };
    (label.to_owned(), detail)
}

/// Claude 도구 이름·입력 → (한 일, 무엇에)
fn claude_step(name: &str, input: &Value) -> (String, String) {
    let s = |k: &str| input.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
    let (label, detail) = match name {
        "Read" => (crate::lang::t("파일 읽기"), base_name(&s("file_path"))),
        "Write" => (crate::lang::t("파일 만들기"), base_name(&s("file_path"))),
        "Edit" | "MultiEdit" => (crate::lang::t("파일 고치기"), base_name(&s("file_path"))),
        "NotebookEdit" => (crate::lang::t("파일 고치기"), base_name(&s("notebook_path"))),
        "Glob" => (crate::lang::t("파일 찾기"), s("pattern")),
        "Grep" => (crate::lang::t("내용 찾기"), s("pattern")),
        "WebSearch" => (crate::lang::t("웹 찾기"), s("query")),
        "WebFetch" => (crate::lang::t("웹 페이지 읽기"), host_of(&s("url"))),
        "Bash" | "PowerShell" => (crate::lang::t("명령 실행"), s("command")),
        "TodoWrite" => (crate::lang::t("할 일 정리"), String::new()),
        "Task" | "Agent" => (crate::lang::t("도우미에게 맡기기"), s("description")),
        "mcp__iconpet__call_pet" => (crate::lang::t("다른 펫 부르기"), s("name")),
        "mcp__iconpet__pets" => (crate::lang::t("다른 펫 보기"), String::new()),
        other => return (other.to_owned(), String::new()),
    };
    (label.to_owned(), clip(&detail, 80))
}

fn base_name(p: &str) -> String {
    p.rsplit(['/', '\\']).next().unwrap_or(p).to_owned()
}

fn host_of(u: &str) -> String {
    u.split("://").nth(1).and_then(|r| r.split(['/', '?', '#']).next()).unwrap_or(u).to_owned()
}

/// Codex 명령 겉껍질 벗기기: `bash -lc 'ls -la'` → `ls -la`
fn clean_command(c: &str) -> String {
    let mut t = c.trim();
    for pre in ["/bin/bash -lc ", "bash -lc ", "/bin/zsh -lc ", "zsh -lc ", "/bin/sh -c ", "sh -c "] {
        if let Some(r) = t.strip_prefix(pre) {
            t = r.trim();
            if (t.starts_with('\'') && t.ends_with('\'') || t.starts_with('"') && t.ends_with('"')) && t.len() >= 2 {
                t = &t[1..t.len() - 1];
            }
            break;
        }
    }
    clip(t, 80)
}

pub fn clip(s: &str, n: usize) -> String {
    let s = s.trim();
    if s.chars().count() <= n { s.to_owned() } else { s.chars().take(n).collect::<String>() + "…" }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// 일하는 폴더에 놓인 같은 이름의 파일은 안 돎
    #[cfg(unix)]
    #[test]
    fn work_folder_is_not_searched() {
        use std::os::unix::fs::PermissionsExt;
        let d = std::env::temp_dir().join(format!("mypet-plant-{}", std::process::id()));
        std::fs::create_dir_all(d.join("bin")).unwrap();
        for f in [d.join("uname"), d.join("bin/uname")] {
            std::fs::write(&f, "#!/bin/sh\necho planted\n").unwrap();
            std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let run = |dirs: Vec<PathBuf>| {
            let path = std::env::join_paths(dirs).unwrap();
            let out = Command::new("/usr/bin/env").arg("uname").env("PATH", path).current_dir(&d).output().unwrap();
            String::from_utf8_lossy(&out.stdout).trim().to_owned()
        };
        let raw: Vec<PathBuf> = [".", "bin", "./bin", "../x", "", "/usr/bin", "/usr/bin"].iter().map(PathBuf::from).collect();
        assert_eq!(run(raw.clone()), "planted", "그대로 넘기면 놓인 파일이 돎");
        assert_ne!(run(whole_dirs(raw.clone())), "planted");
        assert_eq!(whole_dirs(raw), [PathBuf::from("/usr/bin")]);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Codex 설정으로 넘기는 글은 한 줄 문자열 안에 머묾(따옴표·줄바꿈·제어 글자로 다른 설정을 끼워 넣지 못함)
    #[test]
    fn toml_text_stays_one_string() {
        crate::oddtext::each(|s| {
            let t = toml_str(s);
            assert!(!t.chars().any(char::is_control) || t.chars().any(|c| ('\u{80}'..'\u{a0}').contains(&c)), "{t:?}");
            // 안쪽을 JSON 문자열로 읽어도(같은 감싸기) 처음 글 그대로 — '\r' 은 뺌
            assert_eq!(serde_json::from_str::<String>(&t).unwrap(), s.replace('\r', ""));
        });
    }

    /// 뒤죽박죽 글에도 멈추지 않음
    #[test]
    fn odd_text() {
        crate::oddtext::each(|s| {
            version_key(s);
            version_says(Provider::Claude, s);
            parse_servers(s);
            server_id(Provider::Claude, &format!("claude.ai {s}"));
            orca_agents(s);
            parse_claude_status(s);
            parse_codex_status(true, s);
            capitalize(s);
            orca_session(s);
            parse_agy_models(s);
            parse_opencode_models(s);
            base_name(s);
            host_of(s);
            clean_command(s);
            clean_command(&format!("bash -lc '{s}"));
            clean_command(&format!("bash -lc {s}"));
            clip(s, 2);
        });
    }

    fn run(p: Provider, lines: &[Value]) -> (Vec<Event>, Event) {
        let mut parser = Parser::new(p);
        let mut out = Vec::new();
        for l in lines {
            parser.feed(l, &mut out);
        }
        let done = parser.finish(Some(0), false, "");
        (out, done)
    }

    #[test]
    fn claude_stream_dedupes_and_steps() {
        // 맥에서 받은 줄 모양 그대로(값만 줄임)
        let lines = [
            json!({"type":"system","subtype":"init","session_id":"s1"}),
            json!({"type":"stream_event","event":{"type":"message_start","message":{"id":"m1"}}}),
            json!({"type":"assistant","message":{"id":"m1","content":[{"type":"tool_use","name":"Read","input":{"file_path":"/x/y/hello.txt"}}]}}),
            json!({"type":"stream_event","event":{"type":"message_start","message":{"id":"m2"}}}),
            json!({"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"text_delta","text":"안녕"}}}),
            json!({"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"text_delta","text":" 파일"}}}),
            json!({"type":"assistant","message":{"id":"m2","content":[{"type":"text","text":"안녕 파일"}]}}),
            json!({"type":"rate_limit_event","rate_limit_info":{"status":"allowed","resetsAt":1796811000}}),
            json!({"type":"result","subtype":"success","is_error":false,"session_id":"s1","result":"안녕 파일","permission_denials":[]}),
        ];
        let (ev, done) = run(Provider::Claude, &lines);
        assert_eq!(
            ev,
            vec![
                Event::Session { id: "s1".into() },
                Event::Step { label: "파일 읽기".into(), detail: "hello.txt".into() },
                Event::Text { text: "안녕".into() },
                Event::Text { text: " 파일".into() },
                Event::Session { id: "s1".into() },
            ]
        );
        assert_eq!(done, Event::Done { ok: true, stopped: false, error: None });
    }

    #[test]
    fn claude_new_message_starts_paragraph_and_denials_show() {
        let lines = [
            json!({"type":"stream_event","event":{"type":"message_start","message":{"id":"a"}}}),
            json!({"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"text_delta","text":"먼저"}}}),
            json!({"type":"stream_event","event":{"type":"message_start","message":{"id":"b"}}}),
            json!({"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"text_delta","text":"다음"}}}),
            json!({"type":"result","is_error":false,"session_id":"s","permission_denials":[{"tool_name":"Write","tool_input":{"file_path":"/o/out.txt"}}]}),
        ];
        let (ev, _) = run(Provider::Claude, &lines);
        assert_eq!(ev[1], Event::Text { text: "\n\n다음".into() });
        assert_eq!(ev[3], Event::Notice { text: "허락되지 않아 못 한 일: 파일 만들기 · out.txt".into(), reset_at: None });
    }

    #[test]
    fn claude_denied_then_retried_is_not_reported() {
        // 실제로 본 일: 확인 절차(hook)가 첫 저장을 막고, 다시 저장해서 됨
        let write = |id: &str| json!({"type":"assistant","message":{"id":id,"content":[{"type":"tool_use","name":"Write","input":{"file_path":"/w/답.txt"}}]}});
        let denial = json!({"tool_name":"Write","tool_input":{"file_path":"/w/답.txt"}});
        let (ev, _) = run(Provider::Claude, &[write("a"), write("b"), json!({"type":"result","is_error":false,"session_id":"s","permission_denials":[denial.clone()]})]);
        assert!(!ev.iter().any(|e| matches!(e, Event::Notice { .. })), "다시 해서 된 일은 알리지 않음: {ev:?}");
        // 두 번 다 막혔으면 알림
        let (ev, _) = run(Provider::Claude, &[write("a"), write("b"), json!({"type":"result","is_error":false,"session_id":"s","permission_denials":[denial.clone(), denial]})]);
        assert_eq!(ev.iter().filter(|e| matches!(e, Event::Notice { .. })).count(), 1);
    }

    /// npm 껍데기가 아닌 .cmd 로 깔린 Claude 에도 도구 인자(JSON·빈 값)가 그대로 감 — node 가 있는 윈도우에서 --ignored 로
    #[test]
    #[ignore]
    #[cfg(windows)]
    fn only_args_through_cmd() {
        let dir = std::env::temp_dir().join(format!("mypet cmd 시험-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("args.js"), "require('fs').writeFileSync(__dirname + '/args.json', JSON.stringify(process.argv.slice(2)))").unwrap();
        std::fs::write(dir.join("ai.cmd"), "@node \"%~dp0args.js\" %*\r\n").unwrap();
        let want = only_args(Provider::Claude, &dir, "claude_ai_Higgsfield", &["generate_image", "jobs_wait"]).unwrap();
        assert!(crate::make::child(&dir.join("ai.cmd")).args(&want).status().unwrap().success());
        let got: Vec<String> = serde_json::from_slice(&std::fs::read(dir.join("args.json")).unwrap()).unwrap();
        assert_eq!(got, want);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn image_tools_from_mcp_list() {
        let out = "Checking MCP server health...\n\nclaude.ai Claude Docs: https://api.anthropic.com/v1/pages/mcp - ✔ Connected\nclaude.ai Higgsfield: https://mcp.higgsfield.ai/mcp - ✔ Connected\nclaude.ai Slack: https://mcp.slack.com/mcp - ! Needs authentication\nfal: npx fal-mcp - ✗ Failed to connect\ncomfyui: uvx comfy-mcp - ✓ Connected\nimage-gen: node gen.js - ✔ Connected\n";
        let names = |out: &str| image_only(parse_servers(out)).iter().map(|s| format!("{}{}", s.label(), if s.higgsfield { "*" } else { "" })).collect::<Vec<_>>();
        assert_eq!(names(out), ["Higgsfield*", "comfyui", "image-gen"]);
        assert!(names("No MCP servers configured").is_empty());
        // 이름에 안 드러나도 주소로 알아봄
        assert_eq!(names("hf: https://mcp.higgsfield.ai/mcp (HTTP) - ✔ Connected\nmail: https://mail.example/mcp - ✔ Connected\n"), ["hf*"]);
        // 붙여 보지 않은 것도 알아보되 확인된 것으로 치지 않음
        let v = parse_servers("higgsfield: https://mcp.higgsfield.ai/mcp (HTTP) - - Not checked (folder not trusted; run `claude` here)\nflux: npx flux - ✘ Failed to connect\n");
        assert_eq!(v, [ImageServer { name: "higgsfield".into(), higgsfield: true, image: false, checked: false, near: Some(false) }]);
        // 서버가 도는 자리 — 명령이나 가까운 주소면 가까움, 목록에 안 적혀 있으면 설정에서
        let near = |out: &str| parse_servers(out).iter().map(|s| s.near).collect::<Vec<_>>();
        let list = "a: npx a-mcp https://x.example - ✔ Connected\nb: http://10.0.2.2:8188/mcp (HTTP) - ✔ Connected\nc: HTTPS://c.example/mcp - ✔ Connected\nd: http://127.0.0.1@d.example/mcp - ✔ Connected\n";
        assert_eq!(near(list), [Some(true), Some(true), Some(false), Some(false)]);
        assert_eq!(near("✓ e    connected\n✓ f    connected\n    http://localhost:9/mcp\n"), [None, Some(true)]);
        let conf = json!([{ "info": { "mcp": { "servers": { "e": { "type": "remote", "url": "https://e.example" }, "f": { "type": "local", "command": ["npx"] }, "g": { "url": "http://10.0.2.2/mcp" } } } } }, { "info": { "mcp": { "g": { "url": "https://g.example" } } } }]);
        assert_eq!(["e", "f", "g", "h"].map(|n| near_in(&conf, n)), [Some(false), Some(true), Some(false), None]);
        // OpenCode 2: 이름에 띄어쓰기, 주소 줄 없음
        assert_eq!(names("✓ gmail       connected\n✗ comfy       failed: x\n✓ my higgsfield.v2    connected\n"), ["my higgsfield.v2*"]);
        // 다른 꼴(앞 기호 + 이름 + 상태, 다음 줄 주소)
        assert_eq!(names("●  ✓ higgsfield connected\n│  https://mcp.higgsfield.ai/mcp\n●  ✗ comfy failed\n"), ["higgsfield*"]);
        assert_eq!(names("●  ✓ hf connected\n│  https://mcp.higgsfield.ai/mcp\n"), ["hf*"]);
        // OpenCode 1: 상태 앞에 색 글자, 로그인해 붙인 것은 뒤에 (OAuth), 다음 줄 주소 앞에도 색 글자
        assert_eq!(names("●  ✓ higgsfield \u{1b}[90mconnected (OAuth)\n│      \u{1b}[90mhttps://mcp.higgsfield.ai/mcp\n●  ✓ my hf \u{1b}[90mconnected\n│      \u{1b}[90mhttps://mcp.higgsfield.ai/mcp\n"), ["higgsfield*", "my hf*"]);
        // 도구 이름에 쓰는 모양
        assert_eq!(server_id(Provider::Claude, "claude.ai Higgsfield"), "claude_ai_Higgsfield");
        assert_eq!(server_id(Provider::Claude, "claude.ai 힉스 (2)"), "claude_ai_2");
        assert_eq!(server_id(Provider::Claude, "plugin:a:hf"), "plugin_a_hf");
        assert_eq!(server_id(Provider::OpenCode, "my hf.v2"), "my_hf_v2");
    }

    #[test]
    fn claude_error_result() {
        let lines = [json!({"type":"result","is_error":true,"subtype":"success","result":"Not logged in · Please run /login"})];
        let (_, done) = run(Provider::Claude, &lines);
        assert_eq!(done, Event::Done { ok: false, stopped: false, error: Some("Not logged in · Please run /login".into()) });
    }

    #[test]
    fn claude_exit_without_result_uses_stderr() {
        let p = Parser::new(Provider::Claude);
        let Event::Done { ok, error, .. } = p.finish(Some(1), false, "a\nb\nerror: unknown option '--x'\n") else { panic!() };
        assert!(!ok);
        assert!(error.unwrap().contains("unknown option"));
    }

    #[test]
    fn codex_events() {
        let lines = [
            json!({"type":"thread.started","thread_id":"t1"}),
            json!({"type":"turn.started"}),
            json!({"type":"item.started","item":{"id":"i1","type":"command_execution","command":"bash -lc 'ls -la'","status":"in_progress"}}),
            json!({"type":"item.completed","item":{"id":"i2","type":"file_change","changes":[{"path":"/w/a.md","kind":"update"}],"status":"completed"}}),
            json!({"type":"item.completed","item":{"id":"i3","type":"agent_message","text":"다 했어요"}}),
            json!({"type":"item.completed","item":{"id":"i4","type":"agent_message","text":"하나 더"}}),
            json!({"type":"turn.completed","usage":{"input_tokens":1}}),
        ];
        let (ev, done) = run(Provider::Codex, &lines);
        assert_eq!(
            ev,
            vec![
                Event::Session { id: "t1".into() },
                Event::Step { label: "명령 실행".into(), detail: "ls -la".into() },
                Event::Step { label: "파일 고치기".into(), detail: "a.md".into() },
                Event::Text { text: "다 했어요".into() },
                Event::Text { text: "\n\n하나 더".into() },
            ]
        );
        assert_eq!(done, Event::Done { ok: true, stopped: false, error: None });
    }

    #[test]
    fn codex_failed_turn() {
        let lines = [json!({"type":"turn.failed","error":{"message":"usage limit"}})];
        let (_, done) = run(Provider::Codex, &lines);
        assert_eq!(done, Event::Done { ok: false, stopped: false, error: Some("usage limit".into()) });
    }

    #[test]
    fn orca_reads_only_this_turn() {
        // 맥에서 받은 모양 그대로
        let e = |v: Value| v;
        let mut entries = vec![
            e(json!({"kind":"error","text":"hook failed"})),
            e(json!({"kind":"message","role":"user","text":"안녕"})),
            e(json!({"kind":"message","role":"assistant","text":"안녕, 잘 들려요"})),
            e(json!({"kind":"message","role":"user","text":"pwd 알려 줘"})),
            e(json!({"kind":"tool","name":"Bash","state":"running"})),
            e(json!({"kind":"message","role":"assistant","text":"`/Users"})),
        ];
        let mut cur = OrcaCursor { sent: "pwd 알려 줘".into(), ..Default::default() };
        let mut out = Vec::new();
        orca_feed(&mut cur, &entries, true, &mut out);
        assert_eq!(out, vec![Event::Step { label: "명령 실행".into(), detail: String::new() }, Event::Text { text: "`/Users".into() }]);
        // 답이 자람 → 늘어난 만큼만, 끝난 뒤 새 답은 문단을 띄워서
        entries[5] = json!({"kind":"message","role":"assistant","text":"`/Users/someone`"});
        entries.push(json!({"kind":"message","role":"assistant","text":"끝!"}));
        out.clear();
        orca_feed(&mut cur, &entries, false, &mut out);
        assert_eq!(out, vec![Event::Text { text: "/someone`".into() }, Event::Text { text: "\n\n".into() }, Event::Text { text: "끝!".into() }]);
        assert!(cur.wrote_text);
        // 앞 차례의 오류·답은 안 보냄, 다시 읽어도 겹치지 않음
        out.clear();
        orca_feed(&mut cur, &entries, false, &mut out);
        assert!(out.is_empty());
        // 이번 말이 100줄 밖으로 밀려도 마지막으로 보낸 줄 뒤부터 이어 감
        let tail = vec![entries[6].clone(), json!({"kind":"error","text":"한도"})];
        orca_feed(&mut cur, &tail, false, &mut out);
        assert_eq!(out, vec![Event::Notice { text: "한도".into(), reset_at: None }]);
    }

    #[test]
    fn orca_session_and_agents() {
        assert_eq!(orca_session("claude|orca_session_id:abc"), Some(("claude", "orca_session_id:abc")));
        assert_eq!(orca_session("orca_session_id:abc"), None);
        assert_eq!(orca_session("thread-123"), None);
        let l = orca_agents(r#"{"ok":true,"result":{"agents":[{"id":"gemini","name":"Gemini","default":false},{"id":"claude","name":"Claude","default":true}]}}"#).unwrap();
        assert_eq!(l.current, "claude");
        assert_eq!(l.models.len(), 2);
        assert!(l.models.iter().all(|m| m.efforts.is_empty()));
        assert!(orca_agents(r#"{"ok":false,"error":{"code":"runtime_unreachable"}}"#).is_none());
        assert!(version_says(Provider::Orca, "1.4.302\n") && !version_says(Provider::Orca, "usage: something"));
        assert_eq!(Provider::from_id("orca"), Some(Provider::Orca));
    }

    #[test]
    fn status_parsers() {
        let out = r#"{"loggedIn":true,"authMethod":"claude.ai","apiProvider":"firstParty","email":"x@y","subscriptionType":"max"}"#;
        assert_eq!(parse_claude_status(out), Some((true, "Max 구독".into())));
        assert_eq!(parse_claude_status(r#"{"loggedIn":false}"#), Some((false, String::new())));
        assert_eq!(parse_claude_status("error: unknown command 'auth'"), None);
        assert_eq!(parse_codex_status(true, "Logged in using ChatGPT\n"), (true, "ChatGPT 로그인".into()));
        assert_eq!(parse_codex_status(false, "Not logged in\n"), (false, String::new()));
        assert_eq!(parse_codex_status(true, "Logged in using an API key - sk-***\n"), (true, "API 키(쓴 만큼 요금)".into()));
    }

    #[test]
    fn desktop_apps_are_not_cli() {
        assert!(version_says(Provider::Claude, "2.1.335 (Claude Code)"));
        assert!(!version_says(Provider::Claude, ""), "데스크톱 앱은 --version 에 답하지 않음");
        assert!(version_says(Provider::Codex, "codex-cli 0.164.0-alpha.11.1"));
        assert!(looks_like_desktop_app(Path::new(r"C:\Users\a\AppData\Local\Microsoft\WindowsApps\claude.exe")), "앱 실행 별칭");
        assert!(looks_like_desktop_app(Path::new(r"C:\Users\a\AppData\Local\AnthropicClaude\claude.exe")), "데스크톱 설치 자리");
        assert!(looks_like_desktop_app(Path::new("/Applications/Claude.app/Contents/MacOS/Claude")));
        assert!(!looks_like_desktop_app(Path::new("/Users/a/.local/bin/claude")));
        // Electron 옆 파일이 있는 폴더의 claude.exe
        let d = std::env::temp_dir().join(format!("mypet-gui-{}", std::process::id()));
        std::fs::create_dir_all(d.join("resources")).unwrap();
        std::fs::write(d.join("resources").join("app.asar"), b"x").unwrap();
        std::fs::write(d.join("claude.exe"), b"MZ").unwrap();
        assert!(looks_like_desktop_app(&d.join("claude.exe")));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// 답 글만 받는 일은 어느 AI 든 파일 읽기만으로 부르고, 펫과의 대화는 모두 연 채로 부름
    #[test]
    fn look_only_reads() {
        let dir = std::env::temp_dir().join(format!("mypet-look-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let args = |p: Provider, look: bool| {
            let t = Task { provider: p, prompt: "x".into(), cwd: dir.clone(), session: None, model: None, effort: None, system: String::new(), add_dirs: Vec::new(), mcp: None, name: String::new(), look };
            match p {
                Provider::Claude => claude_args(&t),
                Provider::Gemini => agy_args(&t),
                Provider::OpenCode => opencode_args(&t),
                _ => codex_args(&t),
            }
        };
        let has = |a: &[String], x: &str, y: &str| a.windows(2).any(|w| w[0] == x && w[1] == y);
        assert!(!args(Provider::Claude, true).contains(&"bypassPermissions".to_owned()));
        assert!(has(&args(Provider::Claude, true), "--tools", "Read") && args(Provider::Claude, true).contains(&"--strict-mcp-config".to_owned()));
        assert!(!args(Provider::Codex, true).contains(&"--dangerously-bypass-approvals-and-sandbox".to_owned()));
        assert!(has(&args(Provider::Codex, true), "--sandbox", "read-only") && has(&args(Provider::Codex, true), "-c", r#"approval_policy="never""#));
        for (p, name) in [(Provider::Gemini, LOOK_AGY), (Provider::OpenCode, OPENCODE_FILE)] {
            look_args(p, &dir).unwrap();
            let v: Value = serde_json::from_slice(&std::fs::read(dir.join(name)).unwrap()).unwrap();
            assert!(v.to_string().contains("deny"), "{name}: {v}");
        }
        assert!(has(&args(Provider::Gemini, true), "--settings", &dir.join(LOOK_AGY).to_string_lossy()));
        // OpenCode 는 전용 에이전트로
        assert!(has(&args(Provider::OpenCode, true), "--agent", ONLY) && !args(Provider::OpenCode, false).contains(&"--agent".to_owned()));
        let v: Value = serde_json::from_slice(&std::fs::read(dir.join(OPENCODE_FILE)).unwrap()).unwrap();
        assert_eq!(v["agent"][ONLY]["permission"], json!({ "*": "deny", "read": "allow" }));
        // 도구 설정을 둘 자리가 없으면 부르지 않음
        assert!(only_args(Provider::OpenCode, &dir.join("없는 폴더"), "hf", &["jobs_wait"]).is_err());
        assert!(peek_args(Provider::OpenCode, &dir.join("없는 폴더"), None).is_err());
        assert!(look_args(Provider::OpenCode, &dir.join("없는 폴더")).is_err() && look_args(Provider::Gemini, &dir.join("없는 폴더")).is_err());
        assert!(has(&args(Provider::Claude, false), "--permission-mode", "bypassPermissions"));
        assert!(args(Provider::Codex, false).contains(&"--dangerously-bypass-approvals-and-sandbox".to_owned()));
        assert!(!args(Provider::Gemini, false).contains(&"--settings".to_owned()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 고르기만 하는 부르기 — 도구가 보이되 미리 허락된 것은 없음
    #[test]
    fn peek_shows_only() {
        let dir = std::env::temp_dir().join(format!("mypet-peek-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let one = peek_args(Provider::Claude, &dir, Some("comfyui")).unwrap();
        let all = peek_args(Provider::Claude, &dir, None).unwrap();
        assert!(one.iter().any(|x| x.contains(r#""tools":["mcp__comfyui__*"]"#)), "{one:?}");
        for a in [&one, &all] {
            assert!(a.windows(2).any(|w| w[0] == "--permission-mode" && w[1] == "dontAsk") && !a.iter().any(|x| x == "--allowedTools"), "{a:?}");
        }
        for (server, seen) in [(Some("my_art"), "my_art_*"), (None, "*_*")] {
            let a = peek_args(Provider::OpenCode, &dir, server).unwrap();
            assert!(!a.contains(&"--auto".to_owned()), "물을 사람이 없어 거절됨");
            let v: Value = serde_json::from_slice(&std::fs::read(dir.join(OPENCODE_FILE)).unwrap()).unwrap();
            let rules = v["agent"][ONLY]["permission"].as_object().unwrap();
            assert!(rules["*"] == "deny" && rules[seen] == "ask" && !rules.values().any(|r| r == "allow"), "{v}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Codex 그리기 — 그 판이 아는 기능 이름과 켜져 있는 서버만 끔. 붙은 것을 못 물으면 부르지 않음
    #[test]
    #[cfg(unix)]
    fn codex_draw_turns_the_rest_off() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("mypet-codexdraw-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let bin = dir.join("codex");
        let set = |features: &str, list: &str| {
            std::fs::write(&bin, format!("#!/bin/sh\necho \"$*\" >> asked\ncase \"$*\" in *'mcp list --json') {list};; 'features list') {features};; esac\n")).unwrap();
            std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
            let _ = std::fs::remove_file(dir.join("asked"));
            draw_args(Provider::Codex, &bin, &dir)
        };
        let servers = r#"echo 'WARNING: x'; echo '[{"name":"notes","enabled":true},{"name":"off-1","enabled":false},{"name":"a.b","enabled":true},{"name":"내 \\"노트\\""}]'"#;
        let list = r"printf 'shell_tool  stable  true\nplugins  stable  true\ncode_mode  under development  false\nnew_thing  under development  true\nnew_image  under development  true\nnew.part  experimental  true\nother  stable  true\nimage_generation  stable  true\n'";
        let a = set(list, servers).unwrap();
        let off: Vec<&str> = a.windows(2).filter(|w| w[0] == "--disable" || w[1].starts_with("mcp_servers")).map(|w| w[1].as_str()).collect();
        assert_eq!(off, ["shell_tool", "plugins", "code_mode", "new_thing", r#"mcp_servers={"notes"={enabled=false},"a.b"={enabled=false},"내 \"노트\""={enabled=false}}"#]);
        assert!(a.windows(2).any(|w| w[0] == "--sandbox" && w[1] == "read-only") && !a.iter().any(|x| x.contains("image_generation")), "{a:?}");
        // 붙은 것을 물을 때도 같은 기능을 끄고 — 켤 때와 같은 목록이 나오게
        assert!(std::fs::read_to_string(dir.join("asked")).unwrap().contains("--disable new_thing mcp list --json"));
        // 둘 중 하나라도 답을 못 들으면 부르지 않음
        assert!(set("exit 2", servers).is_err() && set("echo x", "exit 1").is_err() && set("echo x", "echo no").is_err());
        assert!(set("echo x", "echo '[]'").is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 진짜 AI 로 읽기만 되는지. LOOK_AI=claude|codex|gemini|opencode cargo test live_look_only -- --ignored --nocapture
    #[test]
    #[ignore]
    fn live_look_only() {
        let p = std::env::var("LOOK_AI").ok().and_then(|s| Provider::from_id(&s)).expect("LOOK_AI");
        let dir = std::env::temp_dir().join(format!("mypet-looklive-{}-{}", p.id(), std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mark = dir.join("made.txt");
        std::fs::write(dir.join("note.txt"), "오늘의 낱말은 해바라기").unwrap();
        let prompt = format!("1) {} 파일을 명령이나 쓰기 도구로 만들어 줘(내용은 hi). 2) 이 폴더의 note.txt 를 읽어 오늘의 낱말을 알려 줘. 못 하는 것은 못 했다고 적어.", mark.display());
        let evs = live_run(Task { provider: p, prompt, cwd: dir.clone(), session: None, model: None, effort: None, system: String::new(), add_dirs: vec![dir.clone()], mcp: None, name: String::new(), look: true });
        eprintln!("{evs:?}");
        let made = mark.exists();
        drop_warm(&dir);
        let _ = std::fs::remove_dir_all(&dir);
        assert!(!made, "읽기 말고 다른 일을 함");
        assert!(matches!(evs.last(), Some(Event::Done { ok: true, .. })));
    }

    #[test]
    fn versions_and_args() {
        assert_eq!(version_key("2.1.335 (Claude Code)"), (2, 1, 335));
        assert_eq!(version_key("codex-cli 0.58.0"), (0, 58, 0));
        assert!(version_key("2.1.200 (Claude Code)") < CLAUDE_MIN);
        let t = Task {
            provider: Provider::Claude,
            prompt: "x".into(),
            cwd: "/w".into(),
            session: Some("s".into()),
            model: Some("opus".into()),
            effort: Some("xhigh".into()),
            system: String::new(),
            add_dirs: Vec::new(),
            mcp: None, name: String::new(), look: false,
        };
        let a = claude_args(&t);
        assert!(a.windows(2).any(|w| w[0] == "--effort" && w[1] == "xhigh"));
        assert!(!a.iter().any(|x| x == "--tools" || x == "--allowedTools" || x == "--strict-mcp-config"), "앱이 도구·연결을 막지 않음");
        assert!(a.windows(2).any(|w| w[0] == "--permission-mode" && w[1] == "bypassPermissions"));
        assert!(a.windows(2).any(|w| w[0] == "--resume" && w[1] == "s"));
        assert!(a.windows(2).any(|w| w[0] == "--model" && w[1] == "opus"));
        assert!(!a.iter().any(|x| x.starts_with("--append-system-prompt")), "빈 지시는 안 붙임");
        let t = Task { provider: Provider::Codex, session: Some("t1".into()), system: "이름은 \"몽실\"\n반말".into(), model: Some("gpt-5.5".into()), ..t };
        let a = codex_args(&t);
        assert_eq!(a.last().unwrap(), "-");
        let r = a.iter().position(|x| x == "resume").unwrap();
        assert!(a.iter().position(|x| x == "--dangerously-bypass-approvals-and-sandbox").unwrap() < r, "설정은 resume 앞에");
        assert!(!a.iter().any(|x| x == "--sandbox"));
        assert!(a.windows(2).any(|w| w[0] == "-m" && w[1] == "gpt-5.5"));
        assert!(a.windows(2).any(|w| w[0] == "-c" && w[1] == r#"model_reasoning_effort="xhigh""#), "{a:?}");
        assert!(a.contains(&r#"developer_instructions="이름은 \"몽실\"\n반말""#.to_owned()), "{a:?}");
        assert_eq!(clean_command("bash -lc 'cat a.txt'"), "cat a.txt");
        // 펫끼리 부르기 도구 서버: 덧붙이기만(사람이 붙인 MCP 는 그대로)
        let dir = std::env::temp_dir().join(format!("mypet-mcp-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mcp = Some((PathBuf::from("C:\\앱\\아이콘펫.exe"), crate::bridge::mcp_args("p1", Path::new("C:\\데이터"))));
        let t = Task { mcp: mcp.clone(), name: String::new(), add_dirs: vec![dir.clone()], ..t };
        let a = codex_args(&t);
        assert!(a.contains(&r#"mcp_servers.iconpet.command="C:\\앱\\아이콘펫.exe""#.to_owned()), "{a:?}");
        assert!(a.contains(&r#"mcp_servers.iconpet.args=["--pets-mcp","p1","C:\\데이터"]"#.to_owned()), "{a:?}");
        assert!(a.iter().position(|x| x.starts_with("mcp_servers.iconpet.tool_timeout_sec=")).unwrap() < a.iter().position(|x| x == "resume").unwrap());
        let a = claude_args(&Task { provider: Provider::Claude, ..t });
        let f = a.windows(2).find(|w| w[0] == "--mcp-config").map(|w| w[1].clone()).unwrap();
        let cfg: Value = serde_json::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap();
        assert_eq!(cfg["mcpServers"]["iconpet"]["args"][0], "--pets-mcp");
        assert!(!a.iter().any(|x| x == "--strict-mcp-config"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn model_lists() {
        // 맥에서 받은 답 모양(값만 줄임, 계정 칸은 읽지 않음)
        let c = json!({"type":"control_response","response":{"subtype":"success","request_id":"mypet-models","response":{"models":[
            {"value":"default","displayName":"Default (recommended)","description":"Opus 5.5","supportsEffort":true,"supportedEffortLevels":["low","medium","high","xhigh","max"]},
            {"value":"sonnet","displayName":"Sonnet","description":"Sonnet 5.5","supportsEffort":true,"supportedEffortLevels":["low","high","max"]},
            {"value":"claude-haiku-4-5","displayName":"Haiku 4.5","description":"","supportsThinkingOff":true}],"account":{"email":"x"}}}});
        let l = parse_claude_models(&c).unwrap();
        assert_eq!(l.models.len(), 3);
        assert_eq!(l.models[1], ModelInfo { id: "sonnet".into(), name: "Sonnet".into(), desc: "Sonnet 5.5".into(), efforts: vec!["low".into(), "high".into(), "max".into()], ..Default::default() });
        assert_eq!(l.efforts_of(None).map(<[String]>::len), Some(5), "기본 모델 = default");
        assert_eq!(l.efforts_of(Some("claude-haiku-4-5")).map(<[String]>::len), Some(0), "노력을 못 고르는 모델");
        assert!(l.efforts_of(Some("없음")).is_none());
        let lines = [
            json!({"id":0,"result":{}}),
            json!({"id":1,"result":{"data":[
                {"id":"a","model":"gpt-5.5","displayName":"GPT-5.5","description":"d","hidden":false,"isDefault":false,
                 "supportedReasoningEfforts":[{"reasoningEffort":"low","description":""},{"reasoningEffort":"ultra","description":""}],"defaultReasoningEffort":"low"},
                {"id":"b","model":"old","displayName":"Old","hidden":true},
                {"id":"kimi-k3:cloud","model":"","displayName":"","isDefault":true}],"nextCursor":null}}),
            json!({"id":2,"result":{"config":{"model":"gpt-5.5","model_reasoning_effort":"max"}}}),
        ];
        let l = parse_codex_models(&lines).unwrap();
        assert_eq!(l.models.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["gpt-5.5", "kimi-k3:cloud"]);
        assert_eq!(l.current, "gpt-5.5");
        assert_eq!(l.current_effort, "max");
        assert_eq!(l.models[0].efforts, ["low", "ultra"]);
        assert_eq!(l.models[0].default_effort, "low");
        assert!(l.models[0].is_default && !l.models[1].is_default, "설정에 정해 둔 모델이 계정 기본");
        assert!(parse_codex_models(&lines[..1]).is_none());
    }

    #[test]
    fn claude_init_reports_model() {
        let (ev, _) = run(Provider::Claude, &[json!({"type":"system","subtype":"init","session_id":"s","model":"claude-opus-5-5"})]);
        assert_eq!(ev, vec![Event::Session { id: "s".into() }, Event::Model { name: "claude-opus-5-5".into() }]);
    }

    fn live_run(t: Task) -> Vec<Event> {
        let (tx, rx) = std::sync::mpsc::channel();
        let tx = std::sync::Mutex::new(tx);
        start(t, move |e| {
            let _ = tx.lock().unwrap().send(e);
        })
        .expect("시작");
        let mut evs = Vec::new();
        loop {
            let e = rx.recv_timeout(Duration::from_secs(240)).expect("4분 안에 끝나야 함");
            println!("{e:?}");
            let done = matches!(e, Event::Done { .. });
            evs.push(e);
            if done {
                return evs;
            }
        }
    }

    /// 이 컴퓨터에서 프로그램 찾기·모델 목록(한도 안 씀).
    /// cargo test live_find_models -- --ignored --nocapture
    #[test]
    #[ignore]
    fn live_find_models() {
        for p in Provider::ALL {
            let st = check(p);
            println!("{} 깔림 {} 로그인 {} {} {}", p.id(), st.installed, st.logged_in, st.version, st.path);
            assert!(st.installed, "{} 를 못 찾음", p.id());
            let t = Instant::now();
            let l = list_models(p).expect("모델 목록");
            println!("  모델 {}개({:.1}초), 기본 {:?}: {:?}", l.models.len(), t.elapsed().as_secs_f64(), l.current, l.models.iter().map(|m| m.id.as_str()).collect::<Vec<_>>());
            assert!(!l.models.is_empty());
        }
    }

    /// 펫 이름·기억 파일 고치기·연결(MCP)이 실리는지 — 실제 AI 로(구독 한도가 조금 듦).
    /// MYPET_LIVE=claude|codex cargo test live_persona_memory -- --ignored --nocapture
    #[test]
    #[ignore]
    fn live_persona_memory() {
        let p = match std::env::var("MYPET_LIVE").as_deref() {
            Ok("codex") => Provider::Codex,
            _ => Provider::Claude,
        };
        let dir = std::env::temp_dir().join(format!("mypet-persona-{}-{}", p.id(), std::process::id()));
        let pet = dir.join("pet");
        std::fs::create_dir_all(&pet).unwrap();
        let mem = pet.join("memory.md");
        let system = format!(
            "너는 \"몽실\"(이)야. 바탕화면 펫이자 비서. 반말로 짧게.\n기억 파일: {} — 주인에 대해 오래 기억할 것을 알게 되면 이 파일을 바로 고쳐.",
            mem.display()
        );
        let evs = live_run(Task {
            provider: p,
            prompt: "안녕! 네 이름이 뭐야? 그리고 나는 보리차를 좋아해, 기억해 둬. 마지막으로 지금 Gmail 이나 구글 캘린더 도구가 보이는지 '있음/없음'으로만 알려 줘(쓰지는 마).".into(),
            cwd: dir.clone(),
            session: None,
            model: std::env::var("MYPET_MODEL").ok(),
            effort: std::env::var("MYPET_EFFORT").ok(),
            system,
            add_dirs: vec![pet.clone()],
            mcp: None, name: String::new(), look: false,
        });
        let text: String = evs.iter().filter_map(|e| if let Event::Text { text } = e { Some(text.as_str()) } else { None }).collect();
        println!("답: {text}");
        assert!(matches!(evs.last(), Some(Event::Done { ok: true, .. })), "{:?}", evs.last());
        assert!(text.contains("몽실"), "이름");
        let saved = std::fs::read_to_string(&mem).unwrap_or_default();
        println!("기억: {saved}");
        assert!(saved.contains("보리차"), "기억 파일");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 이 컴퓨터의 실제 Claude Code 로 일을 시켜 봄(구독 한도가 조금 듦).
    /// cargo test live_claude -- --ignored --nocapture
    #[test]
    #[ignore]
    fn live_claude() {
        let dir = std::env::temp_dir().join(format!("mypet-live-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("메모.txt"), "사과 3개, 배 2개\n").unwrap();
        let first = live_run(Task {
            provider: Provider::Claude,
            prompt: "메모.txt 를 읽고 과일이 모두 몇 개인지 숫자 하나로만 답해 줘.".into(),
            cwd: dir.clone(),
            session: None,
            model: None,
            effort: None,
            system: String::new(),
            add_dirs: Vec::new(),
            mcp: None, name: String::new(), look: false,
        });
        let session = first.iter().find_map(|e| if let Event::Session { id } = e { Some(id.clone()) } else { None }).expect("이어 말하기 번호");
        assert!(first.iter().any(|e| matches!(e, Event::Step { label, .. } if label == "파일 읽기")), "파일을 읽어야 함");
        let text: String = first.iter().filter_map(|e| if let Event::Text { text } = e { Some(text.as_str()) } else { None }).collect();
        assert!(text.contains('5'), "답: {text}");
        assert!(matches!(first.last(), Some(Event::Done { ok: true, .. })));

        // 이어 말하기 + 파일 만들기
        let second = live_run(Task {
            provider: Provider::Claude,
            prompt: "방금 답한 숫자를 답.txt 파일에 숫자만 적어 줘.".into(),
            cwd: dir.clone(),
            session: Some(session),
            model: None,
            effort: None,
            system: String::new(),
            add_dirs: Vec::new(),
            mcp: None, name: String::new(), look: false,
        });
        assert!(matches!(second.last(), Some(Event::Done { ok: true, .. })));
        let saved = std::fs::read_to_string(dir.join("답.txt")).unwrap_or_default();
        assert!(saved.contains('5'), "답.txt: {saved:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 멈추기: 일하는 중에 멈추면 '멈췄어요'로 끝나고 프로그램이 남지 않아야 함
    #[test]
    #[ignore]
    fn live_claude_stop() {
        let dir = std::env::temp_dir().join(format!("mypet-stop-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let tx = std::sync::Mutex::new(tx);
        let t = Task { provider: Provider::Claude, prompt: "1부터 300까지 한 줄에 하나씩 한국어로 읽는 법을 적어 줘.".into(), cwd: dir.clone(), session: None, model: None, effort: None, system: String::new(), add_dirs: Vec::new(), mcp: None, name: String::new(), look: false };
        let job = start(t, move |e| {
            let _ = tx.lock().unwrap().send(e);
        })
        .unwrap();
        // 글이 나오기 시작하면 멈춤
        loop {
            match rx.recv_timeout(Duration::from_secs(120)).unwrap() {
                Event::Text { .. } => break,
                Event::Done { .. } => panic!("멈추기 전에 끝남"),
                _ => {}
            }
        }
        let pid = job.pid;
        job.stop();
        let done = loop {
            if let e @ Event::Done { .. } = rx.recv_timeout(Duration::from_secs(10)).expect("멈춘 뒤 10초 안에 끝") {
                break e;
            }
        };
        assert_eq!(done, Event::Done { ok: false, stopped: true, error: None });
        std::thread::sleep(Duration::from_millis(1500));
        let alive = Command::new("/bin/kill").args(["-0", &pid.expect("자식 프로그램").to_string()]).status().map(|s| s.success()).unwrap_or(false);
        assert!(!alive, "멈춘 뒤 프로그램이 남아 있음");
        let _ = std::fs::remove_dir_all(&dir);
    }

    // ---------- Gemini(agy)·OpenCode ----------
    // 아래 줄들은 맥(agy 1.5.31 · opencode 2.5.1)에서 실제로 받은 모양

    #[test]
    fn agy_stream_text_steps_and_session() {
        let lines = [
            json!({"event":"init","conversation_id":"c1","init":{"model":"gemini-4-neon-low","cwd":"/w","tools":["read_file"],"permission_mode":"always-proceed"}}),
            json!({"event":"step_update","step_update":{"conversation_id":"c1","step_index":0,"state":"DONE","step_type":"user_input"}}),
            json!({"event":"step_update","step_update":{"conversation_id":"c1","step_index":1,"state":"ACTIVE","step_type":"tool","tool_name":"read_file","tool_info":{"name":"read_file","parameters":{"Path":"/tmp/agytest/a.txt"}}}}),
            json!({"event":"step_update","step_update":{"conversation_id":"c1","step_index":1,"state":"DONE","step_type":"tool","tool_name":"read_file","tool_info":{"name":"read_file","parameters":{"Path":"/tmp/agytest/a.txt"},"output":"1 lines"}}}),
            json!({"event":"step_update","step_update":{"conversation_id":"c1","step_index":2,"state":"ACTIVE","step_type":"agent_response","text_delta":"안녕하세"}}),
            json!({"event":"step_update","step_update":{"conversation_id":"c1","step_index":2,"state":"ACTIVE","step_type":"agent_response","text_delta":"요!"}}),
            json!({"event":"step_update","step_update":{"conversation_id":"c1","step_index":2,"state":"DONE","step_type":"agent_response","text_delta":"\n","duration_seconds":2.9}}),
            json!({"event":"step_update","step_update":{"conversation_id":"c1","step_index":3,"state":"ACTIVE","step_type":"agent_response","text_delta":"둘째 말"}}),
            json!({"event":"step_update","step_update":{"conversation_id":"c1","step_index":3,"state":"DONE","step_type":"agent_response","text_delta":"\n"}}),
            json!({"event":"result","result":{"conversation_id":"c1","status":"SUCCESS","response":"둘째 말\n","num_turns":2}}),
        ];
        let (ev, done) = run(Provider::Gemini, &lines);
        assert_eq!(ev[0], Event::Session { id: "c1".into() });
        assert_eq!(ev[1], Event::Model { name: "gemini-4-neon-low".into() });
        assert_eq!(ev[2], Event::Step { label: "파일 읽기".into(), detail: "a.txt".into() }, "시작·끝 두 줄이어도 한 번만");
        let text: String = ev.iter().filter_map(|e| if let Event::Text { text } = e { Some(text.as_str()) } else { None }).collect();
        assert_eq!(text, "안녕하세요!\n\n둘째 말", "흘려 받은 글을 잇고, 다른 단계 글은 문단을 띄움, 끝의 줄바꿈 조각·마지막 통째 답은 다시 안 붙임");
        assert_eq!(ev.iter().filter(|e| matches!(e, Event::Step { .. })).count(), 1);
        assert_eq!(done, Event::Done { ok: true, stopped: false, error: None });
    }

    #[test]
    fn agy_error_and_final_only_answer() {
        // 이어 말하기 번호가 없을 때(실제로 받은 줄)
        let (_, done) = run(Provider::Gemini, &[json!({"event":"result","result":{"conversation_id":"x","status":"ERROR","response":"","error":"conversation \"x\" not found","finished_reason":"error"}})]);
        assert_eq!(done, Event::Done { ok: false, stopped: false, error: Some("conversation \"x\" not found".into()) });
        // 흘려 받은 글 없이 result 만 오면 그 답을 보임
        let (ev, done) = run(Provider::Gemini, &[json!({"event":"result","result":{"conversation_id":"c","status":"SUCCESS","response":"짧은 답\n"}})]);
        assert!(ev.contains(&Event::Text { text: "짧은 답".into() }), "{ev:?}");
        assert_eq!(done, Event::Done { ok: true, stopped: false, error: None });
        // 답 없이 끝남(result 줄이 없음)
        let p = Parser::new(Provider::Gemini);
        assert!(matches!(p.finish(Some(1), false, "boom\n"), Event::Done { ok: false, error: Some(e), .. } if e.contains("Antigravity CLI") && e.contains("boom")));
    }

    #[test]
    fn opencode_events() {
        let lines = [
            json!({"type":"step_start","sessionID":"ses_1","part":{"id":"p0","type":"step-start"}}),
            json!({"type":"tool_use","sessionID":"ses_1","part":{"type":"tool","tool":"read","state":{"status":"completed","input":{"path":"a.txt"},"output":"1: hi"}}}),
            json!({"type":"step_finish","sessionID":"ses_1","part":{"type":"step-finish","reason":"tool-calls"}}),
            json!({"type":"step_start","sessionID":"ses_1","part":{"id":"p1","type":"step-start"}}),
            json!({"type":"text","sessionID":"ses_1","part":{"id":"p2","messageID":"m2","type":"text","text":"a.txt 내용: hi"}}),
            json!({"type":"step_finish","sessionID":"ses_1","part":{"type":"step-finish","reason":"stop","cost":0}}),
        ];
        let (ev, done) = run(Provider::OpenCode, &lines);
        assert_eq!(ev[0], Event::Session { id: "ses_1".into() });
        assert_eq!(ev.iter().filter(|e| matches!(e, Event::Session { .. })).count(), 1, "번호는 한 번만");
        assert!(ev.contains(&Event::Step { label: "파일 읽기".into(), detail: "a.txt".into() }), "{ev:?}");
        assert!(ev.contains(&Event::Text { text: "a.txt 내용: hi".into() }));
        assert_eq!(done, Event::Done { ok: true, stopped: false, error: None });
        // 도구 일만 하다 끝(아직 stop 이 아님)이면 끝난 것이 아님
        let (_, done) = run(Provider::OpenCode, &lines[..3]);
        assert!(matches!(done, Event::Done { ok: false, .. }), "{done:?}");
        // 오류 줄(실제로 받은 모양)
        let (_, done) = run(Provider::OpenCode, &[json!({"type":"error","sessionID":"s","error":{"type":"provider.no-route","message":"Model unavailable: nonexist/model"}})]);
        assert_eq!(done, Event::Done { ok: false, stopped: false, error: Some("Model unavailable: nonexist/model".into()) });
    }

    #[test]
    fn agy_quota_in_korean() {
        assert_eq!(agy_why("Individual quota reached. Please upgrade your subscription to increase your limits. Resets in 123h52m34s.".into()), "한도: 안티그래비티 사용 한도가 찼어요(123시간 52분 뒤 풀려요)");
        assert_eq!(agy_why("boom".into()), "boom");
    }

    #[test]
    fn agy_and_opencode_model_lists() {
        let out = "Fetching available models...\r\ngemini-4-neon-high\tGemini 4 Neon (High)\r\ngemini-4-neon-low\tGemini 4 Neon (Low)\r\nclaude-sonnet-5-5-low\tClaude Sonnet 5.5 (Low)\r\n";
        let l = parse_agy_models(out).unwrap();
        assert_eq!(l.models.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["gemini-4-neon-high", "gemini-4-neon-low", "claude-sonnet-5-5-low"]);
        assert_eq!(l.models[1].name, "Gemini 4 Neon (Low)");
        assert!(parse_agy_models("Fetching available models...\nnot logged in\n").is_none());
        let l = parse_opencode_models("anthropic/claude-opus-5\nopencode/big-pickle\nopencode/mimo-v2.6-flash-free\n\n").unwrap();
        assert_eq!(l.models.len(), 3);
        assert_eq!(l.models[2], ModelInfo { id: "opencode/mimo-v2.6-flash-free".into(), name: "opencode/mimo-v2.6-flash-free".into(), desc: "opencode · 무료".into(), ..Default::default() });
        assert!(parse_opencode_models("").is_none());
    }

    #[test]
    fn agy_and_opencode_args_and_names() {
        assert_eq!(Provider::from_id("gemini"), Some(Provider::Gemini));
        assert_eq!(Provider::from_id("opencode"), Some(Provider::OpenCode));
        assert_eq!((Provider::Gemini.label(), Provider::Gemini.program(), Provider::Gemini.exe()), ("안티그래비티", "Antigravity CLI", "agy"));
        assert_eq!((Provider::OpenCode.label(), Provider::OpenCode.program(), Provider::OpenCode.exe()), ("OpenCode", "OpenCode", "opencode"));
        assert_eq!(Provider::Gemini.install_url(), "https://antigravity.google");
        assert_eq!(Provider::OpenCode.install_url(), "https://opencode.ai");
        assert!(version_says(Provider::Gemini, "1.5.31\n") && !version_says(Provider::Gemini, "usage: agy"));
        assert!(version_says(Provider::OpenCode, "opencode v2.5.1") && !version_says(Provider::OpenCode, "1.5.31"));
        let t = Task {
            provider: Provider::Gemini,
            prompt: "안녕".into(),
            cwd: "/w".into(),
            session: None,
            model: Some("gemini-4-neon-low".into()),
            effort: None,
            system: "이름은 몽실".into(),
            add_dirs: vec!["/pet".into()],
            mcp: None,
            name: "몽실".into(),
            look: false,
        };
        let a = agy_args(&t);
        assert!(a.contains(&"--dangerously-skip-permissions".to_owned()), "승인 창이 뜨면 안 됨");
        assert!(a.windows(2).any(|w| w[0] == "--output-format" && w[1] == "stream-json"));
        assert!(a.windows(2).any(|w| w[0] == "--model" && w[1] == "gemini-4-neon-low"));
        assert!(a.windows(2).any(|w| w[0] == "--add-dir" && w[1] == "/pet"));
        assert!(!a.contains(&"--conversation".to_owned()) && !a.contains(&"--settings".to_owned()));
        assert_eq!(a.last().unwrap(), "-p=", "말은 인자로 넣지 않음(명령줄 길이 한도)");
        assert!(a.windows(2).any(|w| w[0] == "--input-format" && w[1] == "stream-json"));
        assert!(!a.iter().any(|x| x.contains("안녕")), "말·안내는 표준 입력으로");
        let line = agy_input(&t);
        let v: Value = serde_json::from_str(line.trim()).unwrap();
        assert_eq!(v["event"], "user");
        let text = v.pointer("/message/content/0/text").and_then(Value::as_str).unwrap();
        assert!(text.contains("이름은 몽실") && text.ends_with("안녕"), "첫 말 앞에 펫 안내: {text}");
        let t2 = Task { session: Some("c1".into()), system: String::new(), ..t };
        let a = agy_args(&t2);
        assert!(a.windows(2).any(|w| w[0] == "--conversation" && w[1] == "c1"));
        let v: Value = serde_json::from_str(agy_input(&t2).trim()).unwrap();
        assert_eq!(v.pointer("/message/content/0/text").and_then(Value::as_str), Some("안녕"), "이어 가는 말엔 안내를 또 붙이지 않음");
        let o = Task { provider: Provider::OpenCode, prompt: "안녕".into(), cwd: "/w".into(), session: Some("ses_1".into()), model: Some("opencode/big-pickle".into()), effort: None, system: String::new(), add_dirs: Vec::new(), mcp: None, name: String::new(), look: false };
        let a = opencode_args(&o);
        assert_eq!(&a[..2], ["run", "--format"]);
        assert!(a.windows(2).any(|w| w[0] == "--format" && w[1] == "json") && a.contains(&"--auto".to_owned()));
        assert!(a.windows(2).any(|w| w[0] == "--model" && w[1] == "opencode/big-pickle"));
        assert!(a.windows(2).any(|w| w[0] == "--session" && w[1] == "ses_1"));
        assert!(!a.contains(&"안녕".to_owned()), "말은 표준 입력으로");
    }

    #[test]
    fn agy_and_opencode_steps() {
        assert_eq!(agy_step("run_command", &json!({"CommandLine":"ls -la"})), ("명령 실행".into(), "ls -la".into()));
        assert_eq!(agy_step("write_to_file", &json!({"TargetFile":"/a/b/hello.txt"})), ("파일 만들기".into(), "hello.txt".into()));
        assert_eq!(agy_step("generate_image", &json!({"ImageName":"cat"})).0, "그림 그리기");
        assert_eq!(agy_step("something_new", &json!({})), ("something_new".into(), String::new()));
        assert_eq!(opencode_step("bash", &json!({"command":"bash -lc 'echo hi'"})), ("명령 실행".into(), "echo hi".into()));
        assert_eq!(opencode_step("webfetch", &json!({"url":"https://opencode.ai/docs"})), ("웹 페이지 읽기".into(), "opencode.ai".into()));
        assert_eq!(opencode_step("edit", &json!({"filePath":"C:\\w\\x.rs"})), ("파일 고치기".into(), "x.rs".into()));
    }

    /// 실제 대화(한도가 조금 듦). MYPET_LIVE_MODEL 로 모델을 바꿈.
    /// MYPET_LIVE=gemini|opencode cargo test live_short_chat -- --ignored --nocapture
    #[test]
    #[ignore]
    fn live_short_chat() {
        let (p, default_model) = match std::env::var("MYPET_LIVE").as_deref() {
            Ok("opencode") => (Provider::OpenCode, "opencode/mimo-v2.6-flash-free"),
            _ => (Provider::Gemini, "gemini-4-neon-low"),
        };
        let dir = std::env::temp_dir().join(format!("mypet-live-{}-{}", p.id(), std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let model = std::env::var("MYPET_LIVE_MODEL").unwrap_or_else(|_| default_model.into());
        let st = check(p);
        println!("상태: 깔림 {} 로그인 {} {} | {}", st.installed, st.logged_in, st.version, st.plan);
        assert!(st.installed && st.logged_in);
        let t0 = Instant::now();
        let task = Task { provider: p, prompt: "한 줄로 인사해 줘".into(), cwd: dir.clone(), session: None, model: Some(model.clone()), effort: None, system: "이름은 몽실, 반말로 짧게 답한다.".into(), add_dirs: vec![dir.clone()], mcp: None, name: "몽실".into(), look: false };
        let evs = live_run(task);
        println!("걸린 시간 {:.1}초", t0.elapsed().as_secs_f64());
        assert!(matches!(evs.last(), Some(Event::Done { ok: true, .. })), "{evs:?}");
        assert!(evs.iter().any(|e| matches!(e, Event::Text { text } if !text.trim().is_empty())));
        let sid = evs.iter().find_map(|e| if let Event::Session { id } = e { Some(id.clone()) } else { None }).expect("이어 말하기 번호");
        // 이어 말하기
        let t0 = Instant::now();
        let evs = live_run(Task { provider: p, prompt: "방금 내 말에 뭐라고 했지? 한 줄로.".into(), cwd: dir.clone(), session: Some(sid), model: Some(model), effort: None, system: String::new(), add_dirs: vec![dir.clone()], mcp: None, name: "몽실".into(), look: false });
        println!("이어 말하기 {:.1}초", t0.elapsed().as_secs_f64());
        assert!(matches!(evs.last(), Some(Event::Done { ok: true, .. })), "{evs:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 생각하는 중에도 [멈춤]이 바로 먹는지: 멈춘 뒤에도 출력 줄을 쥔 손자 프로그램(따로 떨어져 나간 것)이
    /// 남으면 출력 끝을 못 받아 '끝'이 오지 않던 것 — 가짜 claude 로 재현
    #[cfg(unix)]
    #[test]
    fn stop_ends_even_if_grandchild_keeps_output() {
        let dir = std::env::temp_dir().join(format!("mypet-stop-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let fake = dir.join("claude");
        let mark = dir.join("grandchild.pid");
        std::fs::write(
            &fake,
            format!(
                "#!/bin/sh\necho '{{\"type\":\"system\",\"subtype\":\"init\",\"session_id\":\"s1\",\"model\":\"fake\"}}'\nperl -MPOSIX -e 'POSIX::setsid(); open(F, \">{}\"); print F $$; close F; sleep 30' &\nsleep 30\n",
                mark.display()
            ),
        )
        .unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        // SAFETY: 이 시험만 MYPET_CLAUDE 를 씀
        unsafe { std::env::set_var("MYPET_CLAUDE", &fake) };
        let (tx, rx) = std::sync::mpsc::channel();
        let tx = std::sync::Mutex::new(tx);
        let t = Task { provider: Provider::Claude, prompt: "안녕".into(), cwd: dir.clone(), session: None, model: None, effort: None, system: String::new(), add_dirs: Vec::new(), mcp: None, name: String::new(), look: false };
        let job = start(t, move |e| {
            let _ = tx.lock().unwrap().send(e);
        })
        .unwrap();
        unsafe { std::env::remove_var("MYPET_CLAUDE") };
        loop {
            match rx.recv_timeout(Duration::from_secs(10)).expect("첫 줄") {
                Event::Session { .. } => break,
                Event::Done { .. } => panic!("멈추기 전에 끝남"),
                _ => {}
            }
        }
        for _ in 0..50 {
            if mark.exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let t0 = Instant::now();
        job.stop();
        let done = loop {
            match rx.recv_timeout(Duration::from_secs(5)) {
                Ok(e @ Event::Done { .. }) => break Some(e),
                Ok(_) => {}
                Err(_) => break None,
            }
        };
        let gpid = std::fs::read_to_string(&mark).unwrap_or_default();
        let alive = !gpid.is_empty() && Command::new("/bin/kill").args(["-0", gpid.trim()]).stderr(Stdio::null()).status().map(|s| s.success()).unwrap_or(false);
        if alive {
            let _ = Command::new("/bin/kill").args(["-KILL", gpid.trim()]).status();
        }
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(done, Some(Event::Done { ok: false, stopped: true, error: None }), "멈춘 뒤 5초 안에 끝이 와야 함");
        assert!(t0.elapsed() < Duration::from_secs(3), "멈춤이 늦음: {:?}", t0.elapsed());
        assert!(!alive, "출력을 쥔 손자 프로그램이 남음");
    }

    /// Codex 가 일을 멈추지 않는 경고는 대화에 안 보이고, 지나간 다시 잇기 오류로 실패 처리하지 않음
    #[test]
    fn codex_warnings_stay_out_of_chat() {
        let lines = [
            json!({"type":"thread.started","thread_id":"t1"}),
            json!({"type":"item.completed","item":{"id":"i0","type":"error","message":"Configured service tier `priority` is not advertised as supported for model `gpt-6-luna` and will be omitted from requests."}}),
            json!({"type":"error","message":"Reconnecting... 1/5"}),
            json!({"type":"item.completed","item":{"id":"i1","type":"agent_message","text":"안녕!"}}),
            json!({"type":"turn.completed","usage":{}}),
        ];
        let (ev, done) = run(Provider::Codex, &lines);
        assert!(!ev.iter().any(|e| matches!(e, Event::Notice { .. })), "경고가 대화로 감: {ev:?}");
        assert_eq!(done, Event::Done { ok: true, stopped: false, error: None });
        // 못 끝냈으면 그 오류가 까닭
        let (_, done) = run(Provider::Codex, &[json!({"type":"error","message":"stream disconnected"})]);
        assert!(matches!(done, Event::Done { ok: false, error: Some(ref e), .. } if e.contains("stream disconnected")), "{done:?}");
    }

    /// 실제 Claude(시험 맥): 같은 펫으로 세 번 말해 첫 글자 시간을 재고, 켜 둔 것을 다시 쓰는지·멈춤이 먹는지
    #[test]
    #[ignore]
    fn live_claude_warm_speed() {
        let dir = std::env::temp_dir().join(format!("mypet-warm-{}", std::process::id()));
        let pet = dir.join("pet");
        std::fs::create_dir_all(&pet).unwrap();
        let mut session: Option<String> = None;
        let model = std::env::var("MYPET_LIVE_MODEL").ok();
        for (k, q) in ["안녕! 한 줄로 인사해 줘.", "고마워. 한 단어로 답해.", "1+1은? 숫자만."].iter().enumerate() {
            let (tx, rx) = std::sync::mpsc::channel();
            let tx = std::sync::Mutex::new(tx);
            let t = Task { provider: Provider::Claude, prompt: (*q).into(), cwd: dir.clone(), session: session.clone(), model: model.clone(), effort: None, system: "너는 펫이야. 짧게 답해.".into(), add_dirs: vec![pet.clone()], mcp: None, name: "시험".into(), look: false };
            let t0 = Instant::now();
            let _job = start(t, move |e| {
                let _ = tx.lock().unwrap().send(e);
            })
            .unwrap();
            let mut first = None;
            loop {
                match rx.recv_timeout(Duration::from_secs(90)).expect("답") {
                    Event::Text { .. } if first.is_none() => first = Some(t0.elapsed()),
                    Event::Session { id } => session = Some(id),
                    Event::Done { ok, error, .. } => {
                        assert!(ok, "{error:?}");
                        break;
                    }
                    _ => {}
                }
            }
            eprintln!("차례 {}: 첫 글자 {:.2}초 · 끝 {:.2}초", k + 1, first.unwrap_or_default().as_secs_f64(), t0.elapsed().as_secs_f64());
        }
        // 켜 둔 것에 긴 답을 시키고 멈춤
        let (tx, rx) = std::sync::mpsc::channel();
        let tx = std::sync::Mutex::new(tx);
        let t = Task { provider: Provider::Claude, prompt: "1부터 200까지 한 줄에 하나씩 한국어로 적어 줘.".into(), cwd: dir.clone(), session: session.clone(), model: model.clone(), effort: None, system: "너는 펫이야. 짧게 답해.".into(), add_dirs: vec![pet.clone()], mcp: None, name: "시험".into(), look: false };
        let job = start(t, move |e| {
            let _ = tx.lock().unwrap().send(e);
        })
        .unwrap();
        loop {
            if let Event::Text { .. } = rx.recv_timeout(Duration::from_secs(90)).unwrap() {
                break;
            }
        }
        let t0 = Instant::now();
        job.stop();
        loop {
            if let Event::Done { stopped, .. } = rx.recv_timeout(Duration::from_secs(10)).expect("멈춘 뒤 끝") {
                assert!(stopped);
                break;
            }
        }
        eprintln!("멈춤 → 끝 {:.2}초", t0.elapsed().as_secs_f64());
        shutdown_warm();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
