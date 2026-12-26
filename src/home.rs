//! 아이콘펫 폴더 한 곳 — 프로그램(윈도우)과 모든 자료가 여기 하나에 — 어디에 두는지 사람이 정하고,
//! 지울 때 남는 것이 없고, 펫 이름으로 정리되게.
//!
//! ```text
//! <IconPet>                    윈도우: 설치할 때 고름(기본 C:\IconPet) · 맥: 문서/IconPet
//! ├─ IconPet.exe                프로그램(윈도우만 — 맥은 응용 프로그램 폴더의 mypet.app)
//! ├─ Uninstall IconPet.exe      지우기(윈도우만 — IconPet.exe 와 같은 파일, 이름으로 지우기로 돎)
//! ├─ Pets/                      펫 자료(설정 › 펫 자료 위치에서 다른 곳으로 옮길 수 있음)
//! │  ├─ <펫 이름>/              펫 하나(대화·기억·회고) — 속 번호는 pet.json 에(이름을 바꾸면 폴더 이름도 따라감)
//! │  ├─ Characters/<캐릭터 이름>/  넣은·만든 캐릭터 그림 — 속 번호는 char.json 의 "id"
//! │  ├─ Deleted Pets/  ·  Deleted Characters/
//! └─ Data/                      설정·기록·웹뷰·목소리 모델·공방 등(앱이 쓰는 것)
//! ```
//! 폴더 이름은 영어. 0.9.73 까지의 한글 이름(아이콘펫·앱 자료·펫·캐릭터·지운 펫·지운 그림)은
//! 켤 때 한 번 이름만 바꾼다(`upgrade_names` — 같은 자리라 바로 끝남). 못 바꾸면 예전 이름 그대로 쓰고 다음에 켤 때 다시(`data_in`·`pick`).
//! 예전 자리(윈도우 `%LOCALAPPDATA%\mypet`, 맥 `~/Library/Application Support/mypet`)는 켤 때 이리로 옮기고(`migrate`),
//! 다 옮겨진 것을 센 뒤에만 지운다(`finish_legacy`). 이름이 바뀌어도 펫·캐릭터는 속 번호로 이어지므로 앱 안 연결(설정·공방·공유)은 끊기지 않는다.

use crate::config::{log, make_dir, now_secs, write_atomic};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, RwLock};

/// 보이는 폴더 이름(영어)
pub const ROOT_NAME: &str = "IconPet";
pub const APP_DATA: &str = "Data";
pub const PETS: &str = "Pets";
pub const CHARS: &str = "Characters";
pub const GONE_PETS: &str = "Deleted Pets";
pub const GONE_CHARS: &str = "Deleted Characters";
/// 펫 자료 폴더를 다른 곳으로 옮길 때 그 안에 만드는 폴더 이름
pub const PETS_ELSEWHERE: &str = "IconPet Pets";
/// 예전 자리에서 옮긴 기록(Data 안)
pub const MOVED_FILE: &str = "moved.json";
/// 0.9.73 까지의 한글 이름 — 켤 때 위 이름으로 바꿈(upgrade_names). 바꾸기 전·못 바꾼 동안은 이 이름 그대로 씀
pub const OLD_ROOT_NAME: &str = "아이콘펫";
pub const OLD_APP_DATA: &str = "앱 자료";
pub const OLD_PETS: &str = "펫";
pub const OLD_CHARS: &str = "캐릭터";
pub const OLD_GONE_PETS: &str = "지운 펫";
pub const OLD_GONE_CHARS: &str = "지운 그림";
const OLD_PETS_ELSEWHERE: &str = "아이콘펫 펫";
const OLD_MOVED_FILE: &str = "옮겨 옴.json";
/// 펫 자료 폴더 안의 정해진 이름(펫 폴더가 아님) — 새·예전 이름 모두
const RESERVED: [&str; 6] = [CHARS, GONE_PETS, GONE_CHARS, OLD_CHARS, OLD_GONE_PETS, OLD_GONE_CHARS];
/// 펫 폴더 안의 속 번호 파일
const PET_FILE: &str = "pet.json";
/// 예전 자리에서 옮기지 않는 것(예전 exe 자리·잠금·임시 받기 — 예전 자리를 지울 때 같이 사라짐)
const LEGACY_SKIP: [&str; 4] = ["app", "mypet.lock", "mypet.port", "update"];

static ROOT: OnceLock<PathBuf> = OnceLock::new();
/// 펫 자료 자리(설정 pets_home — 없으면 <아이콘펫 폴더>/펫)
static PETS_HOME: RwLock<Option<PathBuf>> = RwLock::new(None);

/// 개발·시험 실행(MYPET_DATA_DIR 가 아이콘펫 폴더 자리) — 설치·옮기기 창을 띄우지 않음
pub fn dev() -> bool {
    std::env::var_os("MYPET_DATA_DIR").is_some()
}

/// 아이콘펫 폴더. 켤 때 정한 것(set_root)이 있으면 그것, 아니면 찾음(자식 프로그램 — 목소리 일꾼·펫끼리 부르기 — 도 같은 자리)
pub fn root() -> PathBuf {
    ROOT.get_or_init(find_root).clone()
}

/// 켤 때 한 번 정함 → 이미 다른 자리로 정해졌으면 false
pub fn set_root(p: PathBuf) -> bool {
    ROOT.set(p.clone()).is_ok() || ROOT.get() == Some(&p)
}

pub fn root_known() -> bool {
    ROOT.get().is_some()
}

/// 이 폴더가 아이콘펫 폴더인가 — Data(예전 이름 '앱 자료' 도)가 있고 그 안에 아이콘펫이 남긴 파일이 있음.
/// 'Data' 는 흔한 이름이라 이름만 보면 안 됨: 사람 파일이 든 폴더(내려받기 폴더 등)를 설치 자리로 알면 지우기가 그 폴더를 건드림
pub fn is_root(p: &Path) -> bool {
    let d = p.join(APP_DATA);
    p.join(OLD_APP_DATA).is_dir()
        || ["mypet.lock", "iconpet.log", "mypet.log", "IconPet.ico"].iter().any(|f| d.join(f).is_file())
        || fs::read(d.join("settings.json")).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).is_some_and(|v| v["pets"].is_array())
}

/// dir 안의 그 폴더 — 새 이름이 있으면 새 이름, 예전 이름만 있으면 예전 이름(아직 못 바꿈), 둘 다 없으면 새 이름
fn pick(dir: &Path, new: &str, old: &str) -> PathBuf {
    let n = dir.join(new);
    if n.exists() {
        return n;
    }
    let o = dir.join(old);
    if o.is_dir() { o } else { n }
}

/// 그 아이콘펫 폴더의 앱 자료(Data, 예전 이름이면 그대로)
pub fn data_in(root: &Path) -> PathBuf {
    pick(root, APP_DATA, OLD_APP_DATA)
}

fn find_root() -> PathBuf {
    if let Some(d) = std::env::var_os("MYPET_DATA_DIR") {
        return PathBuf::from(d);
    }
    // 시험(cargo test)은 사람의 진짜 펫 폴더를 읽지도 만들지도 않음
    if cfg!(test) {
        return std::env::temp_dir().join(format!("mypet-test-{}", std::process::id()));
    }
    #[cfg(windows)]
    {
        if let Some(here) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)).filter(|p| is_root(p)) {
            return here;
        }
        if let Some(p) = crate::platform::installed_root().filter(|p| is_root(p)) {
            return p;
        }
        default_root()
    }
    #[cfg(not(windows))]
    {
        mac_roots().into_iter().find(|p| is_root(p)).unwrap_or_else(default_root)
    }
}

/// 처음 자리 — 윈도우 C:\IconPet(관리자 권한 없이 만들 수 있음), 맥 문서/IconPet
pub fn default_root() -> PathBuf {
    default_root_named(ROOT_NAME)
}

fn default_root_named(name: &str) -> PathBuf {
    #[cfg(windows)]
    {
        let drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
        PathBuf::from(format!("{drive}\\")).join(name)
    }
    #[cfg(not(windows))]
    {
        crate::config::documents_dir().join(name)
    }
}

/// 앱이 기본으로 정한 자리들(이름 name) — 기본 자리, 거기에 못 쓸 때의 집/이름(윈도우 설치 창·맥 모두)
fn default_roots_named(name: &str) -> Vec<PathBuf> {
    let mut v = vec![default_root_named(name)];
    if let Some(h) = crate::config::home() {
        v.push(h.join(name));
    }
    v
}

/// 예전 한글 이름의 기본 자리(C:\아이콘펫·집\아이콘펫 / 문서/아이콘펫·집/아이콘펫)면 → 바꿀 영어 이름 자리.
/// 사람이 설치할 때 다른 곳을 골랐으면 None(그 자리는 그대로)
pub fn english_root_for(root: &Path) -> Option<PathBuf> {
    let olds = default_roots_named(OLD_ROOT_NAME);
    let news = default_roots_named(ROOT_NAME);
    olds.iter().position(|o| same_path(o, root)).map(|i| news[i].clone())
}

/// 맥 아이콘펫 폴더 후보 — 문서/IconPet, 문서에 못 쓰면(개인 정보 보호에서 막음) 집/IconPet
#[cfg(not(windows))]
pub fn mac_roots() -> Vec<PathBuf> {
    default_roots_named(ROOT_NAME)
}

/// 앱이 쓰는 자료(설정·기록·웹뷰·모델·공방) — 개발 실행도 같은 꼴
pub fn data_dir() -> PathBuf {
    let d = data_in(&root());
    static MADE: OnceLock<()> = OnceLock::new();
    MADE.get_or_init(|| {
        let _ = fs::create_dir_all(&d);
        #[cfg(unix)]
        close_to_others(std::slice::from_ref(&d));
    });
    d
}

/// 펫 자료 자리 — 설정의 pets_home(사람이 옮긴 곳), 없으면 <아이콘펫 폴더>/Pets
pub fn pets_home() -> PathBuf {
    if let Some(p) = PETS_HOME.read().ok().and_then(|g| g.clone()) {
        return p;
    }
    let set = fs::read(data_dir().join("settings.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .and_then(|v| v["pets_home"].as_str().map(PathBuf::from))
        .filter(|p| !p.as_os_str().is_empty());
    let p = set.unwrap_or_else(default_pets_home);
    if let Ok(mut g) = PETS_HOME.write() {
        *g = Some(p.clone());
    }
    p
}

pub fn default_pets_home() -> PathBuf {
    pick(&root(), PETS, OLD_PETS)
}

/// 펫 자료 자리를 바꿈(옮긴 뒤) — 펫 폴더 기억도 새로
pub fn set_pets_home(p: PathBuf) {
    if let Ok(mut g) = PETS_HOME.write() {
        *g = Some(p);
    }
    if let Ok(mut g) = PET_DIRS.lock() {
        *g = None;
    }
}

pub fn chars_root() -> PathBuf {
    pick(&pets_home(), CHARS, OLD_CHARS)
}

pub fn gone_pets() -> PathBuf {
    pick(&pets_home(), GONE_PETS, OLD_GONE_PETS)
}

pub fn gone_chars() -> PathBuf {
    pick(&pets_home(), GONE_CHARS, OLD_GONE_CHARS)
}

/// 예전 자료 자리(0.9.65 까지) — 윈도우 %LOCALAPPDATA%\mypet, 맥 ~/Library/Application Support/mypet
pub fn legacy_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(target_os = "macos")]
    let base = crate::config::home().map(|h| h.join("Library/Application Support"));
    #[cfg(not(any(windows, target_os = "macos")))]
    let base = crate::config::home().map(|h| h.join(".config"));
    base.map(|b| b.join(crate::config::APP_NAME))
}

/// 예전 꼴 자료가 있는가(설정·펫·캐릭터 중 하나라도) — 개발 실행은 아이콘펫 폴더 자신이 예전 꼴일 수 있음
pub fn has_legacy(dir: &Path) -> bool {
    ["settings.json", "pets", "characters"].iter().any(|n| dir.join(n).exists())
}

// ---------------------------------------------------------------- 이름

/// 폴더 이름으로 쓸 수 있게 — 윈도우가 막는 글자·이름을 빼고 길이를 줄임(빈 것은 "펫")
pub fn safe_name(s: &str) -> String {
    let mut n: String = s.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '_' } else { c }).collect();
    n = n.trim().trim_end_matches(['.', ' ']).trim_start_matches('.').trim().to_owned();
    n = n.chars().take(60).collect::<String>().trim_end_matches(['.', ' ']).to_owned(); // 자른 끝이 점·빈칸이면 윈도우가 떼어 다른 이름이 됨
    let upper = n.to_ascii_uppercase();
    let stem = upper.split('.').next().unwrap_or("");
    let reserved = ["CON", "PRN", "AUX", "NUL"].contains(&stem) || ((stem.starts_with("COM") || stem.starts_with("LPT")) && stem.len() == 4 && stem.as_bytes()[3].is_ascii_digit());
    if n.is_empty() {
        "펫".into()
    } else if reserved {
        format!("{n}_")
    } else {
        n
    }
}

/// dir 안에서 겹치지 않는 이름 자리 — "판다", 있으면 "판다 2", "판다 3" …(except 는 자기 자리라 겹쳐도 됨). 펫 자료 폴더의 정해진 이름(캐릭터·지운 펫·지운 그림)도 피함
pub fn unique_in(dir: &Path, name: &str, except: Option<&Path>) -> PathBuf {
    let base = safe_name(name);
    let taken = |n: &str| {
        let p = dir.join(n);
        let reserved = RESERVED.contains(&n);
        let exists = p.exists() || dir_has_ci(dir, n);
        (reserved || exists) && except.is_none_or(|e| reserved || !same_path(e, &p))
    };
    if !taken(&base) {
        return dir.join(base);
    }
    (2..).map(|i| format!("{base} {i}")).find(|n| !taken(n)).map(|n| dir.join(n)).unwrap_or_else(|| dir.join(base))
}

/// 대소문자만 다른 이름이 이미 있는가(윈도우·맥 기본 파일 시스템은 같은 이름으로 봄)
fn dir_has_ci(dir: &Path, name: &str) -> bool {
    let low = name.to_lowercase();
    fs::read_dir(dir).map(|rd| rd.flatten().any(|e| e.file_name().to_string_lossy().to_lowercase() == low)).unwrap_or(false)
}

fn same_path(a: &Path, b: &Path) -> bool {
    a == b || a.to_string_lossy().to_lowercase() == b.to_string_lossy().to_lowercase()
}

/// 폴더 이름이 그 이름에 맞는가("판다" 또는 겹쳐서 붙은 "판다 2")
pub fn name_fits(folder: &str, name: &str) -> bool {
    let base = safe_name(name);
    folder == base || folder.strip_prefix(&base).and_then(|r| r.strip_prefix(' ')).is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
}

/// 예전 꼴 펫 폴더 이름(p + 16진수)
pub fn legacy_pet_id(n: &str) -> bool {
    n.len() >= 8 && n.starts_with('p') && n[1..].chars().all(|c| c.is_ascii_hexdigit())
}

// ---------------------------------------------------------------- 펫 폴더(이름 = 펫 이름, 속 번호는 pet.json)

static PET_DIRS: Mutex<Option<HashMap<String, PathBuf>>> = Mutex::new(None);
static PET_NAMES: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);

fn scan_pets(home: &Path) -> HashMap<String, PathBuf> {
    let mut m = HashMap::new();
    let Ok(rd) = fs::read_dir(home) else { return m };
    for e in rd.flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        if !e.path().is_dir() || n.starts_with('.') || RESERVED.contains(&n.as_str()) {
            continue;
        }
        let id = fs::read(e.path().join(PET_FILE)).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).and_then(|v| v["id"].as_str().map(str::to_owned));
        match id {
            Some(id) if !id.is_empty() => {
                m.insert(id, e.path());
            }
            _ if legacy_pet_id(&n) => {
                m.entry(n).or_insert(e.path());
            }
            _ => {}
        }
    }
    m
}

/// 펫 자료 폴더 바로 아래에서 아이콘펫이 만든 것(펫 폴더 · 캐릭터 · 지운 것) — 사람이 둔 다른 것은 뺌
#[cfg(any(windows, test))]
pub fn pet_items(home: &Path) -> Vec<PathBuf> {
    scan_pets(home).into_values().chain(RESERVED.iter().map(|n| home.join(n)).filter(|p| p.is_dir())).collect()
}

/// 펫 번호 → 이름(설정이 알려 줌) — 폴더를 새로 만들 때 이름으로
pub fn note_pet(id: &str, name: &str) {
    if let Ok(mut g) = PET_NAMES.lock() {
        g.get_or_insert_with(HashMap::new).insert(id.to_owned(), name.to_owned());
    }
}

fn pet_name_of(id: &str) -> Option<String> {
    PET_NAMES.lock().ok().and_then(|g| g.as_ref().and_then(|m| m.get(id).cloned()))
}

fn write_pet_file(dir: &Path, id: &str, name: &str) {
    write_atomic(&dir.join(PET_FILE), json!({ "id": id, "name": name, "note": "아이콘펫이 이 폴더의 펫을 찾는 번호예요 — 지우지 마세요" }).to_string().as_bytes());
}

/// 그 펫의 폴더(대화·기억·회고). 처음 쓰는 펫이면 <펫 자료>/<펫 이름> 을 만들고 pet.json 에 번호를 적음.
/// 모르는 번호(설정에 없는 펫)는 만들지 않고 번호 자리만 돌려줌
pub fn pet_dir(id: &str) -> PathBuf {
    let home = pets_home();
    let Ok(mut g) = PET_DIRS.lock() else { return home.join(safe_name(id)) };
    if let Some(p) = g.as_ref().and_then(|m| m.get(id)).filter(|p| p.is_dir()) {
        return p.clone();
    }
    let m = scan_pets(&home);
    let hit = m.get(id).cloned();
    *g = Some(m);
    if let Some(p) = hit {
        return p;
    }
    let Some(name) = pet_name_of(id) else { return home.join(safe_name(id)) };
    let _ = make_dir(&home);
    let dir = unique_in(&home, &name, None);
    if make_dir(&dir).is_ok() {
        write_pet_file(&dir, id, &name);
        if let Some(m) = g.as_mut() {
            m.insert(id.to_owned(), dir.clone());
        }
    }
    dir
}

/// 펫 이름이 바뀌면 폴더 이름도(겹치면 뒤에 숫자) → (예전 자리, 새 자리). 폴더가 아직 없거나 이미 맞으면 None
pub fn pet_renamed(id: &str, name: &str) -> Option<(PathBuf, PathBuf)> {
    note_pet(id, name);
    let old = pet_dir(id);
    if !old.is_dir() {
        return None;
    }
    let folder = old.file_name()?.to_string_lossy().into_owned();
    if name_fits(&folder, name) {
        write_pet_file(&old, id, name);
        return None;
    }
    let new = unique_in(old.parent()?, name, Some(&old));
    if let Err(e) = fs::rename(&old, &new) {
        log(format!("펫 폴더 이름을 바꾸지 못함({} → {}): {e} — 다음에 다시 해 봄", old.display(), new.display()));
        return None;
    }
    write_pet_file(&new, id, name);
    if let Ok(mut g) = PET_DIRS.lock() {
        if let Some(m) = g.as_mut() {
            m.insert(id.to_owned(), new.clone());
        }
    }
    log(format!("펫 폴더 이름 바꿈: {folder} → {}", new.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()));
    Some((old, new))
}

/// 켤 때: 설정의 펫마다 폴더가 그 이름인지 맞춤(예전 꼴 번호 폴더 → 이름 폴더, 없으면 만듦)
pub fn sync_pets(pets: &[(String, String)]) {
    if let Ok(mut g) = PET_NAMES.lock() {
        *g = Some(pets.iter().cloned().collect());
    }
    for (id, name) in pets {
        if pet_dir(id).is_dir() {
            let _ = pet_renamed(id, name);
        }
    }
}

/// 펫을 보냄 — 지우지 않고 <펫 자료>/지운 펫/<이름> <때> 로(되살릴 수 있게)
pub fn retire_pet(id: &str) -> Option<PathBuf> {
    let from = pet_dir(id);
    if !from.is_dir() {
        return None;
    }
    let name = from.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| id.to_owned());
    let to_dir = gone_pets();
    let _ = fs::create_dir_all(&to_dir);
    let to = unique_in(&to_dir, &format!("{name} {}", day_stamp()), None);
    let r = fs::rename(&from, &to).ok().map(|_| to);
    if let Ok(mut g) = PET_DIRS.lock() {
        if let Some(m) = g.as_mut() {
            m.remove(id);
        }
    }
    r
}

/// "2026-12-16 0352" 꼴(지운 것 이름 뒤에 — UTC)
pub fn day_stamp() -> String {
    let s = crate::config::stamp_utc(now_secs()); // "YYYY-MM-DD HH:MM:SSZ"
    format!("{} {}{}", &s[..10], &s[11..13], &s[14..16])
}

// ---------------------------------------------------------------- 옮기기(예전 자리 → 아이콘펫 폴더)

/// 옮긴 결과
#[derive(Debug, Default)]
pub struct Moved {
    pub pets: Vec<(String, String, PathBuf)>,
    pub chars: Vec<(String, String, PathBuf)>,
    pub files: u64,
    pub bytes: u64,
    /// 옮기지 못하고 예전 자리에 남은 것(있으면 예전 자리를 지우지 않음)
    pub left: Vec<String>,
}

impl Moved {
    pub fn ok(&self) -> bool {
        self.left.is_empty()
    }
}

/// 폴더째 센 파일 수·바이트
pub fn tally(p: &Path) -> (u64, u64) {
    let Ok(m) = fs::symlink_metadata(p) else { return (0, 0) };
    if !m.is_dir() {
        return (1, m.len());
    }
    let mut t = (0, 0);
    if let Ok(rd) = fs::read_dir(p) {
        for e in rd.flatten() {
            let (a, b) = tally(&e.path());
            t.0 += a;
            t.1 += b;
        }
    }
    t
}

/// 파일·폴더 하나를 옮김 — 같은 드라이브면 이름 바꾸기(바로 끝남), 아니면 복사 → 센 수가 같을 때만 예전 것을 지움.
/// 웹뷰처럼 막 끝난 프로그램이 잠깐 잡고 있는 것은 몇 번 다시 해 봄
pub fn move_item(from: &Path, to: &Path) -> Result<(), String> {
    if let Some(p) = to.parent() {
        fs::create_dir_all(p).map_err(|e| crate::lang::tf("{a0} 를 만들지 못함: {e}", &[("a0", &(p.display())), ("e", &e)]))?;
    }
    let mut last = String::new();
    for i in 0..6u64 {
        match fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(e) => last = e.to_string(),
        }
        if i < 5 {
            std::thread::sleep(std::time::Duration::from_millis(300 * (i + 1)));
        }
    }
    // 다른 드라이브 — 복사해서 세어 봄
    copy_checked(from, to).map_err(|e| crate::lang::tf("옮기지 못함({last}) · {e}", &[("last", &last), ("e", &e)]))?;
    let _ = remove_any(from);
    Ok(())
}

/// 복사한 뒤 파일 수·바이트가 같은지 셈(다르면 만든 것을 치우고 실패)
fn copy_checked(from: &Path, to: &Path) -> Result<(u64, u64), String> {
    let want = tally(from);
    if let Err(e) = copy_tree(from, to) {
        let _ = remove_any(to);
        return Err(crate::lang::tf("복사하지 못함: {e}", &[("e", &e)]));
    }
    let got = tally(to);
    if got != want {
        let _ = remove_any(to);
        return Err(crate::lang::tf("복사한 것이 모자람(파일 {a0}/{a1} · {a2}/{a3} 바이트)", &[("a0", &(got.0)), ("a1", &(want.0)), ("a2", &(got.1)), ("a3", &(want.1))]));
    }
    Ok(got)
}

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    if fs::symlink_metadata(from)?.is_dir() {
        fs::create_dir_all(to)?;
        for e in fs::read_dir(from)? {
            let e = e?;
            copy_tree(&e.path(), &to.join(e.file_name()))?;
        }
        Ok(())
    } else {
        fs::copy(from, to).map(|_| ())
    }
}

fn remove_any(p: &Path) -> std::io::Result<()> {
    if fs::symlink_metadata(p)?.is_dir() { fs::remove_dir_all(p) } else { fs::remove_file(p) }
}

/// 이미 있는 자리에 옮겨야 하면 있던 것을 "<이름> (새로 생김 …)" 으로 비켜 둠(예전 자료가 이김 — 사람이 쓰던 것)
fn make_room(to: &Path) {
    if fs::symlink_metadata(to).is_ok() {
        let n = to.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let aside = unique_in(to.parent().unwrap_or(Path::new(".")), &format!("{n} (새로 생김 {})", day_stamp()), None);
        let _ = fs::rename(to, aside);
    }
}

/// 예전 꼴 자료(src)를 아이콘펫 폴더(root) 꼴로 옮김. src 와 root 가 같으면(개발 실행) 그 자리에서 꼴만 바꿈.
/// 펫 폴더는 펫 이름으로(설정의 이름), 캐릭터 폴더는 캐릭터 이름으로(char.json 에 번호를 적음). 그 밖은 앱 자료/ 로.
/// 예전 exe 자리(app)·잠금(mypet.lock·mypet.port)·임시 받기(update)는 옮기지 않음(예전 자리를 지울 때 같이 사라짐)
pub fn migrate(src: &Path, root: &Path) -> Moved {
    let mut out = Moved::default();
    let in_place = same_path(src, root);
    // 같은 자리면 예전 pets·characters 를 먼저 비켜 둠 — 맥·윈도우는 대소문자를 가리지 않아 pets 와 새 Pets 가 같은 폴더로 겹침
    const ASIDE: [(&str, &str); 2] = [("pets", ".legacy-pets"), ("characters", ".legacy-characters")];
    if in_place {
        for (o, t) in ASIDE {
            if src.join(o).is_dir() && !src.join(t).exists() {
                let _ = fs::rename(src.join(o), src.join(t));
            }
        }
    }
    let data = data_in(root);
    let home = pick(root, PETS, OLD_PETS);
    let _ = fs::create_dir_all(&data);
    let _ = fs::create_dir_all(&home);
    let settings: Value = fs::read(src.join("settings.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let names: HashMap<String, String> = settings["pets"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| Some((p["id"].as_str()?.to_owned(), p["name"].as_str().unwrap_or("펫").to_owned())))
        .collect();
    // 같은 이름이면 설정 목록 앞 펫이 숫자 없는 이름을 가짐(앱 목록 차례와 같게)
    let rank: HashMap<String, usize> = settings["pets"].as_array().into_iter().flatten().enumerate().filter_map(|(i, p)| Some((p["id"].as_str()?.to_owned(), i))).collect();
    let new_names = [APP_DATA, PETS, OLD_APP_DATA, OLD_PETS, "IconPet.exe", "IconPet.exe.new", "IconPet.old.exe", crate::install::UNINSTALL_EXE];
    let Ok(rd) = fs::read_dir(src) else { return out };
    let mut entries: Vec<_> = rd.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    let add = |out: &mut Moved, to: &Path| {
        let (f, b) = tally(to);
        out.files += f;
        out.bytes += b;
    };
    for e in entries {
        let raw = e.file_name().to_string_lossy().into_owned();
        let n = ASIDE.iter().find(|(_, t)| in_place && *t == raw).map_or(raw, |(o, _)| (*o).to_owned());
        let p = e.path();
        if LEGACY_SKIP.contains(&n.as_str()) || (in_place && new_names.contains(&n.as_str())) {
            continue;
        }
        let grouped = matches!(n.as_str(), "pets" | "characters" | GONE_PETS | GONE_CHARS | OLD_GONE_PETS | OLD_GONE_CHARS) && p.is_dir();
        if !grouped {
            let to = data.join(&n);
            make_room(&to);
            match move_item(&p, &to) {
                Ok(()) => add(&mut out, &to),
                Err(err) => {
                    log(format!("옮기지 못함: {} → {}: {err}", p.display(), to.display()));
                    out.left.push(n.clone());
                }
            }
            continue;
        }
        let Ok(kids) = fs::read_dir(&p) else {
            out.left.push(n.clone());
            continue;
        };
        let mut kids: Vec<_> = kids.flatten().collect();
        kids.sort_by_key(|k| (rank.get(k.file_name().to_string_lossy().as_ref()).copied().unwrap_or(usize::MAX), k.file_name()));
        for k in kids {
            let kn = k.file_name().to_string_lossy().into_owned();
            let kp = k.path();
            // 넣다 만 임시 것(.new-…·.studio-in-….zip) — 버림
            if n == "characters" && kn.starts_with('.') {
                let _ = remove_any(&kp);
                continue;
            }
            let (to, id_name) = match n.as_str() {
                "pets" if kp.is_dir() => {
                    let name = names.get(&kn).cloned().unwrap_or_else(|| kn.clone());
                    (unique_in(&home, &name, None), Some((kn.clone(), name)))
                }
                "characters" if kp.is_dir() => {
                    let v: Value = fs::read(kp.join("char.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
                    let name = v["name"].as_str().filter(|s| !s.trim().is_empty()).unwrap_or(&kn).to_owned();
                    let _ = fs::create_dir_all(home.join(CHARS));
                    (unique_in(&home.join(CHARS), &name, None), Some((kn.clone(), name)))
                }
                GONE_PETS | GONE_CHARS | OLD_GONE_PETS | OLD_GONE_CHARS => {
                    let g = if matches!(n.as_str(), GONE_PETS | OLD_GONE_PETS) { GONE_PETS } else { GONE_CHARS };
                    let _ = fs::create_dir_all(home.join(g));
                    (unique_in(&home.join(g), &kn, None), None)
                }
                _ => (unique_in(&home, &kn, None), None),
            };
            match move_item(&kp, &to) {
                Ok(()) => {
                    add(&mut out, &to);
                    match (n.as_str(), id_name) {
                        ("pets", Some((id, name))) => {
                            write_pet_file(&to, &id, &name);
                            out.pets.push((id, name, to));
                        }
                        ("characters", Some((id, name))) => {
                            set_char_id(&to, &id);
                            out.chars.push((id, name, to));
                        }
                        _ => {}
                    }
                }
                Err(err) => {
                    log(format!("옮기지 못함: {} → {}: {err}", kp.display(), to.display()));
                    out.left.push(format!("{n}/{kn}"));
                }
            }
        }
        // 비었으면 예전 폴더 이름도 치움
        if fs::read_dir(&p).map(|mut r| r.next().is_none()).unwrap_or(false) {
            let _ = fs::remove_dir(&p);
        }
    }
    if in_place {
        for n in ["mypet.lock", "mypet.port"] {
            let _ = fs::remove_file(src.join(n));
        }
    }
    let rec = json!({
        "from": src, "to": root, "at": crate::config::stamp_utc(now_secs()), "ok": out.ok(), "removed": in_place,
        "files": out.files, "bytes": out.bytes, "left": out.left,
        "pets": out.pets.iter().map(|(id, n, d)| json!({ "id": id, "name": n, "dir": d })).collect::<Vec<_>>(),
        "characters": out.chars.iter().map(|(id, n, d)| json!({ "id": id, "name": n, "dir": d })).collect::<Vec<_>>(),
    });
    write_atomic(&data.join(MOVED_FILE), serde_json::to_string_pretty(&rec).unwrap_or_default().as_bytes());
    if let Ok(mut g) = PET_DIRS.lock() {
        *g = None;
    }
    out
}

/// char.json 에 속 번호를 적음(폴더 이름이 캐릭터 이름이 된 뒤에도 번호로 찾게)
pub fn set_char_id(dir: &Path, id: &str) {
    let f = dir.join("char.json");
    let Some(mut v) = fs::read(&f).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()) else { return };
    if v["id"].as_str() == Some(id) {
        return;
    }
    v["id"] = json!(id);
    write_atomic(&f, v.to_string().as_bytes());
}

/// 옮긴 기록이 '다 옮김'이고 예전 자리가 아직 있으면 지움(윈도우는 예전 자리의 exe 가 끝난 뒤 — 새 자리에서 켠 앱이 함).
/// 지운 것을 기록에 적음. 못 지우면 다음에 켤 때 다시
pub fn finish_legacy() {
    let rec_path = data_dir().join(MOVED_FILE);
    let Some(mut rec) = fs::read(&rec_path).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()) else { return };
    if rec["ok"] != true || rec["removed"] == true {
        return;
    }
    let Some(from) = rec["from"].as_str().map(PathBuf::from) else { return };
    let save = |rec: &Value| write_atomic(&rec_path, serde_json::to_string_pretty(rec).unwrap_or_default().as_bytes());
    if same_path(&from, &root()) || !from.exists() {
        rec["removed"] = json!(true);
        save(&rec);
        return;
    }
    // 남은 것이 옮기지 않기로 한 것(예전 exe·잠금·임시 받기)뿐인지 다시 봄 — 그 사이 예전 판이 새 펫 자료를 만들었으면 지우지 않음
    let extra: Vec<String> = fs::read_dir(&from)
        .map(|rd| rd.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| !LEGACY_SKIP.contains(&n.as_str())).collect())
        .unwrap_or_default();
    if !extra.is_empty() {
        log(format!("예전 자리 {} 에 옮기지 않은 것이 있어 지우지 않음: {}", from.display(), extra.join(", ")));
        return;
    }
    let mut err = String::new();
    for i in 0..20u64 {
        match fs::remove_dir_all(&from) {
            Ok(()) => {
                err.clear();
                break;
            }
            Err(e) => err = e.to_string(),
        }
        if !from.exists() {
            err.clear();
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(250 + 100 * i));
    }
    if err.is_empty() {
        log(format!("예전 자리 지움: {} (다 옮긴 것을 센 뒤)", from.display()));
        rec["removed"] = json!(true);
        rec["removed_at"] = json!(crate::config::stamp_utc(now_secs()));
        save(&rec);
    } else {
        log(format!("예전 자리 {} 를 아직 못 지움: {err} — 다음에 켤 때 다시", from.display()));
    }
}

// ---------------------------------------------------------------- 한글 이름 → 영어(0.9.74)

/// dir 안의 old 를 new 로 이름만 바꿈(같은 자리라 바로 끝남 — 막 끝난 프로그램이 잡고 있으면 몇 번 다시).
/// 바꿀 것이 없거나 바꿨으면 true. 새 이름이 이미 있으면 섞지 않고 그대로 둠(false — 예전 이름도 계속 읽힘)
pub fn rename_old(dir: &Path, old: &str, new: &str) -> bool {
    let (o, n) = (dir.join(old), dir.join(new));
    if fs::symlink_metadata(&o).is_err() {
        return true;
    }
    if fs::symlink_metadata(&n).is_ok() {
        log(format!("폴더 이름 바꾸기: {} 와 {} 가 둘 다 있어 그대로 둠", o.display(), n.display()));
        return false;
    }
    let mut last = String::new();
    let tries = if cfg!(test) { 2 } else { 8 };
    for i in 0..tries {
        match fs::rename(&o, &n) {
            Ok(()) => {
                log(format!("폴더 이름 바꿈: {} → {new}", o.display()));
                return true;
            }
            Err(e) => last = e.to_string(),
        }
        std::thread::sleep(std::time::Duration::from_millis(250 * (i + 1)));
    }
    log(format!("폴더 이름을 바꾸지 못함: {} → {new}: {last} — 예전 이름 그대로 쓰고 다음에 켤 때 다시", o.display()));
    false
}

fn settings_in(data: &Path) -> Value {
    fs::read(data.join("settings.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// 설정에 적힌 펫 자료 자리(사람이 옮긴 곳 — 없으면 None)
fn set_pets_home_in(data: &Path) -> Option<PathBuf> {
    settings_in(data)["pets_home"].as_str().filter(|s| !s.is_empty()).map(PathBuf::from)
}

/// 작업 폴더를 바꿀 것: 사람이 고르지 않았고(기본) 문서에 예전 이름(아이콘펫 작업·mypet 작업)만 있음 → 그 예전 이름
fn old_work_dir(data: &Path, docs: &Path) -> Option<&'static str> {
    if settings_in(data)["work_dir"].as_str().is_some_and(|s| !s.is_empty()) || docs.join(crate::config::WORK_DIR_NAME).exists() {
        return None;
    }
    crate::config::OLD_WORK_DIR_NAMES.iter().copied().find(|n| docs.join(n).is_dir())
}

/// 바꿀 한글 이름이 남았는가(아이콘펫 폴더 안쪽·펫 자료 안쪽·기본 작업 폴더). docs 가 None 이면 작업 폴더는 보지 않음(개발·시험)
pub fn needs_upgrade(root: &Path, docs: Option<&Path>) -> bool {
    let data = data_in(root);
    let set = set_pets_home_in(&data);
    let ph = set.clone().unwrap_or_else(|| pick(root, PETS, OLD_PETS));
    root.join(OLD_APP_DATA).exists()
        || (set.is_none() && root.join(OLD_PETS).exists())
        || data.join(OLD_MOVED_FILE).exists()
        || [OLD_CHARS, OLD_GONE_PETS, OLD_GONE_CHARS].iter().any(|n| ph.join(n).exists())
        || docs.is_some_and(|d| old_work_dir(&data, d).is_some())
}

/// 아이콘펫 폴더 안쪽 이름을 영어로(앱 자료 → Data · 펫 → Pets · 캐릭터 → Characters · 지운 펫 → Deleted Pets · 지운 그림 → Deleted Characters)
/// + 기본 작업 폴더(문서/아이콘펫 작업 → 문서/IconPet Work). 펫·설정·대화는 그대로(이름만 바뀜). 켜진 앱을 끈 뒤에 부름.
/// 바깥 폴더(C:\아이콘펫 → C:\IconPet)는 윈도우는 install.rs(돌고 있는 exe 가 그 안이라 끝난 뒤), 맥은 setup_mac 이 함 → 다 됐으면 true
pub fn upgrade_names(root: &Path, docs: Option<&Path>) -> bool {
    let mut ok = rename_old(root, OLD_APP_DATA, APP_DATA);
    let data = data_in(root);
    ok &= rename_old(&data, OLD_MOVED_FILE, MOVED_FILE);
    let set = set_pets_home_in(&data);
    if set.is_none() {
        ok &= rename_old(root, OLD_PETS, PETS);
    }
    // 사람이 다른 곳으로 옮긴 펫 자료는 그 자리 그대로, 안쪽 이름만
    let ph = set.unwrap_or_else(|| pick(root, PETS, OLD_PETS));
    for (o, n) in [(OLD_CHARS, CHARS), (OLD_GONE_PETS, GONE_PETS), (OLD_GONE_CHARS, GONE_CHARS)] {
        ok &= rename_old(&ph, o, n);
    }
    if let Some(d) = docs {
        if let Some(old) = old_work_dir(&data, d) {
            if rename_old(d, old, crate::config::WORK_DIR_NAME) {
                // 작업 폴더 자리가 바뀌면 이어 말하기는 새로(설정에서 작업 폴더를 바꿀 때와 같음 — 기억·대화 기록은 그대로 이어 붙음)
                let mut v = settings_in(&data);
                if let Some(pets) = v["pets"].as_array_mut() {
                    for p in pets {
                        p["sessions"] = json!({});
                        p["seen"] = json!({});
                    }
                    write_atomic(&data.join("settings.json"), serde_json::to_string_pretty(&v).unwrap_or_default().as_bytes());
                }
            } else {
                ok = false;
            }
        }
    }
    if let Ok(mut g) = PET_DIRS.lock() {
        *g = None;
    }
    ok
}

/// 그 아이콘펫 폴더에서 켜진 앱에게 끝내 달라고 하고 끝날 때까지 기다림(잠금이 풀림) — 안 끝나면 끔
pub fn quit_running(root: &Path) {
    let data = data_in(root);
    if !data.join("mypet.lock").exists() || lock_in(&data).is_some() {
        return;
    }
    ask_quit(&data);
    for _ in 0..50 {
        std::thread::sleep(std::time::Duration::from_millis(200));
        if lock_in(&data).is_some() {
            return;
        }
    }
    let n = crate::platform::kill_other_instances();
    log(format!("켜져 있던 아이콘펫 {n}개를 끔"));
    std::thread::sleep(std::time::Duration::from_millis(800));
}

// ---------------------------------------------------------------- 켤 때

/// 그 앱 자료 폴더의 잠금(그 자리 앱이 켜져 있으면 None) — platform::single_instance 와 같은 파일
pub fn lock_in(data: &Path) -> Option<fs::File> {
    let f = fs::OpenOptions::new().create(true).truncate(false).write(true).open(data.join("mypet.lock")).ok()?;
    f.try_lock().ok()?;
    Some(f)
}

/// 그 앱 자료 폴더에서 켜진 앱에게 끝내 달라고 함(그 앱이 적어 둔 mypet.port) → 답했으면 true
pub fn ask_quit(data: &Path) -> bool {
    use std::io::{Read, Write};
    let Some(port) = fs::read_to_string(data.join("mypet.port")).ok().and_then(|s| s.trim().parse::<u16>().ok()) else { return false };
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let Ok(mut s) = std::net::TcpStream::connect_timeout(&addr, std::time::Duration::from_secs(2)) else { return false };
    let _ = s.set_read_timeout(Some(std::time::Duration::from_millis(1500)));
    let _ = s.write_all(b"quit\n");
    let mut buf = [0u8; 16];
    s.read(&mut buf).is_ok_and(|n| buf[..n].starts_with(b"ok"))
}

/// 예전 자리를 쓰는 예전 판이 끝날 때까지 — 끝내 달라고 하고(그 자리 mypet.port), 안 끝나면 끔 → 잠금(None 이면 못 끝냄)
pub fn legacy_lock(old: &Path) -> Option<fs::File> {
    if let Some(l) = lock_in(old) {
        return Some(l);
    }
    let asked = ask_quit(old);
    log(format!("예전 자리를 쓰는 예전 판이 켜져 있어 끝내 달라고 함(답 {})", if asked { "있음" } else { "없음" }));
    for _ in 0..50 {
        std::thread::sleep(std::time::Duration::from_millis(200));
        if let Some(l) = lock_in(old) {
            return Some(l);
        }
    }
    let n = crate::platform::kill_other_instances();
    log(format!("예전 판 {n}개를 끔"));
    for _ in 0..25 {
        std::thread::sleep(std::time::Duration::from_millis(200));
        if let Some(l) = lock_in(old) {
            return Some(l);
        }
    }
    None
}

/// 개발·시험 실행: MYPET_DATA_DIR 가 아이콘펫 폴더. 예전 꼴(settings.json·pets·characters 가 바로 아래)이면 그 자리에서 꼴만 바꿈
pub fn dev_setup() {
    let r = root();
    set_root(r.clone());
    if needs_upgrade(&r, None) {
        upgrade_names(&r, None); // 시험 폴더 안쪽만(문서의 작업 폴더는 건드리지 않음)
    }
    if has_legacy(&r) {
        let m = migrate(&r, &r);
        log(format!("시험 폴더를 새 꼴로 바꿈: {} · 파일 {} · 펫 {} · 캐릭터 {} · 못 옮긴 것 {:?}", r.display(), m.files, m.pets.len(), m.chars.len(), m.left));
    }
}

/// 맥: 아이콘펫 폴더를 정하고(문서/아이콘펫 — 문서에 못 쓰면 집/아이콘펫) 예전 자리(~/Library/Application Support/mypet)를 옮김.
/// 묻지 않음 — 펫 자료 위치는 설정에서 바꿈. 다 옮긴 것을 센 뒤 예전 자리를 지움
#[cfg(not(windows))]
pub fn setup_mac() {
    if dev() {
        dev_setup();
        return;
    }
    let cands = mac_roots();
    // 0.9.73 까지의 문서/아이콘펫 → 문서/IconPet(켜진 앱을 끈 뒤 이름만 바꿈 — 못 바꾸면 예전 자리 그대로 쓰고 다음에 다시)
    let found = cands.iter().find(|p| is_root(p)).cloned().or_else(|| {
        let old = default_roots_named(OLD_ROOT_NAME).into_iter().find(|p| is_root(p))?;
        quit_running(&old);
        let to = english_root_for(&old)?;
        Some(if old.parent().is_some_and(|d| rename_old(d, OLD_ROOT_NAME, ROOT_NAME)) { to } else { old })
    });
    let root = found.unwrap_or_else(|| {
        for c in &cands {
            let d = c.join(APP_DATA);
            let probe = d.join(".쓰기-시험");
            if fs::create_dir_all(&d).is_ok() && fs::write(&probe, b"ok").is_ok() {
                let _ = fs::remove_file(&probe);
                return c.clone();
            }
        }
        cands[0].clone()
    });
    set_root(root.clone());
    let docs = crate::config::documents_dir();
    if needs_upgrade(&root, Some(&docs)) {
        quit_running(&root);
        let ok = upgrade_names(&root, Some(&docs));
        log(format!("폴더 이름 영어로: {} · {}", root.display(), if ok { "다 바꿈" } else { "못 바꾼 것은 다음에 다시" }));
    }
    let Some(old) = legacy_dir().filter(|d| has_legacy(d) && !same_path(d, &root)) else {
        finish_legacy();
        return;
    };
    let Some(lock) = legacy_lock(&old) else {
        log(format!("예전 자리 {} 를 쓰는 예전 판을 끝내지 못해 이번엔 옮기지 않음", old.display()));
        return;
    };
    let m = migrate(&old, &root);
    log(format!(
        "예전 자리에서 옮김: {} → {} · 파일 {} · {:.1}MB · 펫 {} · 캐릭터 {} · 못 옮긴 것 {}",
        old.display(),
        root.display(),
        m.files,
        m.bytes as f64 / 1_048_576.0,
        m.pets.iter().map(|p| p.1.as_str()).collect::<Vec<_>>().join("·"),
        m.chars.iter().map(|p| p.1.as_str()).collect::<Vec<_>>().join("·"),
        if m.ok() { "없음".to_owned() } else { m.left.join(", ") }
    ));
    drop(lock);
    finish_legacy();
}

/// 맥: 앱 자료·펫 자료 폴더를 이 계정만 열게. 문서 폴더 안은 원래 그렇지만, 집 바로 아래나 사람이 고른 자리는
/// 같은 맥의 다른 계정도 읽을 수 있는 권한으로 만들어짐(대화·기억·설정이 들어 있음). 권한이 없는 드라이브면 그대로 둠
#[cfg(unix)]
pub fn close_to_others(dirs: &[PathBuf]) {
    use std::os::unix::fs::PermissionsExt;
    for d in dirs {
        if fs::metadata(d).is_ok_and(|m| m.is_dir() && m.permissions().mode() & 0o077 != 0) {
            let _ = fs::set_permissions(d, fs::Permissions::from_mode(0o700)); // 기록은 안 남김 — 기록할 폴더를 정하는 중에도 불림
        }
    }
}

/// 켤 때(잠금 뒤, 펫 자료를 쓰기 전): 설정에서 고른 펫 자료 옮기기를 함 → (설정에 적을 새 자리, 까닭 글)
pub fn finish_pets_move(to: &Path) -> Result<PathBuf, String> {
    let from = pets_home();
    match move_pets(&from, to) {
        Ok((n, b)) => {
            log(format!("펫 자료 옮김: {} → {} · 파일 {n} · {:.1}MB", from.display(), to.display(), b as f64 / 1_048_576.0));
            set_pets_home(to.to_path_buf());
            #[cfg(unix)]
            close_to_others(&[to.to_path_buf()]);
            Ok(to.to_path_buf())
        }
        Err(e) => {
            log(format!("펫 자료를 옮기지 못함({} → {}): {e} — 예전 자리 그대로", from.display(), to.display()));
            Err(e)
        }
    }
}

// ---------------------------------------------------------------- 펫 자료 자리 옮기기(설정)

/// 고른 폴더 → 펫 자료를 둘 자리. 아이콘펫 폴더 자신이나 그 'Pets'면 기본 자리, 이름이 'Pets'·'IconPet Pets'(예전 이름도)면 그대로, 아니면 그 안에 'IconPet Pets'
pub fn pets_target(picked: &Path) -> PathBuf {
    if same_path(picked, &root()) || same_path(picked, &default_pets_home()) {
        return default_pets_home();
    }
    let n = picked.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if [PETS_ELSEWHERE, PETS, OLD_PETS_ELSEWHERE, OLD_PETS].contains(&n.as_str()) { picked.to_path_buf() } else { picked.join(PETS_ELSEWHERE) }
}

/// 펫 자료를 from → to 로 옮겨도 되는가(까닭 글)
pub fn pets_move_check(from: &Path, to: &Path) -> Result<(), String> {
    if same_path(from, to) {
        return Err(crate::lang::t("지금 자리와 같아요").into());
    }
    if to.starts_with(from) {
        return Err(crate::lang::t("지금 펫 자료 폴더 안으로는 옮길 수 없어요").into());
    }
    if from.starts_with(to) {
        return Err(crate::lang::t("지금 펫 자료를 품은 폴더로는 옮길 수 없어요").into());
    }
    if to.exists() && fs::read_dir(to).map(|mut r| r.next().is_some()).unwrap_or(true) {
        return Err(crate::lang::tf("{a0} 가 이미 있고 비어 있지 않아요 — 비우거나 다른 곳을 골라 주세요", &[("a0", &(to.display()))]));
    }
    let parent = to.parent().ok_or(crate::lang::t("그 자리는 쓸 수 없어요"))?;
    fs::create_dir_all(parent).map_err(|e| crate::lang::tf("{a0} 를 만들 수 없어요: {e}", &[("a0", &(parent.display())), ("e", &e)]))?;
    let probe = parent.join(format!(".아이콘펫-쓰기-시험-{}", std::process::id()));
    fs::write(&probe, b"ok").map_err(|e| crate::lang::tf("{a0} 에 쓸 수 없어요: {e}", &[("a0", &(parent.display())), ("e", &e)]))?;
    let _ = fs::remove_file(&probe);
    Ok(())
}

/// 펫 자료를 옮김(앱이 펫 자료를 쓰기 전 — 켤 때 다른 일보다 먼저). 같은 드라이브면 이름 바꾸기, 아니면 복사 → 수를 센 뒤 예전 것 지움.
/// 실패하면 새 자리에 만든 것만 치우고 예전 자리는 그대로(잃지 않음) → (파일 수, 바이트)
pub fn move_pets(from: &Path, to: &Path) -> Result<(u64, u64), String> {
    pets_move_check(from, to)?;
    let want = tally(from);
    if to.exists() {
        let _ = fs::remove_dir(to); // 빈 폴더(위에서 봄)
    }
    if !from.exists() {
        fs::create_dir_all(to).map_err(|e| e.to_string())?;
        return Ok((0, 0));
    }
    if fs::rename(from, to).is_ok() {
        return Ok(want);
    }
    let mark = to.with_file_name(format!("{}.옮기는 중", to.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()));
    let _ = remove_any(&mark);
    copy_checked(from, &mark)?;
    fs::rename(&mark, to).map_err(|e| {
        let _ = remove_any(&mark);
        crate::lang::tf("새 자리 이름을 붙이지 못했어요: {e}", &[("e", &e)])
    })?;
    if let Err(e) = fs::remove_dir_all(from) {
        log(format!("펫 자료를 옮긴 뒤 예전 자리 {} 를 다 지우지 못함: {e}", from.display()));
    }
    Ok(want)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 시험은 임시 폴더만 씀 — 이 컴퓨터에서 쓰는 펫 폴더에 시험 파일이 섞이지 않게
    #[test]
    fn tests_use_temp_folder() {
        if !dev() {
            for p in [root(), data_dir(), pets_home(), crate::config::pet_dir("p0sec2"), crate::pack::root()] {
                assert!(p.starts_with(std::env::temp_dir()), "{}", p.display());
            }
        }
    }

    /// 맥: 앱 자료·펫 자료 폴더는 같은 컴퓨터의 다른 계정이 열 수 없음(이미 있던 폴더도)
    #[cfg(unix)]
    #[test]
    fn folders_are_private() {
        use std::os::unix::fs::PermissionsExt;
        let d = tmp("private");
        let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
        let (from, to) = (d.join("Pets"), d.join("딴 곳/IconPet Pets"));
        fs::create_dir_all(from.join("판다")).unwrap();
        fs::set_permissions(&from, fs::Permissions::from_mode(0o755)).unwrap();
        close_to_others(&[from.clone(), d.join("없는 폴더")]);
        assert_eq!(mode(&from), 0o700);
        move_pets(&from, &to).unwrap();
        assert_eq!(mode(&to), 0o700, "옮긴 뒤에도");
        assert_eq!(mode(&data_dir()), 0o700, "앱 자료");
        let _ = fs::remove_dir_all(&d);
    }

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("mypet-home-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn names_are_safe_and_unique() {
        assert_eq!(safe_name("판다"), "판다");
        assert_eq!(safe_name("a/b:c*?"), "a_b_c__");
        assert_eq!(safe_name("  .숨김. "), "숨김");
        assert_eq!(safe_name("CON"), "CON_");
        assert_eq!(safe_name(&format!("{}. 뒤", "가".repeat(59))), "가".repeat(59));
        assert_eq!(safe_name("com1"), "com1_");
        assert_eq!(safe_name(""), "펫");
        let d = tmp("uniq");
        assert_eq!(unique_in(&d, "판다", None), d.join("판다"));
        fs::create_dir_all(d.join("판다")).unwrap();
        assert_eq!(unique_in(&d, "판다", None), d.join("판다 2"));
        assert_eq!(unique_in(&d, "판다", Some(&d.join("판다"))), d.join("판다"), "자기 자리는 겹쳐도 됨");
        assert_eq!(unique_in(&d, "캐릭터", None), d.join("캐릭터 2"), "정해진 이름은 피함");
        assert!(name_fits("판다 2", "판다") && name_fits("판다", "판다") && !name_fits("판다판다", "판다") && !name_fits("판다 x", "판다"));
        let _ = fs::remove_dir_all(&d);
    }

    /// 예전 꼴(윈도우 %LOCALAPPDATA%\mypet 를 본뜸) → 아이콘펫 폴더 꼴로 옮기고, 하나도 빠지지 않았는지 셈
    #[test]
    fn migrate_legacy_tree() {
        let base = tmp("mig");
        let (old, root) = (base.join("old"), base.join("new"));
        let w = |p: &str, b: &[u8]| {
            let f = old.join(p);
            fs::create_dir_all(f.parent().unwrap()).unwrap();
            fs::write(f, b).unwrap();
        };
        w("settings.json", r#"{"pets":[{"id":"p6623cf99b833c","name":"판다"},{"id":"p1111aaaa2222b","name":"판다"},{"id":"p3333cccc4444d","name":"a/b"}],"ai_on":["claude"]}"#.as_bytes());
        w("pets/p6623cf99b833c/history.json", b"[1,2,3]");
        w("pets/p6623cf99b833c/memory.md", "# 기억".as_bytes());
        w("pets/p6623cf99b833c/회고/2026-12-15.md", b"r");
        w("pets/p1111aaaa2222b/history.json", b"[]");
        w("pets/p3333cccc4444d/memory.md", b"m");
        w("pets/p9999ffff0000a/memory.md", b"orphan");
        w("characters/u53667cd8d0/char.json", r#"{"name":"팡키","moves":["idle"]}"#.as_bytes());
        w("characters/u53667cd8d0/move-idle.png", &[7u8; 1000]);
        w("characters/ucbb2d560b2/char.json", r#"{"name":"판다"}"#.as_bytes());
        w("characters/.new-u0000000000/x", b"junk");
        w("characters/.studio-in-1-2.zip", b"junk");
        w("지운 펫/p77-1700000000/history.json", b"old");
        w("지운 그림/u1-1700000000/char.json", b"{}");
        w("mypet.log", b"log");
        w("models.json", b"{}");
        w("webview/EBWebView/Local State", b"{}");
        w("models/ggml.bin", &[1u8; 5000]);
        w("studio/prefs.json", b"{}");
        w("site-icons/a.png", b"p");
        w("app/mypet.exe", b"exe");
        w("mypet.lock", b"");
        w("mypet.port", b"1234");
        let before = tally(&old);
        let m = migrate(&old, &root);
        assert!(m.ok(), "남은 것: {:?}", m.left);
        // 옮긴 파일 수 = 전체 - (예전 exe·잠금 둘) - 버린 임시 둘(펫 폴더마다 새로 적는 pet.json 은 세지 않음)
        assert_eq!(m.files, before.0 - 3 - 2, "하나도 빠지지 않음");
        assert_eq!(m.bytes, before.1 - 3 - 4 - 4 - 4, "바이트도(예전 exe 3 · port 4 · 임시 4+4)");
        let h = root.join(PETS);
        assert_eq!(fs::read(h.join("판다/history.json")).unwrap(), b"[1,2,3]");
        assert_eq!(fs::read(h.join("판다/회고/2026-12-15.md")).unwrap(), b"r");
        assert_eq!(fs::read(h.join("판다 2/history.json")).unwrap(), b"[]", "같은 이름은 뒤에 숫자");
        assert_eq!(fs::read(h.join("a_b/memory.md")).unwrap(), b"m", "못 쓰는 글자는 _");
        assert_eq!(fs::read(h.join("p9999ffff0000a/memory.md")).unwrap(), b"orphan", "설정에 없는 펫도 잃지 않음");
        let pj: Value = serde_json::from_slice(&fs::read(h.join("판다 2/pet.json")).unwrap()).unwrap();
        assert_eq!(pj["id"], "p1111aaaa2222b");
        let cj: Value = serde_json::from_slice(&fs::read(h.join("Characters/팡키/char.json")).unwrap()).unwrap();
        assert_eq!(cj["id"], "u53667cd8d0");
        assert_eq!(fs::read(h.join("Characters/팡키/move-idle.png")).unwrap().len(), 1000);
        assert!(h.join("Characters/판다/char.json").is_file());
        assert!(!h.join("Characters/.new-u0000000000").exists());
        assert!(h.join("Deleted Pets/p77-1700000000/history.json").is_file());
        assert!(h.join("Deleted Characters/u1-1700000000/char.json").is_file());
        let d = root.join(APP_DATA);
        for f in ["settings.json", "mypet.log", "models.json", "webview/EBWebView/Local State", "models/ggml.bin", "studio/prefs.json", "site-icons/a.png", MOVED_FILE] {
            assert!(d.join(f).is_file(), "앱 자료/{f}");
        }
        let s: Value = serde_json::from_slice(&fs::read(d.join("settings.json")).unwrap()).unwrap();
        assert_eq!(s["ai_on"][0], "claude", "연결 상태 그대로");
        // 예전 자리에 남은 것은 옮기지 않기로 한 것뿐
        let mut rest: Vec<String> = fs::read_dir(&old).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        rest.sort();
        assert_eq!(rest, ["app", "mypet.lock", "mypet.port"]);
        // 펫 폴더 찾기: 번호 → 이름 폴더
        let found = scan_pets(&h);
        assert_eq!(found.get("p6623cf99b833c"), Some(&h.join("판다")));
        assert_eq!(found.get("p9999ffff0000a"), Some(&h.join("p9999ffff0000a")), "예전 꼴 번호 폴더도 찾음");
        let _ = fs::remove_dir_all(&base);
    }

    /// 개발 실행처럼 같은 자리에서 꼴만 바꿈 — 예전 꼴 폴더는 비면 치움
    #[test]
    fn migrate_in_place() {
        let root = tmp("inplace");
        fs::create_dir_all(root.join("pets/p1234567890ab")).unwrap();
        fs::write(root.join("pets/p1234567890ab/memory.md"), b"m").unwrap();
        fs::write(root.join("settings.json"), r#"{"pets":[{"id":"p1234567890ab","name":"루키"}]}"#).unwrap();
        fs::create_dir_all(root.join("characters/u0fdd34cbe9")).unwrap();
        fs::write(root.join("characters/u0fdd34cbe9/char.json"), r#"{"name":"루키"}"#).unwrap();
        fs::write(root.join("mypet.lock"), b"").unwrap();
        let m = migrate(&root, &root);
        assert!(m.ok(), "{:?}", m.left);
        assert!(root.join("Pets/루키/memory.md").is_file());
        assert!(root.join("Pets/Characters/루키/char.json").is_file());
        assert!(root.join("Data/settings.json").is_file());
        // 이름 그대로 견줌(맥·윈도우는 pets 와 Pets 를 같은 이름으로 봄)
        let mut names: Vec<String> = fs::read_dir(&root).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        assert_eq!(names, ["Data", "Pets"], "예전 꼴 폴더·비켜 둔 것·잠금은 남지 않음");
        let _ = fs::remove_dir_all(&root);
    }

    /// 0.9.73 까지의 한글 이름 → 영어: 펫·설정·캐릭터·지운 것·작업 폴더 파일이 하나도 빠지지 않고 이름만 바뀜
    #[test]
    fn upgrade_names_keeps_everything() {
        let base = tmp("upg");
        let (root, docs) = (base.join(OLD_ROOT_NAME), base.join("docs"));
        let w = |p: &Path, b: &[u8]| {
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, b).unwrap();
        };
        w(&root.join("앱 자료/settings.json"), r#"{"pets":[{"id":"p1","name":"판다","sessions":{"claude":"s-1"},"seen":{"claude":7}}],"autostart":true}"#.as_bytes());
        w(&root.join("앱 자료/옮겨 옴.json"), b"{}");
        w(&root.join("앱 자료/webview/x"), &[1u8; 300]);
        w(&root.join("펫/판다/memory.md"), "# 기억".as_bytes());
        w(&root.join("펫/판다/pet.json"), br#"{"id":"p1","name":"panda"}"#);
        w(&root.join("펫/캐릭터/팡키/char.json"), br#"{"id":"u1"}"#);
        w(&root.join("펫/지운 펫/옛 펫/history.json"), b"[]");
        w(&root.join("펫/지운 그림/옛 그림/char.json"), b"{}");
        w(&root.join("IconPet.exe"), b"exe");
        w(&docs.join("아이콘펫 작업/내 파일.txt"), b"mine");
        let before = tally(&root);
        let pets_before = tally(&root.join("펫"));
        assert!(is_root(&root), "예전 이름도 아이콘펫 폴더");
        assert_eq!(data_in(&root), root.join(OLD_APP_DATA), "바꾸기 전엔 예전 이름 그대로 씀");
        assert!(needs_upgrade(&root, Some(&docs)));
        assert!(upgrade_names(&root, Some(&docs)));
        assert!(!needs_upgrade(&root, Some(&docs)), "한 번만");
        assert_eq!(tally(&root).0, before.0, "파일 수 그대로(설정 파일만 이어 말하기 번호를 비워 다시 씀)");
        assert_eq!(tally(&root.join("Pets")), pets_before, "펫 자료는 바이트까지 그대로");
        assert_eq!(data_in(&root), root.join("Data"));
        assert!(root.join("Data/moved.json").is_file() && root.join("Data/webview/x").is_file());
        assert_eq!(fs::read(root.join("Pets/판다/memory.md")).unwrap(), "# 기억".as_bytes());
        assert!(root.join("Pets/Characters/팡키/char.json").is_file());
        assert!(root.join("Pets/Deleted Pets/옛 펫/history.json").is_file());
        assert!(root.join("Pets/Deleted Characters/옛 그림/char.json").is_file());
        assert_eq!(scan_pets(&root.join("Pets")).get("p1"), Some(&root.join("Pets/판다")), "펫은 속 번호로 그대로 찾음");
        assert!(!root.join("앱 자료").exists() && !root.join("펫").exists());
        assert_eq!(fs::read(docs.join("IconPet Work/내 파일.txt")).unwrap(), b"mine", "작업 폴더 파일 그대로");
        assert!(!docs.join("아이콘펫 작업").exists());
        let s: Value = serde_json::from_slice(&fs::read(root.join("Data/settings.json")).unwrap()).unwrap();
        assert_eq!(s["pets"][0]["name"], "판다");
        assert_eq!(s["autostart"], true, "설정 그대로");
        assert_eq!(s["pets"][0]["sessions"], json!({}), "작업 폴더 자리가 바뀌면 이어 말하기는 새로(설정에서 바꿀 때와 같음)");
        let _ = fs::remove_dir_all(&base);
    }

    /// 사람이 고른 자리(펫 자료를 옮긴 곳·고른 작업 폴더)는 그 이름 그대로 — 안쪽 이름만. 못 바꾸면 예전 이름 그대로 읽음
    #[test]
    fn upgrade_names_leaves_chosen_places() {
        let base = tmp("upg2");
        let (root, docs, away) = (base.join("D/내 자리"), base.join("docs"), base.join("E").join(OLD_PETS_ELSEWHERE));
        fs::create_dir_all(root.join(OLD_APP_DATA)).unwrap();
        fs::create_dir_all(away.join("캐릭터/팡키")).unwrap();
        fs::create_dir_all(docs.join("아이콘펫 작업")).unwrap();
        fs::create_dir_all(root.join(OLD_PETS)).unwrap(); // 옮기고 남은 빈 예전 폴더 — 펫 자료가 밖이면 건드리지 않음
        let set = json!({ "pets_home": away, "work_dir": docs.join("아이콘펫 작업"), "pets": [] });
        fs::write(root.join("앱 자료/settings.json"), set.to_string()).unwrap();
        assert!(upgrade_names(&root, Some(&docs)));
        assert!(root.join("Data/settings.json").is_file());
        assert!(away.join("Characters/팡키").is_dir() && away.is_dir(), "밖에 둔 펫 자료는 그 자리, 안쪽만");
        assert!(root.join(OLD_PETS).is_dir() && !root.join(PETS).exists());
        assert!(docs.join("아이콘펫 작업").is_dir() && !docs.join("IconPet Work").exists(), "고른 작업 폴더는 그대로");
        assert_eq!(english_root_for(&root), None, "고른 설치 자리는 그대로");
        assert_eq!(english_root_for(&default_root_named(OLD_ROOT_NAME)), Some(default_root()), "기본 자리면 바깥도 영어로");
        // 새 이름이 이미 있으면 섞지 않음(예전 것도 그대로 남음)
        let both = base.join("both");
        fs::create_dir_all(both.join(OLD_APP_DATA)).unwrap();
        fs::create_dir_all(both.join(APP_DATA)).unwrap();
        assert!(!rename_old(&both, OLD_APP_DATA, APP_DATA));
        assert!(both.join(OLD_APP_DATA).is_dir());
        let _ = fs::remove_dir_all(&base);
    }

    /// 펫 자료 옮기기: 다 옮겨지고 예전 자리는 사라짐 · 못 옮기는 자리면 예전 것 그대로
    #[test]
    fn move_pets_keeps_everything() {
        let base = tmp("mv");
        let from = base.join("a/펫");
        fs::create_dir_all(from.join("판다/회고")).unwrap();
        fs::write(from.join("판다/memory.md"), b"m").unwrap();
        fs::write(from.join("판다/회고/1.md"), b"r").unwrap();
        fs::create_dir_all(from.join("캐릭터/팡키")).unwrap();
        fs::write(from.join("캐릭터/팡키/char.json"), b"{}").unwrap();
        let want = tally(&from);
        assert!(pets_move_check(&from, &from.join("x")).is_err(), "자기 안으로는 안 됨");
        let full = base.join("full");
        fs::create_dir_all(&full).unwrap();
        fs::write(full.join("남의 것.txt"), b"x").unwrap();
        assert!(move_pets(&from, &full).is_err(), "비어 있지 않은 폴더는 안 됨");
        assert_eq!(tally(&from), want, "실패하면 예전 것 그대로");
        let to = base.join("b").join(PETS_ELSEWHERE);
        assert_eq!(move_pets(&from, &to).unwrap(), want);
        assert_eq!(tally(&to), want);
        assert!(!from.exists());
        assert_eq!(fs::read(to.join("판다/회고/1.md")).unwrap(), b"r");
        let _ = fs::remove_dir_all(&base);
    }

    /// 다른 드라이브처럼 이름 바꾸기가 안 될 때의 길(복사 → 세기) — 모자라면 만든 것을 치움
    #[test]
    fn copy_is_counted() {
        let base = tmp("copy");
        let from = base.join("x");
        fs::create_dir_all(from.join("y")).unwrap();
        fs::write(from.join("y/z"), [5u8; 300]).unwrap();
        let to = base.join("dest");
        assert_eq!(copy_checked(&from, &to).unwrap(), (1, 300));
        assert_eq!(tally(&to), tally(&from));
        assert!(copy_checked(&base.join("없음"), &base.join("dest2")).is_err());
        assert!(!base.join("dest2").exists(), "실패하면 만든 것을 치움");
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn pets_target_names() {
        let d = std::env::temp_dir().join("문서");
        assert_eq!(pets_target(&d), d.join(PETS_ELSEWHERE));
        assert_eq!(pets_target(&d.join(PETS_ELSEWHERE)), d.join(PETS_ELSEWHERE));
    }
}
