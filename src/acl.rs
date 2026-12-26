//! 윈도우: 아이콘펫 폴더를 이 계정만 열고 바꾸게 — 이 사람 · SYSTEM · Administrators(사용자 폴더 C:\Users\<이름> 과 같은 권한).
//!
//! 드라이브 바로 아래에 만든 폴더는 같은 PC 의 다른 계정과 함께 쓰는 권한을 물려받는다. 펫 대화·설정·프로그램이 든 폴더라 이 계정 것으로 좁힌다.
//! · 언제: 새로 깔 때(프로그램을 두기 전) · 켤 때 · 펫 자료를 다른 곳으로 옮긴 뒤. 이미 되어 있으면 맨 위 폴더 하나만 보고 끝.
//! · 무엇을: 맨 위 폴더와 그 안의 아이콘펫 것만(`in_root`·`in_pets`). 사람이 둔 다른 파일은 권한도 내용도 그대로.
//! · 안 되면 — 권한을 못 담는 자리(USB·네트워크), 다른 계정이 만든 폴더 — 까닭을 기록에 남기고 그대로 씀. 펫은 늘 열린다.
//! · 다른 계정이 만들어 둔 파일은 권한을 못 바꾸므로, 같은 내용으로 새로 만들어 이 계정 것으로 바꾼다(`renew`).
#![cfg_attr(not(windows), allow(dead_code))]

use crate::home;
use crate::ours::{ASIDE, COPY};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

fn with_end(p: &Path, end: &str) -> PathBuf {
    p.with_file_name(p.file_name().unwrap_or_default().to_string_lossy().into_owned() + end)
}

/// 맨 위 폴더 안의 아이콘펫 것 (자리, 안쪽까지 모두인가)
type Items = Vec<(PathBuf, bool)>;

/// 아이콘펫 폴더: 프로그램 · Data 는 통째로, Pets 는 `in_pets`
fn in_root(root: &Path) -> Items {
    let mut v: Items = [crate::install::EXE_NAME, crate::install::UNINSTALL_EXE, "IconPet.old.exe", "IconPet.exe.new", home::APP_DATA, home::OLD_APP_DATA].iter().map(|n| (root.join(n), true)).collect();
    for n in [home::PETS, home::OLD_PETS] {
        v.push((root.join(n), false));
        v.extend(in_pets(&root.join(n)));
    }
    v.retain(|(p, _)| fs::symlink_metadata(p).is_ok());
    v
}

/// 펫 자료 폴더: 펫 폴더와 정해진 이름(캐릭터·지운 것)만. 지난번에 새로 만들다 만 펫 폴더가 있으면 먼저 마저 함
fn in_pets(pets: &Path) -> Items {
    unfinished(pets);
    home::pet_items(pets).into_iter().map(|p| (p, true)).collect()
}

/// 이 계정이 만들지 않은 것을 같은 내용의 이 계정 것으로. 맨 위 폴더 권한을 먼저 좁힌 뒤라야 됨(그 안의 것을 지우고 바꿀 수 있음)
fn renew(p: &Path, dir: bool) -> io::Result<()> {
    if !dir {
        let copy = with_end(p, COPY);
        let _ = fs::remove_file(&copy);
        return fs::copy(p, &copy).and_then(|_| fs::rename(&copy, p)).inspect_err(|_| {
            let _ = fs::remove_file(&copy);
        });
    }
    fs::rename(p, with_end(p, ASIDE))?;
    refill(p)
}

/// 비켜 둔 폴더의 안엣것을 새 폴더로. 도중에 꺼졌어도 다음에 이어서 함(`unfinished`).
/// 하나라도 못 옮기면 모두 제자리로 — 반만 든 폴더로 앱이 켜지면 펫·설정이 없는 것처럼 보임
fn refill(p: &Path) -> io::Result<()> {
    let aside = with_end(p, ASIDE);
    if let Err(e) = fs::create_dir_all(p).and_then(|()| pour(&aside, p, true)) {
        let _ = pour(p, &aside, false).and_then(|()| fs::remove_dir(p)).and_then(|()| fs::rename(&aside, p));
        return Err(e);
    }
    let _ = fs::remove_dir(aside);
    Ok(())
}

/// from 의 안엣것을 to 로 옮김. 같은 이름이 있으면 폴더는 합치고, 파일은 over 면 from 의 것을, 아니면 to 의 것을 남김
fn pour(from: &Path, to: &Path, over: bool) -> io::Result<()> {
    for e in fs::read_dir(from)? {
        let e = e?;
        let (at, to) = (e.path(), to.join(e.file_name()));
        let Ok(there) = fs::symlink_metadata(&to) else {
            fs::rename(&at, &to)?;
            continue;
        };
        match (e.file_type()?.is_dir(), there.is_dir()) {
            (true, true) => pour(&at, &to, over).and_then(|()| fs::remove_dir(&at))?,
            (false, false) if over => fs::rename(&at, &to)?,
            (false, false) => fs::remove_file(&at)?,
            _ => return Err(io::Error::other(format!("{} 와 이름이 같은 다른 것이 있음", to.display()))),
        }
    }
    Ok(())
}

/// 지난번에 새로 만들다 만 것 마저 하기
fn unfinished(dir: &Path) {
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        if n.ends_with(COPY) {
            let _ = fs::remove_file(e.path());
        } else if let Some(n) = n.strip_suffix(ASIDE) {
            let _ = refill(&dir.join(n));
        }
    }
}

/// 권한 글(SDDL) → (만든 사람, 위에서 안 물려받음, 줄들)
fn parts(sddl: &str) -> (&str, bool, Vec<&str>) {
    let (owner, dacl) = sddl.split_once("D:").unwrap_or((sddl, ""));
    let (flags, aces) = dacl.split_at(dacl.find('(').unwrap_or(dacl.len()));
    (owner.trim_start_matches("O:"), flags.contains('P'), aces.split_inclusive(')').collect())
}

/// 권한 한 줄의 (허락인가, 누구)
fn ace_of(ace: &str) -> (bool, &str) {
    let f: Vec<&str> = ace.trim_matches(['(', ')']).split(';').collect();
    (f.first() == Some(&"A"), f.get(5).copied().unwrap_or(""))
}

/// 앱 상자(AppContainer) 하나를 가리키는 줄 — 웹 화면이 자기 방에 스스로 붙인 것이라 그대로 둠
fn app_box(who: &str) -> bool {
    who.starts_with("S-1-15-2-") || who.starts_with("S-1-15-3-")
}

/// 웹 화면이 자기 자료 파일에 붙이는 "아무도 실행 못 함" 줄 — 허락이 아니라 막는 것이라 그대로 둠
const NO_RUN: &str = "(D;;WP;;;WD)";

/// 이 계정(me)과 SYSTEM·Administrators 말고 허락된 사람이 없고, 이 계정은 다 할 수 있는가
fn private(sddl: &str, me: &str) -> bool {
    let (owner, _, aces) = parts(sddl);
    [me, "SY", "BA"].contains(&owner)
        && aces.iter().any(|a| ace_of(a) == (true, me) && a.contains(";FA;"))
        && aces.iter().all(|a| *a == NO_RUN || matches!(ace_of(a), (true, w) if [me, "SY", "BA"].contains(&w) || app_box(w)))
}

/// 새 권한 글. top = 맨 위 폴더(드라이브 권한을 더는 안 물려받음), 그 아래는 위에서 물려받은 꼴로
fn wanted(old: &str, me: &str, dir: bool, top: bool) -> String {
    let flags = match (dir, top) {
        (true, true) => "OICI",
        (true, false) => "OICIID",
        _ => "ID",
    };
    let keep: String = parts(old).2.into_iter().filter(|a| *a == NO_RUN || (ace_of(a).0 && app_box(ace_of(a).1))).collect();
    let aces: String = [me, "SY", "BA"].iter().map(|w| format!("(A;{flags};FA;;;{w})")).collect();
    format!("D:{}{keep}{aces}", if top { "P" } else { "" })
}

#[cfg(windows)]
pub use win::{others, secure_pets, secure_root};

#[cfg(windows)]
mod win {
    use super::*;
    use crate::config::log;
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Foundation::{CloseHandle, HANDLE, HLOCAL, LocalFree};
    use windows::Win32::Security::Authorization::{
        ConvertSecurityDescriptorToStringSecurityDescriptorW, ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, ConvertStringSidToSidW,
    };
    use windows::Win32::Security::{
        DACL_SECURITY_INFORMATION, GetKernelObjectSecurity, GetTokenInformation, LookupAccountSidW, OBJECT_SECURITY_INFORMATION, OWNER_SECURITY_INFORMATION,
        PSECURITY_DESCRIPTOR, PSID, SID_NAME_USE, SetKernelObjectSecurity, SidTypeUser, TOKEN_QUERY, TOKEN_USER, TokenUser,
    };
    use windows::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, GetDriveTypeW, GetVolumeInformationW, GetVolumePathNameW, READ_CONTROL,
        WRITE_DAC, WRITE_OWNER,
    };
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    use windows::core::{HSTRING, PCWSTR, PWSTR};

    const DRIVE_FIXED: u32 = 3;
    const FILE_PERSISTENT_ACLS: u32 = 8;
    const BOTH: OBJECT_SECURITY_INFORMATION = OBJECT_SECURITY_INFORMATION(OWNER_SECURITY_INFORMATION.0 | DACL_SECURITY_INFORMATION.0);

    /// 윈도우가 만들어 준 메모리(다 쓰면 돌려줌)
    struct Mem(*mut c_void);
    impl Drop for Mem {
        fn drop(&mut self) {
            unsafe { LocalFree(Some(HLOCAL(self.0))) };
        }
    }

    fn take_text(p: PWSTR) -> Option<String> {
        let _free = Mem(p.0.cast());
        unsafe { p.to_string() }.ok()
    }

    /// 지금 이 프로그램을 켠 계정(윈도우가 권한 글에 적는 꼴로)
    fn me() -> Option<String> {
        unsafe {
            let mut t = HANDLE::default();
            OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t).ok()?;
            let mut buf = [0u64; 32]; // TOKEN_USER + 가장 긴 SID(68)
            let mut n = 0;
            let r = GetTokenInformation(t, TokenUser, Some(buf.as_mut_ptr().cast()), size_of_val(&buf) as u32, &mut n);
            let _ = CloseHandle(t);
            r.ok()?;
            let mut s = PWSTR::null();
            ConvertSidToStringSidW((*buf.as_ptr().cast::<TOKEN_USER>()).User.Sid, &mut s).ok()?;
            let sid = take_text(s)?;
            let d = from_text(&format!("O:{sid}")).ok()?;
            Some(parts(&to_text(PSECURITY_DESCRIPTOR(d.0))?).0.to_owned())
        }
    }

    fn from_text(s: &str) -> windows::core::Result<Mem> {
        let mut p = PSECURITY_DESCRIPTOR::default();
        unsafe { ConvertStringSecurityDescriptorToSecurityDescriptorW(&HSTRING::from(s), 1, &mut p, None)? };
        Ok(Mem(p.0))
    }

    fn to_text(d: PSECURITY_DESCRIPTOR) -> Option<String> {
        let mut s = PWSTR::null();
        unsafe { ConvertSecurityDescriptorToStringSecurityDescriptorW(d, 1, BOTH, &mut s, None).ok()? };
        take_text(s)
    }

    /// 권한만 보고 바꾸려고 엶 — 링크는 따라가지 않음
    fn open(p: &Path, access: u32) -> io::Result<fs::File> {
        fs::OpenOptions::new().access_mode(access).share_mode(7).custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0 | FILE_FLAG_OPEN_REPARSE_POINT.0).open(p)
    }

    fn read(p: &Path) -> io::Result<String> {
        let f = open(p, READ_CONTROL.0)?;
        let h = HANDLE(f.as_raw_handle());
        let mut n = 0;
        let _ = unsafe { GetKernelObjectSecurity(h, BOTH.0, None, 0, &mut n) };
        let mut buf = vec![0u64; (n as usize).div_ceil(8).max(1)];
        let d = PSECURITY_DESCRIPTOR(buf.as_mut_ptr().cast());
        unsafe { GetKernelObjectSecurity(h, BOTH.0, Some(d), n, &mut n)? };
        to_text(d).ok_or_else(|| io::Error::other("SDDL"))
    }

    fn write(p: &Path, access: u32, what: OBJECT_SECURITY_INFORMATION, sddl: &str) -> io::Result<()> {
        let f = open(p, access)?;
        let d = from_text(sddl)?;
        unsafe { SetKernelObjectSecurity(HANDLE(f.as_raw_handle()), what, PSECURITY_DESCRIPTOR(d.0))? };
        Ok(())
    }

    /// 하나의 권한을 좁힘(안엣것은 그대로) → 바꾸기 전 권한 글
    fn narrow(p: &Path, me: &str, dir: bool, top: bool) -> io::Result<String> {
        let old = read(p)?;
        write(p, WRITE_DAC.0, DACL_SECURITY_INFORMATION, &wanted(&old, me, dir, top))?;
        if ![me, "SY", "BA"].contains(&parts(&old).0) {
            write(p, WRITE_OWNER.0, OWNER_SECURITY_INFORMATION, &format!("O:{me}"))?;
        }
        Ok(old)
    }

    #[derive(Default)]
    struct Count {
        set: u32,
        renewed: u32,
        left: Vec<String>,
    }

    fn settle(p: &Path, me: &str, deep: bool, n: &mut Count) {
        let Ok(md) = fs::symlink_metadata(p) else { return };
        if md.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
            return; // 링크가 가리키는 곳은 아이콘펫 것이 아닐 수 있음
        }
        let dir = md.is_dir();
        if !read(p).is_ok_and(|s| private(&s, me)) {
            match narrow(p, me, dir, false) {
                Ok(_) => n.set += 1,
                Err(_) => match renew(p, dir) {
                    Ok(()) => n.renewed += 1,
                    Err(e) => n.left.push(format!("{} ({e})", p.display())),
                },
            }
        }
        if dir && deep {
            unfinished(p);
            for e in fs::read_dir(p).into_iter().flatten().flatten() {
                settle(&e.path(), me, true, n);
            }
        }
    }

    /// 권한을 담을 수 있는 이 PC 의 드라이브인가. USB·네트워크 자리는 다른 PC 에서도 열어야 해 그대로 둠
    fn can_hold(p: &Path) -> bool {
        let w: Vec<u16> = p.as_os_str().encode_wide().chain([0]).collect();
        let mut vol = [0u16; 512];
        let mut flags = 0;
        unsafe {
            GetVolumePathNameW(PCWSTR(w.as_ptr()), &mut vol).is_ok()
                && GetDriveTypeW(PCWSTR(vol.as_ptr())) == DRIVE_FIXED
                && GetVolumeInformationW(PCWSTR(vol.as_ptr()), None, None, None, Some(&mut flags), None).is_ok()
                && flags & FILE_PERSISTENT_ACLS != 0
        }
    }

    /// 다 한 맨 위 폴더를 한 줄씩(Data 안 — 맨 위 권한이 맞을 때만 믿음)
    fn done_path(data: &Path) -> PathBuf {
        data.join("private.txt")
    }

    /// 맨 위 폴더와 그 안의 아이콘펫 것(items)을 이 계정 것으로 → 맨 위 폴더나 프로그램 파일을 이번에 새로 했으면 true
    /// (자료 하나를 못 고쳐 켤 때마다 다시 하는 것은 false — 아이콘·프로그램을 다시 두게 하는 답이라)
    fn secure(top: &Path, data: &Path, items: impl Fn(&Path) -> Items) -> Result<bool, String> {
        let me = me().ok_or("계정을 모름")?;
        let line = top.display().to_string();
        let done = fs::read_to_string(done_path(data)).unwrap_or_default();
        let at = fs::symlink_metadata(top).map_err(|e| e.to_string())?;
        if at.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
            return Err("링크 폴더라 그대로 둠".into());
        }
        let now = read(top).map_err(|e| e.to_string())?;
        let ready = private(&now, &me) && parts(&now).1;
        if ready && done.lines().any(|l| l == line) {
            return Ok(false);
        }
        if !can_hold(top) {
            return Err("이 드라이브는 계정마다 권한을 나눌 수 없음".into());
        }
        if !ready {
            let old = narrow(top, &me, true, true).map_err(|e| e.to_string())?;
            // 바꾼 권한으로 정말 쓸 수 있는지 보고, 안 되면 되돌림
            let probe = top.join(format!(".iconpet-write-test-{}", std::process::id()));
            let ok = fs::write(&probe, b"ok").and_then(|()| fs::remove_file(&probe)).and_then(|()| fs::read_dir(top));
            if let Err(e) = ok {
                let back = old.split_once("D:").map(|(_, d)| format!("D:{d}")).unwrap_or_default();
                let r = write(top, WRITE_DAC.0, DACL_SECURITY_INFORMATION, &back);
                return Err(format!("좁힌 뒤 쓸 수 없어 되돌림({}): {e}", if r.is_ok() { "됨" } else { "안 됨" }));
            }
        }
        unfinished(top);
        let mut n = Count::default();
        let mut fresh = !ready;
        for (p, deep) in items(top) {
            let was = n.set + n.renewed;
            settle(&p, &me, deep, &mut n);
            fresh |= p.is_file() && n.set + n.renewed > was;
        }
        log(format!("폴더 권한: {line} 을 이 계정만 쓰게 함 · 좁힌 것 {} · 새로 만든 것 {} · 못 한 것 {}", n.set, n.renewed, n.left.len()));
        if n.left.is_empty() {
            let _ = fs::write(done_path(data), done + &line + "\r\n");
        } else {
            log(format!("폴더 권한: 못 한 것은 다음에 켤 때 다시 — {}", n.left.iter().take(5).cloned().collect::<Vec<_>>().join(" · ")));
        }
        Ok(fresh)
    }

    fn told(top: &Path, r: Result<bool, String>) -> bool {
        r.unwrap_or_else(|e| {
            log(format!("폴더 권한: {} 은 그대로 씀 — {e}", top.display()));
            false
        })
    }

    /// 아이콘펫 폴더 → 이번에 새로 좁혔으면 true(그 전에 있던 프로그램 파일은 믿지 않고 새로 둠 — install.rs)
    pub fn secure_root(root: &Path) -> bool {
        told(root, secure(root, &home::data_in(root), in_root))
    }

    /// 다른 곳으로 옮겨 둔 펫 자료 폴더(기본 자리면 위에서 함께 함)
    pub fn secure_pets(pets: &Path) {
        if !home::dev() && pets != home::default_pets_home() && pets.is_dir() {
            told(pets, secure(pets, &crate::config::data_dir(), in_pets));
        }
    }

    /// 이 PC 의 다른 계정이 만든 폴더인가. 없는 폴더·지금은 없는 계정(윈도우를 새로 깐 PC)의 것은 아님
    pub fn others(p: &Path) -> bool {
        let (Some(me), Ok(s)) = (me(), read(p)) else { return false };
        let owner = parts(&s).0;
        if [me.as_str(), "SY", "BA"].contains(&owner) {
            return false;
        }
        let mut sid = PSID::default();
        if unsafe { ConvertStringSidToSidW(&HSTRING::from(owner), &mut sid) }.is_err() {
            return false;
        }
        let _free = Mem(sid.0);
        let (mut name, mut dom) = ([0u16; 256], [0u16; 256]);
        let (mut a, mut b) = (256, 256);
        let mut kind = SID_NAME_USE::default();
        unsafe { LookupAccountSidW(None, sid, Some(PWSTR(name.as_mut_ptr())), &mut a, Some(PWSTR(dom.as_mut_ptr())), &mut b, &mut kind) }.is_ok() && kind == SidTypeUser
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// 드라이브 바로 아래 새 폴더(물려받은 권한)를 좁힘: 아이콘펫 것은 이 계정만, 사람이 둔 파일은 그대로, 두 번째는 바로 끝
        #[test]
        fn narrows_only_ours() {
            let drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
            let root = PathBuf::from(format!("{drive}\\")).join(format!("iconpet-acl-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            for d in ["Data/webview/x", "Pets/판다", "Pets/Characters/팡키", "Pets/내 메모", "딴 폴더"] {
                fs::create_dir_all(root.join(d)).unwrap();
            }
            fs::write(root.join("Pets/판다/pet.json"), br#"{"id":"p1"}"#).unwrap();
            for f in ["IconPet.exe", "Data/settings.json", "Data/webview/x/f", "Pets/판다/memory.md", "Pets/Characters/팡키/char.json", "Pets/내 메모/1.txt", "내 글.txt", "딴 폴더/2.txt"] {
                fs::write(root.join(f), b"x").unwrap();
            }
            let me = me().unwrap();
            let theirs = ["Pets/내 메모", "Pets/내 메모/1.txt", "내 글.txt", "딴 폴더", "딴 폴더/2.txt"].map(|f| root.join(f));
            let before = theirs.clone().map(|p| read(&p).unwrap());
            println!("전 {}", read(&root).unwrap());
            assert!(!private(&read(&root).unwrap(), &me) && !private(&read(&root.join("Data/settings.json")).unwrap(), &me), "고치기 전에는 다른 계정도 씀");
            assert!(secure_root(&root), "이번에 새로 좁힘");
            println!("뒤 {}", read(&root).unwrap());
            assert!(parts(&read(&root).unwrap()).1, "드라이브 권한을 더는 안 물려받음");
            for f in ["", "IconPet.exe", "Data", "Data/settings.json", "Data/webview/x/f", "Pets", "Pets/판다/memory.md", "Pets/Characters/팡키/char.json"] {
                let s = read(&root.join(f)).unwrap();
                assert!(private(&s, &me), "{f}: {s}");
            }
            assert_eq!(theirs.map(|p| read(&p).unwrap()), before, "사람이 둔 파일은 그대로");
            fs::write(root.join("Data/new.txt"), b"y").unwrap();
            assert!(private(&read(&root.join("Data/new.txt")).unwrap(), &me), "그 뒤에 만든 파일도");
            assert!(!secure_root(&root), "두 번째는 바로 끝");
            assert_eq!(fs::read(root.join("Pets/판다/memory.md")).unwrap(), b"x");
            assert!(!others(&root));
            fs::remove_dir_all(&root).unwrap();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ME: &str = "S-1-5-21-1-2-3-1001";

    /// 권한 글 읽기 — 다른 사람이 한 줄이라도 있거나 다른 계정이 만들었으면 아직 좁히지 않은 것
    #[test]
    fn reads_who_may() {
        let drive = format!("O:{ME}D:AI(A;OICIID;FA;;;BA)(A;OICIID;FA;;;SY)(A;OICIID;0x1200a9;;;BU)(A;ID;0x1301bf;;;AU)(A;OICIIOID;SDGXGWGR;;;AU)");
        assert!(!private(&drive, ME), "드라이브에서 물려받은 권한");
        let top = format!("O:{ME}{}", wanted(&drive, ME, true, true));
        assert_eq!(top, format!("O:{ME}D:P(A;OICI;FA;;;{ME})(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)"));
        assert!(private(&top, ME) && parts(&top).1);
        let file = format!("O:BA{}", wanted(&drive, ME, false, false));
        assert_eq!(file, format!("O:BAD:(A;ID;FA;;;{ME})(A;ID;FA;;;SY)(A;ID;FA;;;BA)"));
        assert!(private(&file, ME) && !parts(&file).1);
        assert!(!private(&top.replacen(ME, "S-1-5-21-1-2-3-1002", 1), ME), "다른 계정이 만든 것");
        assert!(!private(&format!("{top}(A;;FA;;;WD)"), ME), "누구나");
        assert!(!private(&format!("O:{ME}D:NO_ACCESS_CONTROL"), ME), "권한이 아예 없음(누구나 됨)");
        // 웹 화면이 자기 방에 붙인 줄은 남김
        let web = "(D;;WP;;;WD)(A;OICI;FA;;;S-1-15-3-1-2)";
        let kept = format!("O:{ME}{}", wanted(&format!("O:{ME}D:AI{web}(A;ID;0x1301bf;;;AU)"), ME, true, false));
        assert!(kept.contains(&format!("D:{web}")) && !kept.contains(";AU)") && private(&kept, ME), "{kept}");
    }

    /// 아이콘펫 것만 고름 · 다시 만들어도 내용은 그대로 · 도중에 꺼졌으면 이어서
    #[test]
    fn ours_and_renew() {
        let root = std::env::temp_dir().join(format!("mypet-acl-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for d in ["Data/webview", "Pets/판다/회고", "Pets/Characters", "Pets/내 메모", "딴 폴더"] {
            fs::create_dir_all(root.join(d)).unwrap();
        }
        fs::write(root.join("Pets/판다/pet.json"), br#"{"id":"p1"}"#).unwrap();
        fs::write(root.join("Pets/판다/회고/1.md"), b"r").unwrap();
        fs::write(root.join("IconPet.exe"), b"MZ").unwrap();
        fs::write(root.join("내 글.txt"), b"x").unwrap();
        let mut got: Vec<String> = in_root(&root).iter().map(|(p, _)| p.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/")).collect();
        got.sort();
        assert_eq!(got, ["Data", "IconPet.exe", "Pets", "Pets/Characters", "Pets/판다"]);

        let pet = root.join("Pets/판다");
        renew(&pet, true).unwrap();
        renew(&pet.join("회고/1.md"), false).unwrap();
        assert_eq!(fs::read(pet.join("회고/1.md")).unwrap(), b"r");
        assert_eq!(home::pet_items(&root.join("Pets")).len(), 2);
        // 비켜 둔 뒤 하나만 옮기고 꺼짐
        fs::rename(&pet, with_end(&pet, ASIDE)).unwrap();
        fs::create_dir_all(&pet).unwrap();
        fs::rename(with_end(&pet, ASIDE).join("pet.json"), pet.join("pet.json")).unwrap();
        fs::write(root.join("Pets").join(format!("x{COPY}")), b"half").unwrap();
        let again: Vec<PathBuf> = in_root(&root).into_iter().map(|(p, _)| p).collect();
        assert!(again.contains(&pet) && !again.contains(&with_end(&pet, ASIDE)), "{again:?}");
        assert_eq!(fs::read(pet.join("회고/1.md")).unwrap(), b"r");
        let left: Vec<_> = fs::read_dir(root.join("Pets")).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().contains(".iconpet-")).collect();
        assert!(left.is_empty(), "{left:?}");

        // 다 못 옮기면 모두 제자리로 — 펫의 것은 하나도 빠지지 않음
        let aside = with_end(&pet, ASIDE);
        fs::write(pet.join("memory.md"), b"m").unwrap();
        fs::rename(&pet, &aside).unwrap();
        fs::create_dir_all(&pet).unwrap();
        fs::write(pet.join("회고"), b"file").unwrap(); // 폴더 자리에 파일 — 옮길 수 없음
        assert!(refill(&pet).is_err());
        let all = |d: &Path| ["memory.md", "pet.json", "회고/1.md"].iter().all(|f| d.join(f).is_file());
        assert!(all(&aside), "원래 것은 비켜 둔 폴더에 다 있음");
        fs::remove_file(pet.join("회고")).unwrap();
        // 그 사이 새로 생긴 파일이 있어도 원래 것이 남음
        fs::write(pet.join("memory.md"), b"new").unwrap();
        fs::create_dir_all(pet.join("회고")).unwrap();
        refill(&pet).unwrap();
        assert!(all(&pet) && !aside.exists());
        assert_eq!(fs::read(pet.join("memory.md")).unwrap(), b"m");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let lock = |p: &Path, mode| fs::set_permissions(p, fs::Permissions::from_mode(mode)).unwrap();
            lock(&pet.join("회고"), 0o555); // 옮길 수 없는 폴더 하나
            assert!(renew(&pet, true).is_err());
            assert!(all(&pet) && !aside.exists(), "하나를 못 옮기면 처음 그대로");
            lock(&pet.join("회고"), 0o755);
        }
        let _ = fs::remove_dir_all(&root);
    }
}
