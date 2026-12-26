//! 맥 — 창 자리(포인트, 주 모니터 왼쪽 위 원점으로 뒤집음)·마우스·열기·로그인할 때 켜기(LaunchAgent)·로그인 터미널.

use crate::geom::{Rect, Screen};
use objc2::MainThreadMarker;
use objc2_app_kit::{NSEvent, NSScreen, NSWindow, NSWindowCollectionBehavior};
use std::ffi::c_void;
use objc2_foundation::{NSPoint, NSRect, NSSize};
use std::path::Path;
use std::process::Command;
use tao::platform::macos::WindowExtMacOS;
use tao::window::Window;

pub const OS: &str = "mac";

// ---------- 모니터·창 자리 ----------

fn primary_height() -> f64 {
    MainThreadMarker::new()
        .and_then(|mtm| NSScreen::screens(mtm).firstObject())
        .map(|s| s.frame().size.height)
        .unwrap_or(0.0)
}

fn flip(r: NSRect, ph: f64) -> Rect {
    Rect::new(r.origin.x, ph - (r.origin.y + r.size.height), r.size.width, r.size.height)
}

pub fn screens() -> Vec<Screen> {
    let Some(mtm) = MainThreadMarker::new() else { return Vec::new() };
    let list = NSScreen::screens(mtm);
    let ph = list.firstObject().map(|s| s.frame().size.height).unwrap_or(0.0);
    list.iter().map(|s| Screen { frame: flip(s.frame(), ph), work: flip(s.visibleFrame(), ph) }).collect()
}

fn ns_window(w: &Window) -> &NSWindow {
    unsafe { &*(w.ns_window() as *const NSWindow) }
}

pub fn window_frame(w: &Window) -> Rect {
    flip(ns_window(w).frame(), primary_height())
}

pub fn set_window_frame(w: &Window, r: Rect) {
    let ph = primary_height();
    let rect = NSRect::new(NSPoint::new(r.x, ph - r.y - r.h), NSSize::new(r.w, r.h));
    ns_window(w).setFrame_display(rect, true);
}

pub fn set_window_pos(w: &Window, x: f64, y: f64) {
    let ph = primary_height();
    ns_window(w).setFrameTopLeftPoint(NSPoint::new(x, ph - y));
}

// ---------- 전체 화면 ----------

#[repr(C)]
#[derive(Default)]
struct CGRect {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGWindowListCopyWindowInfo(option: u32, relative_to: u32) -> *const c_void;
    fn CGRectMakeWithDictionaryRepresentation(dict: *const c_void, rect: *mut CGRect) -> bool;
    static kCGWindowBounds: *const c_void;
    static kCGWindowLayer: *const c_void;
    static kCGWindowOwnerPID: *const c_void;
    static kCGWindowAlpha: *const c_void;
    static kCGWindowNumber: *const c_void;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFArrayGetCount(a: *const c_void) -> isize;
    fn CFArrayGetValueAtIndex(a: *const c_void, i: isize) -> *const c_void;
    fn CFDictionaryGetValue(d: *const c_void, key: *const c_void) -> *const c_void;
    fn CFNumberGetValue(n: *const c_void, kind: isize, out: *mut c_void) -> bool;
    fn CFRelease(cf: *const c_void);
}

fn cf_f64(d: *const c_void, key: *const c_void) -> Option<f64> {
    let n = unsafe { CFDictionaryGetValue(d, key) };
    let mut v = 0f64;
    (!n.is_null() && unsafe { CFNumberGetValue(n, 13 /* kCFNumberDoubleType */, &mut v as *mut f64 as *mut c_void) }).then_some(v)
}

/// 전체 화면 프로그램이 떠 있는 모니터: 지금 보이는 보통 높이(0) 창 가운데 다른 프로그램 창이 모니터 전체(메뉴 막대 자리까지)를 덮음.
/// 창 이름은 안 읽음(화면 기록 권한 필요 없음)
pub fn fullscreen_screens() -> Vec<Rect> {
    let frames: Vec<Rect> = screens().into_iter().map(|s| s.frame).collect();
    let me = std::process::id() as f64;
    let mut out: Vec<Rect> = Vec::new();
    unsafe {
        // 화면에 보이는 창만 + 바탕화면 그림 뺌
        let list = CGWindowListCopyWindowInfo((1 << 0) | (1 << 4), 0);
        if list.is_null() {
            return out;
        }
        for i in 0..CFArrayGetCount(list) {
            let d = CFArrayGetValueAtIndex(list, i);
            if d.is_null() || cf_f64(d, kCGWindowLayer) != Some(0.0) || cf_f64(d, kCGWindowOwnerPID) == Some(me) {
                continue;
            }
            if cf_f64(d, kCGWindowAlpha).is_some_and(|a| a <= 0.0) {
                continue;
            }
            let b = CFDictionaryGetValue(d, kCGWindowBounds);
            let mut r = CGRect::default();
            if b.is_null() || !CGRectMakeWithDictionaryRepresentation(b, &mut r) {
                continue;
            }
            let win = Rect::new(r.x, r.y, r.w, r.h); // 주 모니터 왼쪽 위 원점(screens 와 같음)
            for f in &frames {
                if super::covers_screen(&win, f) && !out.iter().any(|o| o.x == f.x && o.y == f.y) {
                    out.push(*f);
                }
            }
        }
        CFRelease(list);
    }
    out
}

/// 다른 프로그램 창(앞에서부터): (창 번호, 자리(포인트, 주 모니터 왼쪽 위 원점), 맨 앞 프로그램의 맨 앞 창인지 = 작업하는 창).
/// 지금 보이는 보통 높이(0) 창만, 우리 창·투명 창·아주 작은 창은 뺌. 창 이름·내용은 안 읽음(화면 기록 권한 필요 없음)
pub fn other_windows() -> Vec<(u64, Rect, bool)> {
    let me = std::process::id() as f64;
    let front = objc2_app_kit::NSWorkspace::sharedWorkspace().frontmostApplication().map(|a| a.processIdentifier() as f64);
    let mut out: Vec<(u64, Rect, bool)> = Vec::new();
    let mut act_done = false;
    unsafe {
        let list = CGWindowListCopyWindowInfo((1 << 0) | (1 << 4), 0);
        if list.is_null() {
            return out;
        }
        for i in 0..CFArrayGetCount(list) {
            if out.len() >= 40 {
                break;
            }
            let d = CFArrayGetValueAtIndex(list, i);
            if d.is_null() || cf_f64(d, kCGWindowLayer) != Some(0.0) {
                continue;
            }
            let pid = cf_f64(d, kCGWindowOwnerPID);
            if pid == Some(me) || cf_f64(d, kCGWindowAlpha).is_some_and(|a| a <= 0.05) {
                continue;
            }
            let b = CFDictionaryGetValue(d, kCGWindowBounds);
            let mut r = CGRect::default();
            if b.is_null() || !CGRectMakeWithDictionaryRepresentation(b, &mut r) || r.w < 80.0 || r.h < 40.0 {
                continue;
            }
            let id = cf_f64(d, kCGWindowNumber).unwrap_or(i as f64) as u64;
            let act = !act_done && pid.is_some() && pid == front;
            act_done |= act;
            out.push((id, Rect::new(r.x, r.y, r.w, r.h), act));
        }
        CFRelease(list);
    }
    out
}

/// 내려받기 폴더(펫 묶음 고르기 처음 자리)
pub fn downloads_dir() -> Option<std::path::PathBuf> {
    crate::config::home().map(|h| h.join("Downloads"))
}

/// 바탕화면 아이콘 (번호, 자리, 이름) — 맥은 손쉬운 사용 권한 없이는 못 읽어서 안 함
pub fn desktop_icons() -> Vec<(u64, Rect, String)> {
    Vec::new()
}

/// 다른 프로그램의 전체 화면 공간에도 펫이 함께 뜨게(켬) / 안 뜨게(끔)
pub fn set_over_fullscreen(w: &Window, on: bool) {
    let win = ns_window(w);
    let mut b = win.collectionBehavior();
    if on {
        b |= NSWindowCollectionBehavior::FullScreenAuxiliary;
    } else {
        b &= !NSWindowCollectionBehavior::FullScreenAuxiliary;
    }
    win.setCollectionBehavior(b);
}

/// CSS px 하나가 화면 단위로 몇인가(맥은 포인트 = CSS px)
pub fn css_factor(_w: &Window) -> f64 {
    1.0
}

/// 화면 판: 맥은 마우스 통과를 켰다 끄는 방식(setIgnoresMouseEvents 가 확실함) — 창 모양은 윈도우만
pub const SHAPE_CLICKS: bool = false;

pub fn set_shape(_w: &Window, _rects: Option<&[Rect]>) -> bool {
    false
}

/// 화면 판 스스로 보기 — 맥은 보지 않음
pub fn takes_mouse_at(_w: &Window, _x: f64, _y: f64) -> Option<bool> {
    None
}

/// 마우스 자리(화면 단위)와 왼쪽 단추가 눌렸는지
pub fn mouse() -> Option<(f64, f64, bool)> {
    let p = NSEvent::mouseLocation();
    let pressed = NSEvent::pressedMouseButtons() & 1 != 0;
    Some((p.x, primary_height() - p.y, pressed))
}

/// 펫을 오른쪽 클릭하면 트레이와 같은 메뉴를 마우스 자리에
pub fn show_menu(w: &Window, menu: &tray_icon::menu::Menu) {
    use tray_icon::menu::ContextMenu;
    unsafe {
        menu.show_context_menu_for_nsview(w.ns_view() as *const std::ffi::c_void, None);
    }
}

// ---------- 열기 ----------

/// 확인을 거친 주소(open_url·open_link)를 기본 앱으로
pub(super) fn open_address(u: &str) {
    let _ = Command::new("/usr/bin/open").arg(u).spawn();
}

/// 시스템 알림(알림 센터) — 말로 맡긴 알림이 울릴 때(remind.rs). sound: 앱 소리가 켜져 있을 때만 알림 소리.
/// 앱 번들 이름(아이콘펫)으로 보냄(UNUserNotificationCenter) — 예전 osascript 는 보낸 이가 '스크립트 편집기'로 보였음.
/// 권한 창은 맥이 앱 이름으로 첫 알림 때 한 번만 띄움(우리가 창을 띄우지 않음). 번들 밖(cargo run)에서는 osascript 로 대신.
pub fn notify(title: &str, body: &str, sound: bool) {
    use block2::RcBlock;
    use objc2::runtime::ProtocolObject;
    use objc2::rc::Retained;
    use objc2::runtime::Bool;
    use objc2_foundation::{NSBundle, NSError, NSString};
    use objc2_user_notifications::{
        UNAuthorizationOptions, UNMutableNotificationContent, UNNotificationRequest, UNNotificationSound, UNUserNotificationCenter,
    };
    if NSBundle::mainBundle().bundleIdentifier().is_none() {
        return notify_osascript(title, body, sound);
    }
    let center = UNUserNotificationCenter::currentNotificationCenter();
    static DELEGATE: std::sync::Once = std::sync::Once::new();
    DELEGATE.call_once(|| {
        // 앱이 앞에 있을 때도 알림이 뜨게(받는 쪽을 정하지 않으면 맥은 앞에 있는 앱의 알림을 숨김). 위임은 약한 참조라 일부러 남겨 둠
        let d = notify_delegate::NotifyDelegate::new();
        center.setDelegate(Some(ProtocolObject::from_ref(&*d)));
        std::mem::forget(d);
    });
    let content = UNMutableNotificationContent::new();
    content.setTitle(&NSString::from_str(title));
    content.setBody(&NSString::from_str(body));
    if sound {
        content.setSound(Some(&UNNotificationSound::defaultSound()));
    }
    let id = NSString::from_str(&format!("iconpet-{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let req = UNNotificationRequest::requestWithIdentifier_content_trigger(&id, &content, None);
    let center2: Retained<UNUserNotificationCenter> = center.clone();
    // 이미 허용·거절을 정했으면 창 없이 바로 결과가 오고, 처음이면 이때 한 번 묻는다. 허용됐을 때만 알림을 올림.
    let handler = RcBlock::new(move |granted: Bool, err: *mut NSError| {
        if granted.as_bool() {
            center2.addNotificationRequest_withCompletionHandler(&req, None);
        } else {
            let why = unsafe { err.as_ref() }.map(|e| e.localizedDescription().to_string()).unwrap_or_else(|| "알림 허용 안 함".into());
            crate::config::log(format!("알림 못 보냄: {why}"));
        }
    });
    center.requestAuthorizationWithOptions_completionHandler(UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound, &handler);
}

mod notify_delegate {
    use block2::DynBlock;
    use objc2::rc::Retained;
    use objc2::runtime::NSObject;
    use objc2::{define_class, msg_send, AnyThread};
    use objc2_foundation::NSObjectProtocol;
    use objc2_user_notifications::{UNNotification, UNNotificationPresentationOptions, UNUserNotificationCenter, UNUserNotificationCenterDelegate};

    define_class!(
        #[unsafe(super(NSObject))]
        #[name = "IconPetNotifyDelegate"]
        pub struct NotifyDelegate;

        unsafe impl NSObjectProtocol for NotifyDelegate {}

        unsafe impl UNUserNotificationCenterDelegate for NotifyDelegate {
            #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
            fn will_present(&self, _center: &UNUserNotificationCenter, _n: &UNNotification, done: &DynBlock<dyn Fn(UNNotificationPresentationOptions)>) {
                done.call((UNNotificationPresentationOptions::Banner | UNNotificationPresentationOptions::List | UNNotificationPresentationOptions::Sound,));
            }
        }
    );

    impl NotifyDelegate {
        pub fn new() -> Retained<Self> {
            let this = Self::alloc().set_ivars(());
            unsafe { msg_send![super(this), init] }
        }
    }
}

fn notify_osascript(title: &str, body: &str, sound: bool) {
    let q = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"").replace(['\n', '\r'], " ");
    let script = format!("display notification \"{}\" with title \"{}\"{}", q(body), q(title), if sound { " sound name \"Glass\"" } else { "" });
    if let Ok(mut c) = Command::new("/usr/bin/osascript").arg("-e").arg(script).spawn() {
        std::thread::spawn(move || c.wait()); // 끝난 것을 거둠(좀비 안 남게)
    }
}

/// 폴더·파일을 Finder(또는 기본 앱)로
/// 휴지통으로(Finder 의 휴지통으로 이동과 같음 — 되살릴 수 있음)
pub fn trash(p: &Path) -> Result<(), String> {
    use objc2_foundation::{NSFileManager, NSString, NSURL};
    let url = NSURL::fileURLWithPath(&NSString::from_str(&p.to_string_lossy()));
    NSFileManager::defaultManager().trashItemAtURL_resultingItemURL_error(&url, None).map_err(|e| e.localizedDescription().to_string())
}

pub fn open_path(p: &Path) {
    let _ = run_and_reap(Command::new("/usr/bin/open").arg(p));
}

/// 띄우고 끝나면 거둠 — 안 거두면 열 때마다 끝난 프로그램(좀비)이 앱을 끌 때까지 하나씩 남음
fn run_and_reap(cmd: &mut Command) -> Option<u32> {
    let mut c = cmd.spawn().ok()?;
    let pid = c.id();
    std::thread::spawn(move || c.wait());
    Some(pid)
}

// ---------- 자식 프로그램 ----------

/// AI 프로그램을 부름(윈도우는 npm 껍데기를 풀어 부름)
pub fn program(p: &Path, _path: &str) -> Command {
    Command::new(p)
}

/// Claude Code·Codex 를 따로 무리(프로세스 그룹)로 띄움 — 멈출 때 그 아래 명령까지 함께 끝냄
pub fn prepare_child(cmd: &mut Command) {
    use std::os::unix::process::CommandExt;
    cmd.process_group(0);
}

/// 그 무리를 통째로 끝냄(TERM, 1초 뒤에도 남았으면 KILL).
/// Claude Code 는 도구 명령(Bash)을 따로 무리(setpgid)로 띄워서 무리만 끄면 그 명령이 남았음 —
/// 끄기 전에 그 아래 자손을 모두 찾아 그 무리까지 함께 끔(앱 자신의 무리는 빼고).
pub fn kill_tree(pid: u32) {
    let mut targets: Vec<String> = vec![format!("-{pid}")];
    let own = unsafe { getpgrp() };
    for (p, g) in descendants(pid) {
        targets.push(p.to_string());
        if g > 1 && g != own && g != pid as i32 {
            let t = format!("-{g}");
            if !targets.contains(&t) {
                targets.push(t);
            }
        }
    }
    let send = |sig: &str, t: &[String]| {
        let mut args = vec![sig.to_owned(), "--".to_owned()];
        args.extend(t.iter().cloned());
        // 이미 끝난 것은 "No such process" — 조용히 넘김
        let _ = Command::new("/bin/kill").args(&args).stderr(std::process::Stdio::null()).status();
    };
    send("-TERM", &targets);
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(1000));
        send("-KILL", &targets);
    });
}

unsafe extern "C" {
    fn getpgrp() -> i32;
}

/// pid 아래 자손 (pid, 무리) — ps 한 번으로
fn descendants(root: u32) -> Vec<(u32, i32)> {
    let Ok(out) = Command::new("/bin/ps").args(["-axo", "pid=,ppid=,pgid="]).output() else { return Vec::new() };
    let rows: Vec<(u32, u32, i32)> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| {
            let mut it = l.split_whitespace();
            Some((it.next()?.parse().ok()?, it.next()?.parse().ok()?, it.next()?.parse().ok()?))
        })
        .collect();
    let mut found = Vec::new();
    let mut todo = vec![root];
    while let Some(parent) = todo.pop() {
        for &(p, pp, g) in &rows {
            if pp == parent && p != root && !found.iter().any(|&(q, _)| q == p) {
                found.push((p, g));
                todo.push(p);
            }
        }
    }
    found
}

/// 로그인 명령을 사람이 볼 수 있는 터미널 창에서 — `<프로그램> auth login` 처럼.
/// 데이터 폴더에 .command 파일을 쓰고 터미널로 연다(브라우저가 열리고, 끝나면 앱이 상태를 다시 읽음).
pub fn open_login_terminal(name: &str, program: &Path, args: &[&str], path_env: &str) -> Result<(), String> {
    let cmd = std::iter::once(super::sh_quote(&program.to_string_lossy()))
        .chain(args.iter().map(|a| super::sh_quote(a)))
        .collect::<Vec<_>>()
        .join(" ");
    open_script(name, crate::lang::t("로그인을 시작해요. 브라우저가 열리면 로그인해 주세요."), &cmd, path_env)
}

/// Claude Code 가 없을 때: 공식 설치(`curl -fsSL https://claude.ai/install.sh | bash` → ~/.local/bin/claude)에 이어 웹 로그인
pub fn open_claude_install_terminal(path_env: &str) -> Result<(), String> {
    open_script(
        "claude-install",
        crate::lang::t("Claude Code 를 깔고 있어요. 다 깔리면 브라우저에 로그인 화면이 열려요."),
        "curl -fsSL https://claude.ai/install.sh | bash && \"$HOME/.local/bin/claude\" auth login",
        path_env,
    )
}

/// 안티그래비티 CLI(agy)·OpenCode 가 없을 때: 공식 설치 스크립트(→ ~/.local/bin/agy · ~/.opencode/bin/opencode), agy 는 이어 로그인.
/// 안티그래비티 '앱'만 깔린 컴퓨터에도 CLI 는 따로 깔아야 함(앱 묶음엔 agy 가 없음)
pub fn open_cli_install_terminal(provider: &str, path_env: &str) -> Result<(), String> {
    match provider {
        "gemini" => open_script(
            "agy-install",
            crate::lang::t("안티그래비티 CLI(agy)를 깔고 있어요. 다 깔리면 브라우저에 로그인 화면이 열려요."),
            "curl -fsSL https://antigravity.google/cli/install.sh | bash && A=\"$(command -v agy || echo \"$HOME/.local/bin/agy\")\" && \"$A\" login",
            path_env,
        ),
        "opencode" => open_script("opencode-install", crate::lang::t("OpenCode 를 깔고 있어요."), "curl -fsSL https://opencode.ai/v2/install | bash", path_env),
        _ => Err(crate::lang::t("이 프로그램은 설치 페이지에서 깔아 주세요").into()),
    }
}

fn open_script(name: &str, hello: &str, cmd: &str, path_env: &str) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let file = crate::config::data_dir().join(format!("login-{name}.command"));
    let body = format!(
        "#!/bin/zsh\nexport PATH={path}\nclear\necho {hello}\necho\n{cmd}\necho\necho {bye}\n",
        bye = super::sh_quote(crate::lang::t("끝났어요. 이 창은 닫아도 돼요 — mypet 이 저절로 알아채요.")),
        path = super::sh_quote(path_env),
        hello = super::sh_quote(hello),
    );
    std::fs::write(&file, body).map_err(|e| e.to_string())?;
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o700)).map_err(|e| e.to_string())?;
    Command::new("/usr/bin/open").args(["-a", "Terminal"]).arg(&file).spawn().map_err(|e| e.to_string())?;
    Ok(())
}

/// 이 펫 말고 떠 있는 mypet 프로그램을 끔 → 끈 수(새 판이 이어받을 때, 끝내 달라는 말을 못 알아듣는 옛 판)
pub fn kill_other_instances() -> usize {
    let me = std::process::id();
    let Ok(out) = Command::new("/usr/bin/pgrep").args(["-x", "mypet"]).output() else { return 0 };
    let mut n = 0;
    for pid in String::from_utf8_lossy(&out.stdout).lines().filter_map(|l| l.trim().parse::<u32>().ok()) {
        if pid != me {
            let _ = Command::new("/bin/kill").arg(pid.to_string()).status();
            n += 1;
        }
    }
    n
}

// ---------- 로그인할 때 켜기(LaunchAgent) ----------

/// ~/Library/LaunchAgents/<번들 ID>.plist — 다음 로그인 때 `open -a <앱>` 으로 켬(지금 바로 켜지는 않음).
/// 앱 묶음(.app) 안에서 돌 때만(개발용 실행 파일이면 아무것도 안 함).
pub fn set_autostart(on: bool) -> Result<(), String> {
    let home = crate::config::home().ok_or("집 폴더를 모름")?;
    let id = crate::config::BUNDLE_ID;
    let plist = home.join(format!("Library/LaunchAgents/{id}.plist"));
    if !on {
        if plist.exists() {
            std::fs::remove_file(&plist).map_err(|e| e.to_string())?;
        }
        return Ok(());
    }
    // 임시 자리는 끄면 없어짐 — 적어 두면 다음 로그인 때 못 켬. 예전 판이 적어 둔 것도 지움
    if crate::settle::temp() {
        if std::fs::read_to_string(&plist).is_ok_and(|s| s.contains("/AppTranslocation/")) {
            let _ = std::fs::remove_file(&plist);
        }
        return Err(crate::lang::t("응용 프로그램으로 옮긴 뒤에 켤 수 있어요").into());
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let app = exe
        .ancestors()
        .nth(3)
        .filter(|p| p.extension().is_some_and(|e| e == "app"))
        .ok_or_else(|| "앱 묶음(.app) 안에서 돌 때만 됩니다".to_owned())?;
    let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let body = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n  <key>Label</key><string>{id}</string>\n  <key>ProgramArguments</key><array><string>/usr/bin/open</string><string>-a</string><string>{}</string></array>\n  <key>RunAtLoad</key><true/>\n  <key>LimitLoadToSessionType</key><string>Aqua</string>\n</dict>\n</plist>\n",
        esc(&app.to_string_lossy())
    );
    if std::fs::read_to_string(&plist).ok().as_deref() == Some(body.as_str()) {
        return Ok(());
    }
    if let Some(dir) = plist.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(&plist, body).map_err(|e| e.to_string())
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGEventSourceSecondsSinceLastEventType(state: i32, event_type: u32) -> f64;
}

/// 키보드·마우스가 마지막으로 움직인 뒤 지난 초(권한 없이 읽는 지난 시간만 — 무슨 키·어디인지는 모름)
pub fn idle_secs() -> Option<f64> {
    // kCGEventSourceStateCombinedSessionState = 0, kCGAnyInputEventType = !0
    let s = unsafe { CGEventSourceSecondsSinceLastEventType(0, u32::MAX) };
    (s.is_finite() && s >= 0.0).then_some(s)
}

/// 키를 마지막으로 누른 뒤 지난 초 — 권한 없이 읽는 지난 시간만.
/// 무슨 키인지·어디에 쳤는지는 모름. kCGEventKeyDown = 10
pub fn key_secs() -> Option<f64> {
    let s = unsafe { CGEventSourceSecondsSinceLastEventType(0, 10) };
    (s.is_finite() && s >= 0.0).then_some(s)
}

/// 글자 커서 자리 — 맥은 다른 앱 입력 칸을 보려면 손쉬운 사용 권한이 들고 그 앱(크롬 등)이 접근성 모드로 무거워져서 보지 않음.
/// 대신 앞 창 아래 띠로 어림(main.rs)
pub fn caret_rect() -> Option<(Rect, bool)> {
    None
}

/// 마우스 통과를 끈 뒤 창을 다시 맞춤 — 맥은 할 일 없음
pub fn refresh_frame(_w: &Window) {}


/// 화면 판 꾸밈 — 맥은 할 일 없음(투명 창은 다른 앱이 '가려진 것'으로 세지 않음)
pub fn make_overlay(_w: &Window) {}

unsafe extern "C" {
    fn setpriority(which: i32, who: u32, prio: i32) -> i32;
}

/// 다른 앱보다 한 걸음 뒤에서 돌기(바쁠 때 사람이 쓰는 앱이 먼저) — 띄우는 Claude·Codex 도 따라감
pub fn be_gentle() {
    unsafe { setpriority(0 /* PRIO_PROCESS */, 0, 5) };
}

/// 프로그램·폴더·파일 아이콘(파인더가 보여 주는 그대로) → PNG. px 이상 중 가장 작은 크기 하나(없으면 가장 큰 것)
pub fn file_icon_png(path: &Path, px: i64) -> Option<Vec<u8>> {
    use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep, NSWorkspace};
    use objc2_foundation::{NSDictionary, NSString};
    if !path.exists() {
        return None;
    }
    let img = NSWorkspace::sharedWorkspace().iconForFile(&NSString::from_str(&path.to_string_lossy()));
    let tiff = img.TIFFRepresentation()?;
    let reps = NSBitmapImageRep::imageRepsWithData(&tiff);
    let mut best: Option<(i64, objc2::rc::Retained<NSBitmapImageRep>)> = None;
    for i in 0..reps.count() {
        let Ok(b) = reps.objectAtIndex(i).downcast::<NSBitmapImageRep>() else { continue };
        let w = b.pixelsWide() as i64;
        let better = match &best {
            None => true,
            Some((bw, _)) => (w >= px && (*bw < px || w < *bw)) || (*bw < px && w > *bw),
        };
        if better {
            best = Some((w, b));
        }
    }
    let (_, rep) = best?;
    let png = unsafe { rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new()) }?;
    Some(png.to_vec())
}

// ---------- 언어 ----------

/// 운영체제 선호 언어 — 시스템 설정 › 일반 › 언어 및 지역의 차례("ko-KR", "en-US" …, 앞이 먼저)
pub fn os_langs() -> Vec<String> {
    objc2_foundation::NSLocale::preferredLanguages().to_vec().iter().map(|s| s.to_string()).filter(|s| !s.is_empty()).collect()
}

#[cfg(test)]
mod tests {
    /// 폴더·파일을 열 때마다 끝난 프로그램이 하나씩 남지 않음(실제 open 은 화면에 창을 띄우니 바로 끝나는 프로그램으로)
    #[test]
    fn opened_programs_are_reaped() {
        let pids: Vec<String> = (0..20).filter_map(|_| super::run_and_reap(&mut std::process::Command::new("/usr/bin/true"))).map(|p| p.to_string()).collect();
        assert_eq!(pids.len(), 20);
        std::thread::sleep(std::time::Duration::from_millis(1500));
        // 거뒀으면 번호가 사라짐(안 거두면 ps 에 Z·<defunct> 로 남음)
        let ps = std::process::Command::new("/bin/ps").args(["-o", "pid=,stat=", "-p", &pids.join(",")]).output().expect("ps");
        let left = String::from_utf8_lossy(&ps.stdout).lines().filter(|l| l.split_whitespace().nth(1).is_some_and(|s| s.starts_with('Z'))).count();
        assert_eq!(left, 0, "안 거둔 프로그램 {left}개");
    }

    #[test]
    fn langs_read() {
        let l = super::os_langs();
        eprintln!("운영체제 언어: {l:?}");
        assert!(!l.is_empty());
    }

    #[test]
    fn idle_reads() {
        let s = super::idle_secs().expect("마지막 입력 뒤 지난 시간을 읽음");
        eprintln!("마지막 입력 뒤 {s:.0}초");
        assert!(s >= 0.0 && s < 60.0 * 60.0 * 24.0 * 365.0, "{s}");
    }

    #[test]
    fn icons() {
        for p in ["/System/Applications/Calculator.app", "/Applications", "/etc/hosts"] {
            let png = super::file_icon_png(std::path::Path::new(p), 96).expect(p);
            assert_eq!(&png[1..4], b"PNG", "{p}");
            let w = u32::from_be_bytes([png[16], png[17], png[18], png[19]]);
            eprintln!("{p}: {}바이트 {w}px", png.len());
            assert!(w >= 96, "{p} {w}");
        }
        assert!(super::file_icon_png(std::path::Path::new("/없는/곳"), 96).is_none());
    }
}
