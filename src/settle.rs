//! 맥: 임시 자리에서 열린 앱을 응용 프로그램 폴더로 스스로 옮기기.
//!
//! 내려받은 앱을 옮기지 않고 바로 열면 맥은 앱을 읽기 전용 임시 자리(…/AppTranslocation/…)에 비춰 거기서 켠다(디스크 이미지 안에서 연 것도 읽기 전용).
//! 그 자리는 끄면 없어지고 쓸 수도 없어 스스로 업데이트·로그인할 때 켜기·앱 지우기가 안 된다.
//!
//! · 켤 때(at_start — 자료 폴더·잠금보다 먼저): 응용 프로그램에 같은 판이나 더 새 판이 있으면 그것을 켬.
//!   없으면 [응용 프로그램으로 옮기기] 한 번으로 옮겨 다시 켬. 못 옮기면 까닭을 말하고 지금 자리에서 그대로 켜짐.
//! · [나중에]를 골랐으면 설정 › 앱에 [옮기기]가 남음. 옮기기 전에는 로그인할 때 켜기를 등록하지 않음(platform::set_autostart).
//! · 내려받은 원래 파일은 그대로 둠. 펫·대화·설정은 문서 폴더에 있어 옮기기와 상관없음.

use crate::lang;
use crate::platform::newer;
use crate::update::{current_bundle, swap_in};
use std::ffi::{CString, c_void};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

const VERSION: &str = env!("CARGO_PKG_VERSION");
const APP: &str = "mypet.app";
/// 옮겨 켠 앱에 처음 연 자리를 알려 줌(기록 한 줄 · 또 묻지 않기)
pub const FROM_ENV: &str = "MYPET_MOVED_FROM";

/// 지금 임시 자리에서 도는가
pub fn temp() -> bool {
    static T: OnceLock<bool> = OnceLock::new();
    *T.get_or_init(|| current_bundle().is_some_and(|b| is_temp(&b)))
}

fn is_temp(bundle: &Path) -> bool {
    translocated(bundle) || read_only(bundle)
}

fn translocated(bundle: &Path) -> bool {
    bundle.iter().any(|c| c == "AppTranslocation")
}

fn c_path(p: &Path) -> Option<CString> {
    CString::new(p.as_os_str().as_bytes()).ok()
}

/// 읽기 전용으로 붙은 디스크인가
fn read_only(p: &Path) -> bool {
    let Some(c) = c_path(p) else { return false };
    let mut s: libc::statfs = unsafe { std::mem::zeroed() };
    unsafe { libc::statfs(c.as_ptr(), &mut s) == 0 && s.f_flags & libc::MNT_RDONLY as u32 != 0 }
}

/// 앱을 둘 자리 — app 은 <응용 프로그램>/mypet.app, have 는 거기 이미 있는 아이콘펫의 판
#[derive(Debug, PartialEq)]
struct Place {
    app: PathBuf,
    have: Option<String>,
}

impl Place {
    /// 이미 같은 판이거나 더 새 판 — 덮지 않음
    fn enough(&self, me: &str) -> bool {
        self.have.as_deref().is_some_and(|v| !v.is_empty() && !newer(me, v))
    }
}

fn plist(app: &Path, key: &str) -> Option<String> {
    let o = Command::new("/usr/libexec/PlistBuddy").args(["-c", &format!("Print :{key}")]).arg(app.join("Contents/Info.plist")).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_owned())
}

fn can_write(dir: &Path) -> bool {
    c_path(dir).is_some_and(|c| unsafe { libc::access(c.as_ptr(), libc::W_OK) } == 0)
}

/// 이미 아이콘펫이 있는 폴더(여럿이면 가장 새 판) → 없으면 쓸 수 있는 첫 폴더. 이름만 같은 다른 앱이 있는 폴더와,
/// 바꿔 넣을 권한이 없는데 예전 판(me 보다)이 있는 폴더는 건너뜀
fn place_in(dirs: &[PathBuf], me: &str) -> Result<Place, String> {
    let mut found: Option<Place> = None;
    let mut free = None;
    for d in dirs {
        let app = d.join(APP);
        if app.symlink_metadata().is_err() {
            free = free.or_else(|| can_write(d).then_some(app));
        } else if plist(&app, "CFBundleIdentifier").as_deref() == Some(crate::config::BUNDLE_ID) {
            let p = Place { app, have: Some(plist(&d.join(APP), "CFBundleShortVersionString").unwrap_or_default()) };
            let have = |p: &Place| p.have.clone().unwrap_or_default();
            if (p.enough(me) || can_write(d)) && found.as_ref().is_none_or(|f| newer(&have(&p), &have(f))) {
                found = Some(p);
            }
        }
    }
    found.or_else(|| free.map(|app| Place { app, have: None })).ok_or_else(|| lang::t("응용 프로그램 폴더에 쓸 권한이 없어요").to_owned())
}

/// 모두 쓰는 응용 프로그램 폴더 → 권한이 없는 계정이면 내 집의 응용 프로그램 폴더
fn place() -> Result<Place, String> {
    let mut dirs = vec![PathBuf::from("/Applications")];
    if let Some(mine) = crate::config::home().map(|h| h.join("Applications")) {
        if !can_write(&dirs[0]) {
            let _ = std::fs::create_dir_all(&mine);
        }
        dirs.push(mine);
    }
    place_in(&dirs, VERSION)
}

/// 옆에 다 베껴 확인한 뒤 바꿔 넣음 — 도중에 안 되면 있던 앱도 내려받은 파일도 그대로
fn copy_in(from: &Path, to: &Path, me: &str) -> Result<(), String> {
    let dir = to.parent().ok_or(lang::t("앱 폴더를 모름"))?;
    let new = dir.join(".mypet-new.app");
    let _ = std::fs::remove_dir_all(&new);
    let r = (|| {
        std::fs::create_dir(&new).map_err(|e| match e.kind() {
            std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::ReadOnlyFilesystem => lang::t("응용 프로그램 폴더에 쓸 권한이 없어요").to_owned(),
            std::io::ErrorKind::StorageFull => lang::t("디스크에 빈 자리가 없어요").to_owned(),
            _ => lang::tf("{a0} 에 쓸 수 없음: {e}", &[("a0", &dir.display()), ("e", &e)]),
        })?;
        let o = Command::new("/usr/bin/ditto").arg("--noqtn").arg(from).arg(&new).output().map_err(|e| e.to_string())?;
        if !o.status.success() || !new.join("Contents/MacOS/mypet").is_file() || plist(&new, "CFBundleShortVersionString").as_deref() != Some(me) {
            let err = String::from_utf8_lossy(&o.stderr);
            let why = err.lines().last().unwrap_or("").trim();
            return Err(lang::tf("앱을 다 베끼지 못했어요 {why}", &[("why", &why)]).trim().to_owned());
        }
        swap_in(&new, to)
    })();
    if r.is_err() {
        let _ = std::fs::remove_dir_all(&new);
    }
    r
}

/// 응용 프로그램으로 옮김 → 켤 앱. 이미 같은 판이나 더 새 판이 있으면 그대로 두고 그것
pub fn move_now() -> Result<PathBuf, String> {
    let me = current_bundle().ok_or(lang::t("앱 묶음(.app)에서 돌고 있지 않음"))?;
    let to = place()?;
    if !to.enough(VERSION) {
        copy_in(&me, &to.app, VERSION)?;
    }
    Ok(to.app)
}

/// 옮긴 앱을 켬. wait: 지금 앱이 자리를 비울 때까지 기다리게(이미 펫이 떠 있을 때)
pub fn launch(app: &Path, wait: bool) -> Result<(), String> {
    let mut c = Command::new(app.join("Contents/MacOS/mypet"));
    c.env(FROM_ENV, current_bundle().unwrap_or_default());
    if wait {
        c.env("MYPET_RELAUNCH", "1");
    }
    c.spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// 켤 때 한 번 → 옮긴 앱이나 이미 있는 앱을 켰으면 true(이 프로그램은 끝냄)
pub fn at_start() -> bool {
    let again = [FROM_ENV, "MYPET_RELAUNCH"].iter().any(|k| std::env::var_os(k).is_some());
    if crate::home::dev() || again || std::env::args().nth(1).is_some_and(|a| a.starts_with("--")) || !temp() {
        return false;
    }
    let go = |app: &Path| launch(app, false).map_err(|e| crate::config::log(format!("옮긴 앱을 켜지 못함: {e}"))).is_ok();
    let here = place().ok();
    if here.as_ref().is_some_and(|p| p.enough(VERSION) && go(&p.app)) {
        return true;
    }
    let mut body = lang::t("내려받은 자리에서 바로 열렸어요. 여기서는 새 판으로 업데이트하기와 로그인할 때 켜기가 안 돼요.\n\n응용 프로그램으로 옮겨서 다시 켤게요. 받은 파일과 펫·대화·설정은 그대로예요.").to_owned();
    if let Some(old) = here.and_then(|p| p.have).filter(|v| !v.is_empty()) {
        body += "\n\n";
        body += &lang::tf("응용 프로그램에 있는 {old} 판은 {new} 판으로 바뀌어요.", &[("old", &old), ("new", &VERSION)]);
    }
    if !alert(lang::t("아이콘펫을 응용 프로그램으로 옮길까요?"), &body, lang::t("응용 프로그램으로 옮기기"), Some(lang::t("나중에"))) {
        crate::config::log("임시 자리에서 켬 — 옮기기는 나중에");
        return false;
    }
    let e = match move_now().and_then(|app| launch(&app, false)) {
        Ok(()) => return true,
        Err(e) => e,
    };
    crate::config::log(format!("응용 프로그램으로 옮기지 못함: {e}"));
    alert(
        lang::t("응용 프로그램으로 옮기지 못했어요"),
        &lang::tf("{e}\n\n이번에는 지금 자리에서 그대로 켤게요. 설정 › 앱에서 다시 옮길 수 있어요.", &[("e", &e)]),
        lang::t("확인"),
        None,
    );
    false
}

/// 임시 자리에 비친 앱의 진짜 파일(내려받은 자리) — 임시 자리가 아니면 그대로, 맥이 알려 주지 않으면 None
pub fn real_bundle(bundle: &Path) -> Option<PathBuf> {
    use objc2::rc::Retained;
    use objc2_foundation::{NSString, NSURL};
    if !translocated(bundle) {
        return Some(bundle.to_owned());
    }
    type Original = unsafe extern "C" fn(*const NSURL, *mut *mut c_void) -> *mut NSURL;
    let url = NSURL::fileURLWithPath(&NSString::from_str(&bundle.to_string_lossy()));
    // 공개 머리글에 없는 함수라 이름으로 찾음 — 없는 맥이면 None
    let out = unsafe {
        let lib = libc::dlopen(c"/System/Library/Frameworks/Security.framework/Security".as_ptr(), libc::RTLD_LAZY);
        let f = if lib.is_null() { lib } else { libc::dlsym(lib, c"SecTranslocateCreateOriginalPathForURL".as_ptr()) };
        if f.is_null() {
            return None;
        }
        let f = std::mem::transmute::<*mut c_void, Original>(f);
        Retained::from_raw(f(&*url, std::ptr::null_mut()))?
    };
    out.path().map(|p| PathBuf::from(p.to_string())).filter(|p| p.exists())
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFUserNotificationDisplayAlert(
        timeout: f64,
        flags: usize,
        icon: *const c_void,
        sound: *const c_void,
        localization: *const c_void,
        header: *const c_void,
        message: *const c_void,
        default_button: *const c_void,
        alternate_button: *const c_void,
        other_button: *const c_void,
        response: *mut usize,
    ) -> i32;
}

/// 맥 기본 알림 창 → 첫 단추(Enter)를 눌렀는가. 앱 틀(NSApplication)을 만들지 않음 — 여기서 먼저 만들면 뒤에 펫 창이 제 틀을 못 가짐
fn alert(title: &str, body: &str, yes: &str, no: Option<&str>) -> bool {
    use objc2::rc::Retained;
    use objc2_foundation::{NSString, NSURL};
    const PLAIN: usize = 3; // 주의·멈춤 표시 없이
    let s = NSString::from_str;
    let (title, body, yes, no) = (s(title), s(body), s(yes), no.map(s));
    let icon = current_bundle().map(|b| NSURL::fileURLWithPath(&s(&b.join("Contents/Resources/mypet.icns").to_string_lossy())));
    let null = std::ptr::null();
    let mut hit = PLAIN;
    let r = unsafe {
        CFUserNotificationDisplayAlert(
            0.0,
            PLAIN,
            icon.as_ref().map_or(null, |u| Retained::as_ptr(u).cast()),
            null,
            null,
            Retained::as_ptr(&title).cast(),
            Retained::as_ptr(&body).cast(),
            Retained::as_ptr(&yes).cast(),
            no.as_ref().map_or(null, |n| Retained::as_ptr(n).cast()),
            null,
            &mut hit,
        )
    };
    r == 0 && hit & 3 == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 가짜 앱 묶음
    fn app(at: &Path, id: &str, ver: &str) {
        std::fs::create_dir_all(at.join("Contents/MacOS")).unwrap();
        std::fs::write(at.join("Contents/MacOS/mypet"), ver).unwrap();
        std::fs::write(
            at.join("Contents/Info.plist"),
            format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict><key>CFBundleIdentifier</key><string>{id}</string><key>CFBundleShortVersionString</key><string>{ver}</string></dict></plist>"),
        )
        .unwrap();
    }

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("mypet-settle-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn temp_place() {
        assert!(is_temp(Path::new("/private/var/folders/x/T/AppTranslocation/6E1F/d/mypet.app")));
        assert!(!is_temp(&dir("rw")), "쓸 수 있는 자리");
        assert!(read_only(Path::new("/usr/bin")), "읽기 전용으로 붙은 시스템 디스크");
    }

    /// 어디에 둘까 — 이미 있는 아이콘펫 자리(더 새 판 쪽), 없으면 쓸 수 있는 첫 폴더. 이름만 같은 다른 앱은 건드리지 않음
    #[test]
    fn where_to_put() {
        let id = crate::config::BUNDLE_ID;
        let d = dir("place");
        let (a, b) = (d.join("a"), d.join("b"));
        for x in [&a, &b] {
            std::fs::create_dir_all(x).unwrap();
        }
        let both = [a.clone(), b.clone()];
        let place_in = |dirs: &[PathBuf]| super::place_in(dirs, "0.9.87");
        assert_eq!(place_in(&both), Ok(Place { app: a.join(APP), have: None }));
        app(&a.join(APP), "다른.앱", "9.9.9");
        assert_eq!(place_in(&both), Ok(Place { app: b.join(APP), have: None }), "이름만 같은 다른 앱");
        app(&b.join(APP), id, "0.9.80");
        assert_eq!(place_in(&both), Ok(Place { app: b.join(APP), have: Some("0.9.80".into()) }));
        app(&a.join(APP), id, "0.9.79");
        assert_eq!(place_in(&both).unwrap().app, b.join(APP), "둘 다 있으면 더 새 판");
        assert!(place_in(&[PathBuf::from("/usr/bin")]).is_err(), "쓸 수 있는 폴더가 없음");

        // 권한이 없는 폴더(관리자가 깔아 둔 것) — 예전 판이면 바꿀 수 없으니 내 폴더로, 같은 판이면 그것을 켬
        use std::os::unix::fs::PermissionsExt;
        let (c, mine) = (d.join("c"), d.join("내 것"));
        std::fs::create_dir_all(&mine).unwrap();
        for (ver, want) in [("0.9.86", Place { app: mine.join(APP), have: None }), ("0.9.87", Place { app: c.join(APP), have: Some("0.9.87".into()) })] {
            app(&c.join(APP), id, ver);
            std::fs::set_permissions(&c, std::fs::Permissions::from_mode(0o555)).unwrap();
            let got = place_in(&[c.clone(), mine.clone()]);
            std::fs::set_permissions(&c, std::fs::Permissions::from_mode(0o755)).unwrap();
            assert_eq!(got, Ok(want), "권한 없는 폴더에 {ver}");
        }

        let has = |v: &str| Place { app: PathBuf::new(), have: Some(v.into()) };
        assert!(has("0.9.87").enough("0.9.87"), "같은 판은 그대로 켬");
        assert!(has("0.10.0").enough("0.9.87"), "더 새 판을 덮지 않음");
        assert!(!has("0.9.86").enough("0.9.87"));
        assert!(!has("").enough("0.9.87"), "판을 모르는(깨진) 앱은 바꿈");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// 베끼기 — 원래 파일은 그대로, 있던 옛 판은 비켜 두고 바꿈, 다른 판이 섞이거나 못 쓰면 있던 앱이 그대로
    #[test]
    fn copy_keeps_both() {
        let id = crate::config::BUNDLE_ID;
        let d = dir("copy");
        let (from, apps) = (d.join("받은 것/mypet 2.app"), d.join("apps"));
        std::fs::create_dir_all(&apps).unwrap();
        app(&from, id, "0.9.87");
        let to = apps.join(APP);
        let ver = |p: &Path| std::fs::read_to_string(p.join("Contents/MacOS/mypet")).unwrap();
        copy_in(&from, &to, "0.9.87").unwrap();
        assert_eq!((ver(&to), ver(&from)), ("0.9.87".into(), "0.9.87".into()));

        std::fs::remove_dir_all(&to).unwrap();
        app(&to, id, "0.9.80");
        assert!(copy_in(&from, &to, "0.9.99").is_err(), "베낀 것이 이 판이 아님");
        assert_eq!(ver(&to), "0.9.80", "안 되면 있던 앱 그대로");
        copy_in(&from, &to, "0.9.87").unwrap();
        assert_eq!(ver(&to), "0.9.87");
        assert!(!apps.join(".mypet-new.app").exists(), "베끼던 것이 남지 않음");

        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&apps, std::fs::Permissions::from_mode(0o555)).unwrap();
        let e = copy_in(&from, &to, "0.9.87").unwrap_err();
        std::fs::set_permissions(&apps, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(e.contains("권한"), "까닭을 말함: {e}");
        assert_eq!(ver(&to), "0.9.87");
        let _ = std::fs::remove_dir_all(&d);
    }
}
