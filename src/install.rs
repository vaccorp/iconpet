//! 윈도우 설치·옮기기·지우기 — 사람이 고른 폴더 하나에 프로그램과 모든 자료가 함께
//! 들어감(0.9.66부터).
//!
//! · 처음 켤 때(받은 exe): 창 하나 — 설치할 곳(기본 C:\IconPet, 관리자 권한 필요 없음) [설치] [다른 폴더 고르기…] [취소].
//!   그 폴더 = 프로그램(IconPet.exe · Uninstall IconPet.exe) + 모든 자료(home.rs: Pets/ · Data/ — 웹뷰2 자료도 Data 안). AppData 에는 아무것도 두지 않음.
//!   폴더 이름은 영어. 0.9.73 까지의 C:\아이콘펫(앱 자료·펫)은 새 판이 처음 켤 때 C:\IconPet(Data·Pets)으로 이름만 바꿈
//!   (안쪽은 home::upgrade_names, 바깥은 이 exe 가 끝난 뒤 cmd 가 — move_root_then_launch). 사람이 고른 다른 자리는 그대로 두고 안쪽만.
//! · 이름·아이콘: 바탕화면·시작 메뉴 "아이콘펫", 앱 및 기능(설치/제거 목록) "아이콘펫" — 새 아이콘(exe 안 아이콘·아이콘펫.ico).
//! · 0.9.65 까지 깔린 PC(%LOCALAPPDATA%\mypet\app\mypet.exe 가 새 판으로 바뀌어 켜짐): 같은 창으로 자리를 고르고 다 옮김(home::migrate)
//!   → 새 자리 exe 를 켬 → 그 앱이 옮긴 수를 센 기록을 보고 예전 자리를 지움(home::finish_legacy).
//! · 스스로 업데이트는 새 자리 exe 를 바꿈(update.rs — app_exe()). 로그인할 때 켜기(HKCU Run)도 새 자리를 가리킴.
//! · 지우기: 설치 폴더의 Uninstall IconPet.exe · 시작 메뉴 "아이콘펫 제거" · 윈도우 설정 › 설치된 앱(제어판 프로그램 제거)
//!   › 아이콘펫 › 제거(= IconPet.exe --uninstall) 모두 같은 창 하나 — "펫과 설정도 지울까요? (전체 데이터)"
//!   [앱만 지우고 펫은 남기기] [펫까지 모두 지우기] [그만두기]. 켜진 앱을 먼저 끄고, 바로가기·시작 메뉴·로그인할 때 켜기·목록 줄까지 지움.
//!   앱만 지우면 Pets·Data 는 그 자리에 남아 다시 깔면(같은 자리) 그대로 이어 씀.
//!   어느 쪽이든 앱이 만든 파일(ours.rs 의 목록)만 지움 — 사람이 그 폴더들에 둔 파일은 남고, 폴더는 비었을 때만 지움. 맥도 같음.
//! · 개발·시험 실행(MYPET_DATA_DIR)은 깔지 않음. 맥은 .app 을 응용 프로그램 폴더로 옮기는 것이 관례라 자료만 문서/아이콘펫(home.rs).
#![cfg_attr(not(windows), allow(dead_code))]

use std::path::{Path, PathBuf};

/// 설치한 프로그램 이름(영문). 받는 파일·새 판 이름은 mypet 그대로(update.rs)
pub const EXE_NAME: &str = "IconPet.exe";
/// 보이는 이름 아이콘펫
pub const LINK_NAME: &str = "아이콘펫.lnk";
/// 0.4 까지의 바로가기 — 새 이름으로 만들 때 지움
#[cfg(windows)]
const OLD_LINK_NAME: &str = "mypet.lnk";
/// 앱 및 기능의 제거 단추가 부르는 말
pub const UNINSTALL_ARG: &str = "--uninstall";
/// 설치 폴더의 지우기 프로그램(IconPet.exe 와 같은 파일 — 하드 링크, 안 되면 복사). 이 이름으로 켜지면 지우기로 돎
pub const UNINSTALL_EXE: &str = "Uninstall IconPet.exe";
/// 시작 메뉴의 지우기 바로가기(보이는 이름)
pub const UNINSTALL_LINK: &str = "아이콘펫 제거.lnk";

/// 이 실행이 지우기인가 — `--uninstall` 이거나 이름이 Uninstall IconPet.exe
pub fn is_uninstall_run() -> bool {
    std::env::args().nth(1).as_deref() == Some(UNINSTALL_ARG)
        || std::env::current_exe().ok().and_then(|e| e.file_name().map(|n| n.to_string_lossy().to_lowercase())).is_some_and(|n| n.starts_with("uninstall"))
}

/// 지우기 창이 떠 있는 동안 잡아 두는 잠금(앱 자료 안) — 지우기는 따로 켜진 프로그램이라 도는 앱은 이것으로 앎
fn uninstall_lock() -> Option<std::fs::File> {
    let f = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(crate::config::data_dir().join("uninstall.lock")).ok()?;
    f.try_lock().ok()?;
    Some(f)
}

/// 지우기 창이 지금 떠 있는가
pub fn uninstalling() -> bool {
    cfg!(windows) && crate::config::data_dir().join("uninstall.lock").exists() && uninstall_lock().is_none()
}

/// 설치한 자리 = 아이콘펫 폴더
pub fn app_dir() -> PathBuf {
    crate::home::root()
}

/// 깔린 exe 자리(있든 없든)
pub fn app_exe() -> PathBuf {
    app_dir().join(EXE_NAME)
}

/// 바로가기 아이콘 파일(앱 자료 안)
pub(crate) fn ico_path() -> PathBuf {
    crate::config::data_dir().join("IconPet.ico")
}

/// 깔기: 파일이 없거나, 깔린 판을 모르거나, 이 판이 더 새 판 → 깖. 같은 판·더 새 판이 깔려 있으면 그대로.
pub fn should_install(installed: Option<&str>, exe_exists: bool, me: &str) -> bool {
    match installed {
        _ if !exe_exists => true,
        None => true,
        Some(v) => crate::platform::newer(me, v.trim()),
    }
}

/// 아이콘(.ico) — 실행 파일 안의 앱 아이콘 PNG(16·24·32 는 글자 없는 루키, 48·64·256 은 전체)를 그대로 담음
/// (윈도우 비스타부터 PNG 칸을 읽음). 실행 파일 자체 아이콘은 build.rs 가 같은 그림으로 넣음
pub fn ico() -> Vec<u8> {
    let imgs: Vec<(u32, &[u8])> = [(16, "small-16"), (24, "small-24"), (32, "small-32"), (48, "full-48"), (64, "full-64"), (256, "full-256")]
        .iter()
        .filter_map(|(n, f)| crate::assets::get(&format!("app-icon/{f}.png")).map(|(b, _)| (*n, b)))
        .collect();
    let mut out = Vec::new();
    out.extend_from_slice(&[0, 0, 1, 0]); // reserved, type 1 = icon
    out.extend_from_slice(&(imgs.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * imgs.len() as u32;
    for (n, b) in &imgs {
        let side = if *n >= 256 { 0 } else { *n as u8 };
        out.extend_from_slice(&[side, side, 0, 0]);
        out.extend_from_slice(&1u16.to_le_bytes()); // planes
        out.extend_from_slice(&32u16.to_le_bytes()); // bit count
        out.extend_from_slice(&(b.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += b.len() as u32;
    }
    for (_, b) in imgs {
        out.extend_from_slice(b);
    }
    out
}

/// 개발·시험 실행이면 깔지 않음
pub fn dev_run() -> bool {
    crate::home::dev()
}

/// 켤 때 다음 할 일
#[derive(Debug, PartialEq, Eq)]
pub enum Next {
    /// 이 프로그램이 펫으로 돎
    Run,
    /// 설치한 자리의 프로그램을 켰거나 사람이 취소함 — 이 프로그램은 끝냄
    Exit,
}

/// 고른 폴더 → 설치할 자리. 이름이 IconPet·아이콘펫 이거나 이미 아이콘펫 폴더거나 빈 폴더면 그대로, 아니면 그 안에 'IconPet'
pub fn root_for(picked: &Path) -> PathBuf {
    let n = picked.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let empty = std::fs::read_dir(picked).map(|mut r| r.next().is_none()).unwrap_or(false);
    let named = n.eq_ignore_ascii_case(crate::home::ROOT_NAME) || n == crate::home::OLD_ROOT_NAME;
    // 사람 파일과 우리 것이 섞이지 않게, 사람 파일이 든 폴더는 그대로 쓰지 않음(이름이 아이콘펫이어도 그 안에 새로)
    if crate::home::is_root(picked) || empty || (named && !picked.exists()) {
        picked.to_path_buf()
    } else {
        picked.join(crate::home::ROOT_NAME)
    }
}

/// 그 자리에 폴더를 만들고 쓸 수 있는가(시험 삼아 만든 것은 치움 — 취소하면 아무것도 남지 않게)
pub fn can_use(at: &Path) -> Result<(), String> {
    let existed = at.exists();
    std::fs::create_dir_all(at).map_err(|e| crate::lang::tf("{a0} 를 만들 수 없어요(관리자 권한이 필요한 곳일 수 있어요): {e}", &[("a0", &(at.display())), ("e", &e)]))?;
    let probe = at.join(format!(".iconpet-write-test-{}", std::process::id()));
    let r = std::fs::write(&probe, b"ok").map_err(|e| crate::lang::tf("{a0} 에 쓸 수 없어요: {e}", &[("a0", &(at.display())), ("e", &e)]));
    let _ = std::fs::remove_file(&probe);
    if !existed {
        let _ = std::fs::remove_dir(at);
    }
    r
}

#[cfg(windows)]
mod win {
    use super::*;
    use crate::config::log;
    use crate::home;
    use crate::lang;
    use rfd::{MessageButtons, MessageDialog, MessageDialogResult, MessageLevel};
    use std::fs;

    const VERSION: &str = env!("CARGO_PKG_VERSION");

    fn say(title: &str, text: &str) {
        let _ = MessageDialog::new().set_title(title).set_description(text).set_level(MessageLevel::Warning).set_buttons(MessageButtons::Ok).show();
    }

    /// 설치·옮기기 창(기본 자리를 채워 둠) → 고른 자리. 취소면 None. 시험: MYPET_INSTALL_TO=<자리> 면 창 없이 그 자리
    fn ask_root(moving: bool) -> Option<PathBuf> {
        if let Some(p) = std::env::var_os("MYPET_INSTALL_TO") {
            return Some(PathBuf::from(p));
        }
        let mut at = home::default_root();
        if can_use(&at).is_err() || crate::acl::others(&at) {
            // C:\ 에 폴더를 못 만드는 PC(회사 정책 등)·같은 PC 의 다른 계정이 이미 쓰는 자리 — 사용자 폴더 아래
            if let Some(h) = crate::config::home() {
                at = h.join(home::ROOT_NAME);
            }
        }
        loop {
            let (title, go) = if moving { (lang::t("아이콘펫 — 한 폴더로 옮기기"), lang::t("옮기기")) } else { (lang::t("아이콘펫 설치"), lang::t("설치")) };
            let other = lang::t("다른 폴더 고르기…");
            let body = if moving {
                lang::tf(
                    "아이콘펫이 이제 폴더 하나에 모두 들어가요.\n\n옮길 곳:  {at}\n\n프로그램과 펫·대화·기억·설정·기록을 모두 이 폴더로 옮겨요(펫 폴더 이름은 펫 이름). 다 옮긴 것을 센 뒤 예전 자리(AppData\\Local\\mypet)는 지워요.",
                    &[("at", &at.display())],
                )
            } else {
                let mut b = lang::tf("설치할 곳:  {at}\n\n프로그램과 펫·대화·설정·기록이 모두 이 폴더 하나에 들어가요. 관리자 권한은 필요 없어요.", &[("at", &at.display())]);
                if home::is_root(&at) {
                    b.push_str("\n\n");
                    b.push_str(lang::t("이 폴더에 남겨 둔 펫과 설정이 있어요 — 그대로 이어서 써요."));
                }
                b
            };
            let r = MessageDialog::new()
                .set_title(title)
                .set_description(&body)
                .set_level(MessageLevel::Info)
                .set_buttons(MessageButtons::YesNoCancelCustom(go.into(), other.into(), lang::t("취소").into()))
                .show();
            match r {
                MessageDialogResult::Custom(t) if t == go => match can_use(&at) {
                    Ok(()) => return Some(at),
                    Err(e) => say(lang::t(crate::config::DISPLAY_NAME), &lang::tf("{e}\n\n다른 폴더를 골라 주세요.", &[("e", &e)])),
                },
                MessageDialogResult::Custom(t) if t == other => {
                    let start = at.parent().map(Path::to_path_buf).unwrap_or_else(|| at.clone());
                    if let Some(p) = rfd::FileDialog::new().set_title(lang::t("아이콘펫을 둘 폴더 고르기 — 그 안에 'IconPet' 폴더를 만들어요")).set_directory(start).pick_folder() {
                        at = root_for(&p);
                    }
                }
                _ => return None,
            }
        }
    }

    fn quit_running(root: &Path) {
        home::quit_running(root);
    }

    /// 이 exe 를 <자리>\IconPet.exe 로(돌고 있는 예전 것은 이름을 바꿔 비켜 둠 — 다음에 켤 때 update::cleanup 이 지움)
    fn put_exe(root: &Path, me: &Path) -> Result<PathBuf, String> {
        let exe = root.join(EXE_NAME);
        if me.to_string_lossy().eq_ignore_ascii_case(&exe.to_string_lossy()) {
            return Ok(exe);
        }
        let new = root.join("IconPet.exe.new");
        fs::copy(me, &new).map_err(|e| crate::lang::tf("{a0} 에 프로그램을 두지 못했어요: {e}", &[("a0", &(root.display())), ("e", &e)]))?;
        let old = root.join("IconPet.old.exe");
        if exe.exists() {
            let _ = fs::remove_file(&old);
            fs::rename(&exe, &old).map_err(|e| {
                let _ = fs::remove_file(&new);
                crate::lang::tf("깔린 프로그램을 비키지 못했어요: {e}", &[("e", &e)])
            })?;
        }
        if let Err(e) = fs::rename(&new, &exe) {
            let _ = fs::rename(&old, &exe);
            let _ = fs::remove_file(&new);
            return Err(crate::lang::tf("프로그램을 두지 못했어요: {e}", &[("e", &e)]));
        }
        Ok(exe)
    }

    /// 설치 폴더의 Uninstall IconPet.exe — 깔린 IconPet.exe 와 같은 파일(하드 링크라 자리를 더 쓰지 않음, 안 되면 복사)
    fn put_uninstaller(root: &Path, exe: &Path) {
        let u = root.join(UNINSTALL_EXE);
        let _ = fs::remove_file(&u);
        if let Err(e) = fs::hard_link(exe, &u) {
            if let Err(e2) = fs::copy(exe, &u) {
                log(format!("설치: {UNINSTALL_EXE} 를 두지 못함: {e} · {e2}"));
            }
        }
    }

    /// 다시 적어야 하는가 — 판이 바뀌었거나, 목록 줄의 자리·판이 다르거나, 지우기 프로그램·아이콘 파일이 없음
    fn needs_register(root: &Path) -> bool {
        let ver = fs::read_to_string(home::data_in(root).join("version.txt")).ok();
        let at = crate::platform::installed_root();
        ver.as_deref().map(str::trim) != Some(VERSION)
            || crate::platform::installed_version().as_deref() != Some(VERSION)
            || !at.is_some_and(|a| a.to_string_lossy().eq_ignore_ascii_case(&root.to_string_lossy()))
            || !root.join(UNINSTALL_EXE).is_file()
            || !home::data_in(root).join("IconPet.ico").is_file()
    }

    /// 바탕화면·시작 메뉴 아이콘(아이콘펫·아이콘펫 제거) · 지우기 프로그램 · 설치된 앱 목록 줄(판·크기 — 판 올릴 때마다 새로) · 판 기록
    fn register(root: &Path, exe: &Path) -> String {
        let _ = fs::write(home::data_in(root).join("version.txt"), VERSION);
        put_uninstaller(root, exe);
        let made = make_icons(exe);
        let size_kb = (home::tally(root).1 / 1024).min(u64::from(u32::MAX)) as u32;
        if let Err(e) = crate::platform::set_uninstall_entry(root, exe, VERSION, size_kb) {
            log(format!("설치: 앱 및 기능 목록에 못 넣음: {e}"));
        }
        made
    }

    fn launch(exe: &Path) {
        let mut c = std::process::Command::new(exe);
        if let Some(d) = exe.parent() {
            c.current_dir(d);
        }
        c.env("MYPET_RELAUNCH", "1"); // 이 프로그램이 끝날 때까지 잠깐 기다렸다 켜짐
        if let Err(e) = c.spawn() {
            say(lang::t(crate::config::DISPLAY_NAME), &lang::tf("{a0} 를 켜지 못했어요: {e}", &[("a0", &exe.display()), ("e", &e)]));
        }
    }

    /// 스토어 판(store.rs) — 프로그램은 MSIX 가 깔았으니 스스로 깔지·옮기지·바로가기를 만들지 않음. 자료 폴더(IconPet)만 정함:
    /// 이미 아이콘펫 폴더인 기본 자리(사이트 판으로 쓰던 것이면 그 펫 그대로) → 없으면 C:\IconPet → 못 쓰면 사용자 폴더\IconPet
    fn setup_store() -> Next {
        let cands: Vec<PathBuf> = [Some(home::default_root()).filter(|p| !crate::acl::others(p)), crate::config::home().map(|h| h.join(home::ROOT_NAME))].into_iter().flatten().collect();
        let Some(root) = cands.iter().find(|p| home::is_root(p)).or_else(|| cands.iter().find(|p| can_use(p).is_ok())).cloned() else {
            say(lang::t(crate::config::DISPLAY_NAME), lang::t("자료를 둘 폴더를 만들 수 없어요. 폴더 권한을 확인해 주세요."));
            return Next::Exit;
        };
        if let Err(e) = fs::create_dir_all(home::data_in(&root)) {
            say(lang::t(crate::config::DISPLAY_NAME), &lang::tf("{a0} 를 만들지 못했어요: {e}", &[("a0", &root.display()), ("e", &e)]));
            return Next::Exit;
        }
        home::set_root(root.clone());
        crate::acl::secure_root(&root);
        let _ = fs::write(home::data_in(&root).join("version.txt"), VERSION);
        log(format!("스토어 판 {VERSION} · 자료 폴더 {}", root.display()));
        Next::Run
    }

    pub fn setup() -> Next {
        if home::dev() {
            home::dev_setup();
            return Next::Run;
        }
        if crate::store::on() {
            return setup_store();
        }
        let Ok(me) = std::env::current_exe() else { return Next::Run };
        let here = me.parent().map(Path::to_path_buf).unwrap_or_default();
        // 설치한 자리에서 켬 — 판이 바뀌었으면 아이콘·목록 줄을 새로, 예전 자리가 남았으면 마저 지움(뒤에서)
        if home::is_root(&here) {
            // 0.9.73 까지의 한글 이름 → 영어(켜진 예전 판을 먼저 끔). 기본 자리(C:\아이콘펫)면 바깥 폴더도 C:\IconPet 으로 — 이 exe 가 끝난 뒤
            let docs = crate::config::documents_dir();
            let outer = home::english_root_for(&here).filter(|to| !to.exists() && std::env::var_os("MYPET_NO_MOVE").is_none());
            if home::needs_upgrade(&here, Some(&docs)) || outer.is_some() {
                quit_running(&here);
                let ok = home::upgrade_names(&here, Some(&docs));
                log(format!("폴더 이름 영어로: {} · {}", here.display(), if ok { "안쪽 다 바꿈" } else { "못 바꾼 것은 다음에 다시" }));
            }
            // 자리를 먼저 정해 둠 — 정해야 위 기록이 이 폴더 기록에 남고(config::setup_done), 그 폴더째 새 자리로 옮겨짐
            home::set_root(here.clone());
            if let Some(to) = outer {
                if move_root_then_launch(&here, &to) {
                    return Next::Exit;
                }
            }
            // 이 계정만 쓰게(이번에 새로 좁혔으면 지우기 프로그램·아이콘도 새로 둠)
            if crate::acl::secure_root(&here) || needs_register(&here) {
                let made = register(&here, &me);
                log(format!("설치: {VERSION} → {} · 아이콘 {made}", me.display()));
                // 자리를 옮겼으면 로그인할 때 켜기도 새 자리로(켜 둔 사람만 — 켤 때 apply_autostart 도 다시 맞춤)
                let auto = fs::read(home::data_in(&here).join("settings.json")).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()).map(|v| v["autostart"] != false).unwrap_or(true);
                if auto {
                    let _ = crate::platform::set_autostart(true);
                }
            }
            std::thread::spawn(home::finish_legacy);
            return Next::Run;
        }
        // 이미 깔린 자리가 있음(앱 및 기능 목록) — 그 exe 를 이 판으로(더 새 판이면) 바꾸고 그것을 켬
        if let Some(root) = crate::platform::installed_root().filter(|p| home::is_root(p)) {
            home::set_root(root.clone());
            let exe = root.join(EXE_NAME);
            let installed = fs::read_to_string(home::data_in(&root).join("version.txt")).ok();
            // 이번에 새로 좁혔으면 그 전에 있던 프로그램은 믿지 않고 이 판을 둠(더 새 판이 깔려 있을 때만 그대로)
            let fresh = crate::acl::secure_root(&root) && !installed.as_deref().is_some_and(|v| crate::platform::newer(v, VERSION));
            if fresh || should_install(installed.as_deref(), exe.exists(), VERSION) {
                quit_running(&root);
                match put_exe(&root, &me) {
                    Ok(exe) => {
                        let made = register(&root, &exe);
                        log(format!("설치: 받은 {VERSION} 을 깔린 자리 {} 에 넣음 · 아이콘 {made}", root.display()));
                    }
                    Err(e) => log(format!("설치: {e}")),
                }
            }
            launch(&exe);
            return Next::Exit;
        }
        // 처음 깔기, 또는 0.9.65 까지의 자리(%LOCALAPPDATA%\mypet)에서 옮기기
        let legacy = home::legacy_dir().filter(|d| home::has_legacy(d));
        let lock = match &legacy {
            Some(old) => match home::legacy_lock(old) {
                Some(l) => Some(l),
                None => {
                    say(lang::t(crate::config::DISPLAY_NAME), lang::t("예전 아이콘펫이 아직 켜져 있어 옮기지 못했어요.\n예전 펫을 끈 뒤 아이콘펫을 다시 켜 주세요."));
                    return Next::Exit;
                }
            },
            None => None,
        };
        let Some(root) = ask_root(legacy.is_some()) else { return Next::Exit };
        if let Err(e) = fs::create_dir_all(home::data_in(&root)) {
            say(lang::t(crate::config::DISPLAY_NAME), &lang::tf("{a0} 를 만들지 못했어요: {e}", &[("a0", &root.display()), ("e", &e)]));
            return Next::Exit;
        }
        home::set_root(root.clone());
        log(format!("설치: {VERSION} · 자리 {} (받은 exe {})", root.display(), me.display()));
        crate::acl::secure_root(&root);
        if let Some(old) = &legacy {
            let m = home::migrate(old, &root);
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
        }
        drop(lock);
        let exe = match put_exe(&root, &me) {
            Ok(e) => e,
            Err(e) => {
                log(format!("설치: {e}"));
                say(lang::t(crate::config::DISPLAY_NAME), &e);
                return Next::Exit;
            }
        };
        let made = register(&root, &exe);
        log(format!("설치: 아이콘 {made}"));
        // 로그인할 때 켜기를 켜 둔 사람이면 새 자리로(켤 때 apply_autostart 가 다시 맞춤)
        let auto = fs::read(home::data_in(&root).join("settings.json")).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()).map(|v| v["autostart"] != false).unwrap_or(true);
        if auto {
            let _ = crate::platform::set_autostart(true);
        }
        launch(&exe);
        Next::Exit
    }

    /// 0.9.73 까지의 기본 자리(C:\아이콘펫) → C:\IconPet. 돌고 있는 이 exe 가 그 안에 있어 이름을 못 바꾸므로, 이 exe 가 끝난 뒤
    /// cmd 가 바꾸고(잡혀 있으면 30번까지 1초마다 다시) 새 자리 exe 를 켬. 끝내 못 바꾸면 예전 자리 exe 를 켬(MYPET_NO_MOVE — 이번엔 그대로 쓰고
    /// 다음에 켤 때 다시). 새 자리에서 켜진 앱이 바로가기·목록 줄·로그인할 때 켜기를 새 자리로 고침(needs_register). cmd 를 못 띄우면 false
    fn move_root_then_launch(from: &Path, to: &Path) -> bool {
        let (f, t) = (from.display(), to.display());
        let (new_exe, old_exe) = (to.join(EXE_NAME), from.join(EXE_NAME));
        let script = format!(
            "(for /l %i in (1,1,30) do @(if exist \"{f}\" (move \"{f}\" \"{t}\" >nul 2>nul || \"{ping}\" -n 2 127.0.0.1 >nul))) & (if exist \"{n}\" (start \"\" \"{n}\") else (start \"\" \"{o}\"))",
            ping = crate::platform::win_tool("ping.exe").display(),
            n = new_exe.display(),
            o = old_exe.display()
        );
        let mut c = std::process::Command::new(crate::platform::win_tool("cmd.exe"));
        {
            use std::os::windows::process::CommandExt;
            c.raw_arg(format!("/d /s /c \"{script}\"")).creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        c.current_dir(std::env::temp_dir()).env("MYPET_NO_MOVE", "1").env_remove("MYPET_RELAUNCH");
        match c.spawn() {
            Ok(_) => {
                log(format!("폴더 이름 영어로: {f} → {t} (이 프로그램이 끝난 뒤 바꾸고 새 자리에서 켬)"));
                true
            }
            Err(e) => {
                log(format!("폴더 이름 영어로: {f} → {t} 를 맡기지 못함: {e} — 이번엔 그대로"));
                false
            }
        }
    }

    /// 지우기 — Uninstall IconPet.exe · 시작 메뉴 "아이콘펫 제거" · 설정 › 설치된 앱 › 제거(IconPet.exe --uninstall) 모두 여기.
    /// 창 하나로 묻고(되돌릴 수 없는 일 — 첫 단추·Enter 는 펫을 남기는 쪽) 켜진 앱을 끈 뒤 지움.
    /// 시험: MYPET_UNINSTALL=all|keep 이면 묻지 않음
    pub fn uninstall() -> ! {
        let root = home::root();
        let asking = uninstall_lock();
        let pets = home::pets_home();
        let outside = !pets.starts_with(&root);
        let work = fs::read(crate::config::data_dir().join("settings.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
            .and_then(|v| v["work_dir"].as_str().map(PathBuf::from))
            .unwrap_or_else(crate::config::default_work_dir);
        let pick = match std::env::var("MYPET_UNINSTALL").as_deref() {
            Ok("all") => Some(true),
            Ok("keep") => Some(false),
            _ => {
                let keep_l = lang::t("앱만 지우고 펫은 남기기");
                let all_l = lang::t("펫까지 모두 지우기");
                let body = lang::tf(
                    "펫과 설정도 지울까요? (전체 데이터)\n\n[펫까지 모두 지우기]  프로그램과 {root}{pets_line} 안의 펫·대화·기억·설정·기록을 모두 지워요. 되돌릴 수 없어요.\n\n[앱만 지우고 펫은 남기기]  프로그램만 지우고 펫({pets})과 설정({data})은 남겨요. 다시 깔면 그대로 이어서 써요.\n\n바탕화면·시작 메뉴 아이콘, 로그인할 때 켜기, 설치된 앱 목록은 둘 다 지워요. 이 폴더들에 따로 넣어 둔 내 파일과 작업 폴더({work})의 파일은 어느 쪽이든 그대로 둬요.",
                    &[
                        ("root", &root.display()),
                        ("pets_line", &if outside { lang::tf("(밖에 둔 펫 자료 {p} 도)", &[("p", &pets.display())]) } else { String::new() }),
                        ("pets", &pets.display()),
                        ("data", &crate::config::data_dir().display()),
                        ("work", &work.display()),
                    ],
                );
                match MessageDialog::new()
                    .set_title(lang::t("아이콘펫 제거"))
                    .set_description(&body)
                    .set_level(MessageLevel::Warning)
                    .set_buttons(MessageButtons::YesNoCancelCustom(keep_l.into(), all_l.into(), lang::t("그만두기").into())) // Enter(첫 단추) = 펫은 남기기 — 되돌릴 수 없는 쪽을 기본으로 두지 않음
                    .show()
                {
                    MessageDialogResult::Custom(t) if t == all_l => Some(true),
                    MessageDialogResult::Custom(t) if t == keep_l => Some(false),
                    _ => None,
                }
            }
        };
        let Some(all) = pick else { std::process::exit(0) };
        quit_running(&root);
        for folder in [crate::platform::desktop_dir(), crate::platform::programs_dir()].into_iter().flatten() {
            for n in [LINK_NAME, OLD_LINK_NAME, UNINSTALL_LINK] {
                let _ = fs::remove_file(folder.join(n));
            }
        }
        let _ = crate::platform::set_autostart(false);
        let _ = crate::platform::remove_uninstall_entry();
        crate::platform::forget_notify();
        log(format!("지우기: {} — {}", if all { "펫까지 모두" } else { "앱만" }, root.display()));
        if let Some(old) = home::legacy_dir().filter(|d| d.is_dir()) {
            crate::ours::in_legacy(&old, all).remove(1);
        }
        if all {
            // 여기부터는 기록도 쓰지 않음 — 쓰면 지운 앱 자료가 되살아남
            drop(asking);
            for dir in data_folders() {
                crate::ours::find(&dir).remove(20);
            }
        }
        // 돌고 있는 이 프로그램(IconPet.exe 와 Uninstall IconPet.exe 는 같은 파일)은 스스로 못 지움 — 끝난 뒤 cmd 가 지우고, 폴더는 비었을 때만 지워짐
        let later: Vec<PathBuf> = crate::ours::program(&root).into_iter().filter(|p| fs::remove_file(p).is_err()).collect();
        let q = |p: &Path| format!("\"{}\"", p.display());
        let mut cmds: Vec<String> = later.iter().map(|p| format!("del /f /q {} 2>nul", q(p))).collect();
        if !fs::symlink_metadata(&root).is_ok_and(|m| m.file_type().is_symlink()) {
            cmds.push(format!("rmdir {} 2>nul", q(&root)));
        }
        let ping = q(&crate::platform::win_tool("ping.exe"));
        cmds.extend(later.iter().map(|p| format!("(if exist {} {ping} -n 2 127.0.0.1 >nul)", q(p))));
        let script = format!("for /l %i in (1,1,20) do @({})", cmds.join(" & "));
        let mut c = std::process::Command::new(crate::platform::win_tool("cmd.exe"));
        {
            use std::os::windows::process::CommandExt;
            c.raw_arg(format!("/d /s /c \"{script}\"")).creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        c.current_dir(std::env::temp_dir());
        let _ = c.spawn();
        std::process::exit(0)
    }

    /// 바탕화면·시작 메뉴 바로가기(아이콘펫) + 시작 메뉴 "아이콘펫 제거"(Uninstall IconPet.exe) → 만든 곳(기록용)
    pub fn make_icons(exe: &Path) -> String {
        let icon = ico_path();
        let _ = fs::write(&icon, ico());
        let _ = fs::remove_file(crate::config::data_dir().join("아이콘펫.ico")); // 0.9.73 까지의 이름
        let mut made = Vec::new();
        let start_menu = crate::platform::programs_dir();
        for folder in [crate::platform::desktop_dir(), start_menu.clone()].into_iter().flatten() {
            let _ = fs::remove_file(folder.join(OLD_LINK_NAME));
            let link = folder.join(LINK_NAME);
            match crate::platform::make_shortcut(&link, exe, &icon) {
                Ok(()) => made.push(link.display().to_string()),
                Err(e) => log(format!("깔기: 아이콘 {} 을 만들지 못했습니다: {e}", link.display())),
            }
        }
        let un = exe.with_file_name(UNINSTALL_EXE);
        if let Some(folder) = start_menu.filter(|_| un.is_file()) {
            let link = folder.join(UNINSTALL_LINK);
            match crate::platform::make_shortcut(&link, &un, &icon) {
                Ok(()) => made.push(link.display().to_string()),
                Err(e) => log(format!("깔기: 아이콘 {} 을 만들지 못했습니다: {e}", link.display())),
            }
        }
        if made.is_empty() { "없음".to_owned() } else { made.join(", ") }
    }
}

#[cfg(windows)]
pub use win::{make_icons, setup, uninstall};

/// 우리 자료가 든 폴더 — 펫 자료를 다른 곳에 두었으면 그 폴더, 아이콘펫 폴더(앞의 것이 이 안에 있을 수 있어 나중에)
#[cfg(any(windows, target_os = "macos"))]
fn data_folders() -> Vec<PathBuf> {
    let pets = crate::home::pets_home();
    let moved = pets != crate::home::default_pets_home();
    moved.then_some(pets).into_iter().chain([crate::home::root()]).collect()
}

/// 맥: 설정 › 앱 › [아이콘펫 지우기] — 윈도우 지우기와 같은 질문 창 → 펫까지 모두면 Some(true), 앱만이면 Some(false), 그만두면 None
#[cfg(target_os = "macos")]
pub fn ask_uninstall_mac() -> Option<bool> {
    use crate::lang;
    use rfd::{MessageButtons, MessageDialog, MessageDialogResult, MessageLevel};
    let root = crate::home::root();
    let pets = crate::home::pets_home();
    let outside = !pets.starts_with(&root);
    let keep_l = lang::t("앱만 지우고 펫은 남기기");
    let all_l = lang::t("펫까지 모두 지우기");
    let body = lang::tf(
        "펫과 설정도 지울까요? (전체 데이터)\n\n[펫까지 모두 지우기]  앱과 {root}{pets_line} 안의 펫·대화·기억·설정·기록을 모두 휴지통으로 옮겨요.\n\n[앱만 지우고 펫은 남기기]  앱만 휴지통으로 옮기고 펫({pets})과 설정({data})은 남겨요. 다시 깔면 그대로 이어서 써요.\n\n로그인할 때 켜기는 둘 다 꺼요. 이 폴더들에 따로 넣어 둔 내 파일과 작업 폴더의 파일은 어느 쪽이든 그대로 둬요.",
        &[
            ("root", &root.display()),
            ("pets_line", &if outside { lang::tf("(밖에 둔 펫 자료 {p} 도)", &[("p", &pets.display())]) } else { String::new() }),
            ("pets", &pets.display()),
            ("data", &crate::config::data_dir().display()),
        ],
    );
    match MessageDialog::new()
        .set_title(lang::t("아이콘펫 제거"))
        .set_description(&body)
        .set_level(MessageLevel::Warning)
        .set_buttons(MessageButtons::YesNoCancelCustom(keep_l.into(), all_l.into(), lang::t("그만두기").into())) // 첫 단추(Enter) = 펫은 남기기
        .show()
    {
        MessageDialogResult::Custom(t) if t == all_l => Some(true),
        MessageDialogResult::Custom(t) if t == keep_l => Some(false),
        _ => None,
    }
}

/// 맥: 응용 프로그램의 앱(.app)을 휴지통으로, 펫까지(all)면 자료 폴더도. 로그인할 때 켜기는 둘 다 끔.
/// 부르기 전에 돌던 대화를 멈춰 둘 것(App::stop_work) — 자료 폴더는 맨 끝에 보내고, 보낸 뒤에는 아무것도 다시 쓰지 않음
#[cfg(target_os = "macos")]
pub fn uninstall_mac(all: bool) {
    use crate::lang;
    use rfd::{MessageButtons, MessageDialog, MessageLevel};
    // 임시 자리에서 열렸으면 그 자리는 지울 수 없음 — 내려받은 진짜 파일을 보냄
    let bundle = crate::update::current_bundle().map(|b| crate::settle::real_bundle(&b).unwrap_or(b));
    let _ = crate::platform::set_autostart(false);
    let mut failed = Vec::new();
    match &bundle {
        Some(b) => {
            if let Err(e) = crate::platform::trash(b) {
                failed.push(format!("{} ({e})", b.display()));
            }
        }
        None => crate::config::log("지우기: 앱 묶음(.app)에서 돌고 있지 않아 앱은 그대로(개발 실행)"),
    }
    crate::config::log(format!("지우기: {} · 앱 {}", if all { "펫까지 모두(이제 자료를 휴지통으로)" } else { "앱만" }, if failed.is_empty() { "보냄".into() } else { format!("못 보냄 {}", failed.join(", ")) }));
    if all {
        let bad = trash_data(&data_folders(), crate::platform::trash);
        if !bad.is_empty() {
            crate::config::log(format!("지우기: 자료를 못 보냄 {} — 끝나면서 그대로 저장", bad.join(", ")));
        }
        failed.extend(bad);
    }
    if !failed.is_empty() {
        let _ = MessageDialog::new()
            .set_title(lang::t("아이콘펫 제거"))
            .set_description(&lang::tf("휴지통으로 옮기지 못한 것이 있어요 — Finder 에서 직접 지워 주세요.\n\n{list}", &[("list", &failed.join("\n"))]))
            .set_level(MessageLevel::Warning)
            .set_buttons(MessageButtons::Ok)
            .show();
    }
}

/// 자료 폴더의 우리 것을 휴지통으로 → 못 보낸 것. 보낸 자리는 적어 두어(config::set_gone) 앱이 끝나면서 하는 저장이 폴더를 되살리지 않게 하고,
/// 못 보낸 자리는 풀어 마지막 대화까지 그대로 저장되게 함
#[cfg(any(target_os = "macos", test))]
fn trash_data(list: &[PathBuf], trash: impl Fn(&Path) -> Result<(), String>) -> Vec<String> {
    let mut failed = Vec::new();
    for p in list {
        crate::config::set_gone(p, true);
        if !p.exists() {
            continue;
        }
        if let Err(e) = crate::ours::find(p).trash(p, &trash) {
            crate::config::set_gone(p, false);
            failed.push(format!("{} ({e})", p.display()));
        }
    }
    failed
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 이 시험 파일을 자료 폴더만 바꿔 한 번 더 띄움 — 자료 자리는 프로그램마다 한 번만 정해져 한 프로그램 안에서는 바꿀 수 없음
    fn again_with(root: &Path, test: &str, case: &str) {
        let _ = std::fs::remove_dir_all(root);
        std::fs::create_dir_all(root).unwrap();
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", &format!("install::tests::{test}"), "--ignored", "--nocapture"])
            .env("MYPET_DATA_DIR", root.join("IconPet"))
            .env("MYPET_TEST_CASE", case)
            .output()
            .unwrap();
        let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        let _ = std::fs::remove_dir_all(root);
        assert!(out.status.success() && text.contains("1 passed"), "{case}\n{text}");
    }

    /// 지운 뒤 앱이 끝나며 하는 저장 — 휴지통으로 보낸 자리는 되살아나지 않고, 못 보낸 자리에는 마지막 대화까지 남음
    #[test]
    fn uninstall_does_not_come_back() {
        for case in ["모두 보냄", "못 보냄", "밖에 둔 펫만 못 보냄", "안쪽 딴 폴더에 둔 펫만 못 보냄", "사람 파일이 섞임 · 모두 보냄"] {
            again_with(&std::env::temp_dir().join(format!("mypet-gone-{}-{}", std::process::id(), case.len())), "uninstall_case", case);
        }
    }

    #[test]
    #[ignore = "uninstall_does_not_come_back 가 자료 폴더를 바꿔 띄움"]
    fn uninstall_case() {
        let case = std::env::var("MYPET_TEST_CASE").unwrap();
        let root = crate::home::root();
        let base = root.parent().unwrap().to_owned();
        assert!(base.starts_with(std::env::temp_dir()), "사람 자료를 건드리지 않게");
        let trash_dir = base.join("휴지통");
        std::fs::create_dir_all(&trash_dir).unwrap();
        let moved = case.ends_with("펫만 못 보냄");
        if moved {
            crate::home::set_pets_home(if case.starts_with("밖") { base.join("다른 곳/IconPet Pets") } else { root.join("내 폴더/IconPet Pets") });
        }
        crate::home::note_pet("p1", "복댕이");
        let msg = |t: &str| crate::config::Msg { text: t.into(), ..Default::default() };
        let set = crate::config::Settings::default();
        set.save();
        crate::config::save_history("p1", &[msg("처음 말")]);
        let pet = crate::config::pet_dir("p1");
        assert!(pet.join("history.json").is_file() && crate::config::data_dir().join("settings.json").is_file());

        everything_the_app_writes_is_listed();
        // 사람이 둔 파일 — 앱이 만든 폴더 안에도
        let mine: Vec<PathBuf> = if case.starts_with("사람") { vec![root.join("내 글.txt"), crate::config::data_dir().join("가계부.xlsx"), root.join("Pets/사진.jpg"), pet.join("일기.txt")] } else { Vec::new() };
        for f in &mine {
            std::fs::write(f, "내 것").unwrap();
        }

        let pets = crate::home::pets_home();
        let failed = trash_data(&data_folders(), |p| {
            if case == "못 보냄" || (moved && p.starts_with(&pets)) {
                return Err("막힘".into());
            }
            std::fs::rename(p, trash_dir.join(p.file_name().unwrap())).map_err(|e| e.to_string())
        });
        // 끝나면서 하는 저장(App::shutdown)과 돌던 다른 길
        set.save();
        crate::config::save_history("p1", &[msg("처음 말"), msg("마지막 말")]);
        let _ = crate::config::clear_history("p2");
        let _ = crate::config::make_dir(&crate::config::data_dir().join("공식 펫 받기"));

        let last = || crate::config::load_history("p1").last().map(|m| m.text.clone());
        match case.as_str() {
            "모두 보냄" => {
                assert!(failed.is_empty());
                assert!(!root.exists(), "지운 폴더가 되살아남: {root:?}");
                assert!(trash_dir.join("IconPet/Pets/복댕이/history.json").is_file(), "휴지통에는 대화가 그대로(되살릴 수 있음)");
            }
            "사람 파일이 섞임 · 모두 보냄" => {
                assert!(failed.is_empty());
                let mut left = Vec::new();
                let mut dirs = vec![root.clone()];
                while let Some(d) = dirs.pop() {
                    for e in std::fs::read_dir(d).unwrap().flatten() {
                        if e.path().is_dir() { dirs.push(e.path()) } else { left.push(e.path()) }
                    }
                }
                left.sort();
                let mut want = mine.clone();
                want.sort();
                assert_eq!(left, want, "사람 파일만 남고, 끝나면서 하는 저장이 우리 것을 되살리지 않음");
                assert!(trash_dir.join("IconPet/Pets/복댕이/history.json").is_file(), "휴지통에는 대화가 그대로(되살릴 수 있음)");
            }
            "못 보냄" => {
                assert_eq!(failed.len(), 1);
                assert_eq!(last().as_deref(), Some("마지막 말"), "못 보냈으면 마지막 대화까지 저장");
            }
            _ => {
                assert_eq!(failed.len(), 1);
                assert!(!crate::config::data_dir().exists(), "보낸 설정 폴더가 되살아남");
                assert_eq!(last().as_deref(), Some("마지막 말"), "못 보낸 펫 자료에는 마지막 대화까지 저장");
            }
        }
    }

    /// 앱이 실제로 쓰는 길로 만든 파일이 모두 지우는 목록(ours.rs)에 있음 — 빠지면 지운 뒤에 남음
    fn everything_the_app_writes_is_listed() {
        use crate::config;
        let msg = |i: u64| config::Msg { seq: i, text: "말".into(), ..Default::default() };
        let data = config::data_dir();
        config::write_notices();
        let _lock = crate::platform::single_instance();
        let _asking = uninstall_lock();
        crate::platform::listen_for_show(|| {}, || {});
        crate::bridge::start(&data, |_| {});
        crate::official::forget("refbok");
        let _ = can_use(&crate::home::root());
        config::trim_history("p1", &mut (0..config::HISTORY_MAX as u64 + 5).map(msg).collect());
        config::archive_chat("p1", &[msg(1)]).unwrap();
        config::archive_chat("p1", &[msg(2)]).unwrap();
        config::trim_history("p1", &mut (0..config::HISTORY_MAX as u64 + 5).map(msg).collect());
        config::save_history("p1", &[msg(1)]);
        std::fs::write(config::memory_path("p1"), "기억").unwrap();
        std::fs::create_dir_all(config::retro_dir("p1")).unwrap();
        std::fs::write(config::retro_dir("p1").join(format!("{}.md", crate::pets::today())), "회고").unwrap();
        crate::home::note_pet("p2", "뽀삐");
        config::save_history("p2", &[msg(1)]);
        assert!(config::retire_pet("p2").is_some());
        for (dir, made) in [(crate::home::root(), &data), (crate::home::pets_home(), &crate::home::pets_home())] {
            let o = crate::ours::find(&dir);
            let odd: Vec<_> = o.unlisted().into_iter().filter(|p| !crate::home::pets_home().starts_with(p)).collect(); // 펫 자료를 넣어 둔 사람 폴더는 뺌
            assert!(odd.is_empty(), "{odd:?}");
            assert!(crate::home::tally(made).0 >= 7, "{} 에 만든 파일 {}", made.display(), crate::home::tally(made).0);
        }
        config::save_history("p1", &[config::Msg { text: "처음 말".into(), ..Default::default() }]);
    }

    /// 고른 폴더 → 설치 자리. 사람 파일이 든 폴더는 그대로 쓰지 않음(우리 것과 섞이지 않게)
    #[test]
    fn install_folder_never_holds_user_files() {
        let d = std::env::temp_dir().join(format!("mypet-rootfor-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("빈 폴더")).unwrap();
        std::fs::create_dir_all(d.join("IconPet")).unwrap();
        std::fs::write(d.join("IconPet/내 문서.txt"), b"x").unwrap();
        std::fs::create_dir_all(d.join("설치됨").join(crate::home::APP_DATA)).unwrap();
        std::fs::write(d.join("설치됨/Data/iconpet.log"), b"x").unwrap();
        // 'Data' 는 흔한 이름 — 그것만 보고 아이콘펫 폴더로 알면 안 됨
        std::fs::create_dir_all(d.join("작업/Data")).unwrap();
        std::fs::write(d.join("작업/Data/settings.json"), br#"{"theme":"dark"}"#).unwrap();
        std::fs::write(d.join("작업/내 문서.txt"), b"x").unwrap();
        assert!(!crate::home::is_root(&d.join("작업")));
        assert_eq!(root_for(&d.join("작업")), d.join("작업").join(crate::home::ROOT_NAME), "사람의 Data 폴더가 있는 자리는 그 안에 새로");
        assert_eq!(root_for(&d.join("빈 폴더")), d.join("빈 폴더"));
        assert_eq!(root_for(&d.join("새 아이콘펫").with_file_name("아이콘펫")), d.join("아이콘펫"), "없는 아이콘펫 폴더는 그대로");
        assert_eq!(root_for(&d.join("IconPet")), d.join("IconPet").join(crate::home::ROOT_NAME), "사람 파일이 든 IconPet 폴더는 그 안에 새로");
        assert_eq!(root_for(&d.join("설치됨")), d.join("설치됨"), "이미 아이콘펫 폴더면 그대로");
        assert_eq!(root_for(&d), d.join(crate::home::ROOT_NAME), "다른 것이 든 폴더는 그 안에");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn when() {
        assert!(should_install(None, false, "0.2.1"), "처음");
        assert!(should_install(Some("0.2.1"), false, "0.2.1"), "판은 적혀 있는데 파일이 없음");
        assert!(!should_install(Some("0.2.1"), true, "0.2.1"), "같은 판은 그대로(아이콘을 되살리지 않음)");
        assert!(should_install(Some("0.2.0\n"), true, "0.2.1"), "새 판");
        assert!(!should_install(Some("0.2.4"), true, "0.2.1"), "더 새 판이 깔려 있으면 그대로");
    }

    #[test]
    fn icon_file() {
        let b = ico();
        assert_eq!(&b[..4], &[0, 0, 1, 0]);
        assert_eq!(u16::from_le_bytes([b[4], b[5]]), 6, "16·24·32·48·64·256 여섯 장");
        let sides: Vec<u8> = (0..6).map(|i| b[6 + 16 * i]).collect();
        assert_eq!(sides, [16, 24, 32, 48, 64, 0], "256 은 칸에 0 으로");
        let mut end = 6 + 16 * 6;
        for i in 0..6 {
            let e = &b[6 + 16 * i..6 + 16 * (i + 1)];
            let size = u32::from_le_bytes(e[8..12].try_into().unwrap()) as usize;
            let off = u32::from_le_bytes(e[12..16].try_into().unwrap()) as usize;
            assert_eq!(off, end, "그림이 차례로 붙음");
            assert_eq!(&b[off..off + 8], b"\x89PNG\r\n\x1a\n", "PNG 그대로");
            end = off + size;
        }
        assert_eq!(b.len(), end);
    }

    /// 앱 아이콘 원본(1254×1254 — 둥근 네모 바깥이 검정) → assets/app-icon/ 의 크기별 PNG.
    /// 그림은 그대로: 바깥 검정만 투명으로(모서리에서 이어진 검정 칸), 테두리 1~2점은 밝기로 반투명. 줄이기만 함.
    ///   full-*  : 아이콘 전체(윈도우 큰 아이콘 48·64·256)
    ///   mac-1024: 맥 아이콘 격자(1024 안에 824 — 다른 맥 앱과 같은 크기로 보이게)
    ///   small-* : 작은 자리(트레이·메뉴 막대·작업 표시줄·윈도우 작은 아이콘 16·24·32)는 글자 없이 루키 부분만 잘라 둥근 네모로
    /// MYPET_ICON_SRC=~/Downloads/iconpet-site-1216/iconpet-icon.png [MYPET_ICON_CROP=x,y,크기] cargo test app_icon_make -- --ignored --nocapture
    #[test]
    #[ignore]
    fn app_icon_make() {
        use image::{Rgba, RgbaImage, imageops};
        let src = image::open(std::env::var("MYPET_ICON_SRC").expect("MYPET_ICON_SRC")).unwrap().to_rgba8();
        let (w, h) = src.dimensions();
        let m = |p: &Rgba<u8>| p[0].max(p[1]).max(p[2]);
        // 1) 둥근 네모(원본에서 잰 자리: x 58..1197, y 52..1205, 모서리 반지름 260 — MYPET_ICON_RECT 로 바꿈) 안은 그대로.
        //    바깥(검정 바탕 위 빛·안테나)은 "검정 위에 더한 빛"으로 보고 밝기를 알파로: 안테나(밝기 250)는 불투명, 번짐은 옅게, 아주 어두운 데는 투명.
        let rect: Vec<f32> = std::env::var("MYPET_ICON_RECT").unwrap_or_else(|_| "58,52,1197,1205,260".into()).split(',').map(|s| s.trim().parse().unwrap()).collect();
        let (rx0, ry0, rx1, ry1, rr) = (rect[0], rect[1], rect[2] + 1.0, rect[3] + 1.0, rect[4]);
        // 둥근 네모 테두리까지의 거리(안쪽이면 음수)
        let sd = |x: f32, y: f32| {
            let (cx, cy) = ((rx0 + rx1) / 2.0, (ry0 + ry1) / 2.0);
            let (qx, qy) = ((x - cx).abs() - ((rx1 - rx0) / 2.0 - rr), (y - cy).abs() - ((ry1 - ry0) / 2.0 - rr));
            (qx.max(0.0).hypot(qy.max(0.0))) + qx.max(qy).min(0.0) - rr
        };
        let mut img = src.clone();
        for (x, y, p) in img.enumerate_pixels_mut() {
            if sd(x as f32 + 0.5, y as f32 + 0.5) < -1.5 {
                continue;
            }
            let a = ((f32::from(m(p)) - 20.0) / (230.0 - 20.0)).clamp(0.0, 1.0);
            if a <= 0.0 {
                *p = Rgba([0, 0, 0, 0]);
            } else if a < 1.0 {
                for c in 0..3 {
                    p[c] = (f32::from(p[c]) / a).min(255.0) as u8;
                }
                p[3] = (a * 255.0) as u8;
            }
        }
        // 2) 둥근 네모를 가운데에 두는 정사각형(위로 나온 안테나가 들어가게 둘레 34 더)
        let (cx, cy) = (((rx0 + rx1) / 2.0) as i64, ((ry0 + ry1) / 2.0) as i64);
        let side = (rx1 - rx0).max(ry1 - ry0) as i64 + 68;
        let mut master = RgbaImage::new(side as u32, side as u32);
        imageops::overlay(&mut master, &img, side / 2 - cx, side / 2 - cy);
        println!("원본 {w}×{h} · 둥근 네모 {rx0}..{rx1} × {ry0}..{ry1} r {rr} → 정사각 {side}");
        // 줄일 때 투명 가장자리가 검게 번지지 않게 곱한 알파로 줄임
        let shrink = |im: &RgbaImage, n: u32| -> RgbaImage {
            let mut pm = im.clone();
            for p in pm.pixels_mut() {
                for c in 0..3 {
                    p[c] = (u16::from(p[c]) * u16::from(p[3]) / 255) as u8;
                }
            }
            let mut r = imageops::resize(&pm, n, n, imageops::FilterType::Lanczos3);
            for p in r.pixels_mut() {
                if p[3] > 0 {
                    for c in 0..3 {
                        p[c] = (u16::from(p[c]) * 255 / u16::from(p[3])).min(255) as u8;
                    }
                }
            }
            r
        };
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/app-icon");
        std::fs::create_dir_all(&dir).unwrap();
        for n in [48, 64, 256] {
            shrink(&master, n).save(dir.join(format!("full-{n}.png"))).unwrap();
        }
        let mut mac = RgbaImage::new(1024, 1024);
        let n = (824.0 * side as f32 / (ry1 - ry0)).round() as u32;
        imageops::overlay(&mut mac, &shrink(&master, n), i64::from((1024 - n) / 2), i64::from((1024 - n) / 2));
        mac.save(dir.join("mac-1024.png")).unwrap();
        // 3) 작은 자리: 루키 부분(원본 좌표)을 잘라 둥근 네모(모서리 반지름 22%)로
        let crop: Vec<u32> = std::env::var("MYPET_ICON_CROP").unwrap_or_else(|_| "380,40,780".into()).split(',').map(|s| s.trim().parse().unwrap()).collect();
        let (cx, cy, cs) = (crop[0], crop[1], crop[2]);
        let mut small = imageops::crop_imm(&src, cx, cy, cs, cs).to_image();
        let r = cs as f32 * 0.22;
        for (x, y, p) in small.enumerate_pixels_mut() {
            let mut cov = 0;
            for sy in 0..4 {
                for sx in 0..4 {
                    let (fx, fy) = (x as f32 + (sx as f32 + 0.5) / 4.0, y as f32 + (sy as f32 + 0.5) / 4.0);
                    let dx = (r - fx).max(fx - (cs as f32 - r)).max(0.0);
                    let dy = (r - fy).max(fy - (cs as f32 - r)).max(0.0);
                    if dx * dx + dy * dy <= r * r {
                        cov += 1;
                    }
                }
            }
            p[3] = (u32::from(p[3]) * cov / 16) as u8;
        }
        for n in [16, 24, 32, 44, 64] {
            shrink(&small, n).save(dir.join(format!("small-{n}.png"))).unwrap();
        }
        println!("→ {}", dir.display());
    }
}
