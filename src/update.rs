//! 스스로 새 판으로 바꾸기 — 공식 배포 판(빌드 기능 `official`)에서만.
//!
//! · 어디서: 아이콘펫 주소(UPDATE_BASE, 안 되면 공개 내려받기 저장소 UPDATE_FALLBACK)의 마지막 판 latest.json
//!   → {version, win:{file,size,sha256,sig}, mac:{file,size,sha256,sig}}. 아이콘펫 주소는 GitHub 의 같은 경로로 넘겨 줌.
//! · 서명: 칸마다 든 sig 가 앱에 박힌 공개키와 맞아야 받음(sign.rs). 서버나 배포 자리가 뚫려도 가짜 판은 깔리지 않음.
//! · 받기: 운영체제에 든 curl(윈도우 10 이상 System32\curl.exe, 맥 /usr/bin/curl) — 부품을 더 넣지 않음.
//!   크기·sha256·파일 머리(윈도우 MZ, 맥 zip PK)가 서명된 latest.json 과 같을 때만 바꿈.
//! · 언제: 켜고 1분 뒤, 그 뒤 5분마다. 펫이 일하는 중이면 끝난 뒤로. 같은 판을 6시간 안에 또 받지 않음.
//!   앱 설정·트레이 [지금 업데이트]: 바로 확인하고(6시간 기다림 없이) 받으면 곧장 바꿈. 펫이 일하는 중이면 끝나자마자.
//! · 바꾸기: 윈도우 — 아이콘펫 폴더(install.rs)의 IconPet.exe 이름을 IconPet.old.exe 로 바꾸고 새 판을 넣은 뒤 새 판을 켬.
//!   맥 — .app 묶음을 통째로 바꾸고 새 판을 켬(그 폴더에 쓸 수 있을 때만). 새 판이 켜지며 옛 펫을 끝냄(main take_over).
#![cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::Duration;

pub const FIRST_CHECK: Duration = Duration::from_secs(60);
// 작은 latest.json 하나만 읽으므로 자주 봐도 가벼움
pub const CHECK_EVERY: Duration = Duration::from_secs(300);
const RETRY_SAME: u64 = 6 * 3600;
/// 내려받기 주소: 먼저 아이콘펫 주소(iconpet.co.kr), 안 되면 GitHub(mypet-releases). 그 밖의 서버는 쓰지 않음.
pub const UPDATE_BASE: &str = "https://iconpet.co.kr/app/releases";
/// 아이콘펫 주소가 안 되면(이름 전파 전·터널 끊김·이상한 답) 한 번 더: 공개 내려받기 저장소(실행 파일만).
pub const UPDATE_FALLBACK: &str = "https://github.com/vaccorp/mypet-releases/releases";

/// 시도할 주소 차례. MYPET_UPDATE_URL(시험)이 있으면 그것 하나만
fn bases_from(over: Option<String>) -> Vec<String> {
    match over.map(|s| s.trim().trim_end_matches('/').to_owned()).filter(|s| !s.is_empty()) {
        Some(s) => vec![s],
        None => vec![UPDATE_BASE.to_owned(), UPDATE_FALLBACK.to_owned()],
    }
}

pub fn bases() -> Vec<String> {
    bases_from(std::env::var("MYPET_UPDATE_URL").ok())
}

/// 새 판을 못 받은 까닭
#[derive(Debug, Clone, PartialEq)]
pub struct Fail {
    pub why: String,
    /// 받을 수는 있었는데 공식 서명과 맞지 않음 — 인터넷 탓이 아님
    pub unsigned: bool,
}

impl From<String> for Fail {
    fn from(why: String) -> Self {
        Fail { why, unsigned: false }
    }
}

impl std::fmt::Display for Fail {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.why)
    }
}

/// 주소를 차례로 시도해 처음 된 것(결과, 몇 번째 주소). 모두 안 되면 주소마다 까닭을 모아서(하나라도 서명이 안 맞았으면 그것을 앞세움)
fn first_ok<T>(bases: &[String], mut f: impl FnMut(&str) -> Result<T, Fail>) -> Result<(T, usize), Fail> {
    let mut errs = Vec::new();
    let mut unsigned = false;
    for (i, b) in bases.iter().enumerate() {
        match f(b) {
            Ok(v) => return Ok((v, i)),
            Err(e) => {
                unsigned |= e.unsigned;
                errs.push(format!("{b}: {e}"));
            }
        }
    }
    Err(Fail { why: errs.join(" / "), unsigned })
}

/// 공식 배포 판인가 — 빌드 기능 `official`(scripts/build-*.sh --official). 소스를 받아 직접 빌드한 판은 아님
pub const fn official() -> bool {
    cfg!(feature = "official")
}

/// 실행 파일이 어느 판인지 기록에 남기는 이름표. 새 판을 올리기 전에 이 글자로 공식 판인지 확인함
pub const BUILD_KIND: &str = if official() { "iconpet-official-build" } else { "iconpet-custom-build" };

/// 스스로 업데이트를 하지 않는 판이면 그 까닭 한 줄(설정·트레이). 하는 판이면 None
pub fn off_note() -> Option<&'static str> {
    if crate::store::on() {
        Some(crate::store::UPDATE_NOTE)
    } else if !official() {
        Some("직접 빌드한 판이라 스스로 업데이트하지 않아요")
    } else if temp() {
        Some("응용 프로그램으로 옮긴 뒤에 업데이트할 수 있어요")
    } else {
        None
    }
}

/// 맥 임시 자리(settle.rs)는 읽기 전용이라 새 판을 넣을 수 없음
fn temp() -> bool {
    #[cfg(target_os = "macos")]
    return crate::settle::temp();
    #[cfg(not(target_os = "macos"))]
    false
}

/// 공식 판의 정식 실행에서만(개발·시험 실행은 깔지 않는 것과 같음). MYPET_UPDATE_TEST=1 이면 공식 판의 시험 실행으로도.
/// 직접 빌드한 판은 늘 꺼짐 — 고쳐 만든 앱이 공식 판으로 덮이지 않게
pub fn enabled() -> bool {
    if off_note().is_some() {
        return false;
    }
    if std::env::var("MYPET_UPDATE_TEST").is_ok_and(|v| v == "1") {
        return true;
    }
    if crate::install::dev_run() {
        return false;
    }
    if cfg!(windows) {
        return true;
    }
    cfg!(target_os = "macos") && current_bundle().is_some()
}

/// 이 운영체제 칸 이름(latest.json)
fn os_key() -> &'static str {
    if cfg!(windows) { "win" } else { "mac" }
}

/// 앱 자료 안: 받는 새 판을 두는 폴더 · 마지막으로 받아 본 판과 때
const DIR: &str = "update";
const LAST: &str = "update.last";

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// 받을까: 올라온 판이 더 새 판이고, 같은 판을 6시간 안에 받아 본 적이 없을 때
pub fn wanted(server: &str, me: &str, last: Option<&str>, now: u64) -> bool {
    let ok_shape = |v: &str| {
        let p: Vec<&str> = v.split('.').collect();
        p.len() == 3 && p.iter().all(|x| !x.is_empty() && x.bytes().all(|c| c.is_ascii_digit()))
    };
    if !ok_shape(server) || !crate::platform::newer(server, me) {
        return false;
    }
    if let Some((v, t)) = last.and_then(|s| s.trim().split_once(' ')) {
        if v == server && now.saturating_sub(t.parse().unwrap_or(0)) < RETRY_SAME {
            return false;
        }
    }
    true
}

pub fn sha256_hex(b: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect()
}

/// 받은 것이 latest.json 이 알려 준 그 파일인가(크기·sha256·머리)
pub fn verify(b: &[u8], size: u64, sha: &str, os: &str) -> bool {
    let head: &[u8] = if os == "win" { b"MZ" } else { b"PK" };
    b.len() as u64 == size && b.starts_with(head) && sha.len() == 64 && sha256_hex(b).eq_ignore_ascii_case(sha)
}

/// latest.json 에서 읽어 서명까지 확인한 새 판 하나
#[derive(Debug, Clone, PartialEq)]
struct Offer {
    file: String,
    size: u64,
    sha: String,
}

/// latest.json 한 장 → (적힌 판, 받아도 되는 새 판). 지금 판(me)보다 새 판이 아니면 뒤는 None.
/// 새 판이면 이 운영체제 칸의 서명이 keys 와 맞아야 하고, 안 맞으면 오류(부른 쪽이 다음 주소로)
fn read_offer(body: &[u8], os: &str, me: &str, keys: &[&str]) -> Result<(String, Option<Offer>), Fail> {
    let v: Value = serde_json::from_slice(body).map_err(|e| crate::lang::tf("latest.json 을 읽지 못함: {e}", &[("e", &e)]))?;
    let version = v["version"].as_str().ok_or_else(|| crate::lang::t("latest.json 에 판(version)이 없음").to_owned())?.trim().to_owned();
    if !wanted(&version, me, None, 0) {
        return Ok((version, None));
    }
    let e = v.get(os).ok_or_else(|| crate::lang::tf("{version} 에 {os} 판이 없음", &[("version", &version), ("os", &os)]))?;
    let text = |k: &str| e[k].as_str().unwrap_or("").to_owned();
    let o = Offer { file: text("file"), size: e["size"].as_u64().unwrap_or(0), sha: text("sha256") };
    if o.file.is_empty() || o.file.contains(['/', '\\']) || o.size == 0 {
        return Err(crate::lang::t("latest.json 모양이 이상함").to_owned().into());
    }
    if !crate::sign::check(keys, &crate::sign::message(&version, os, &o.file, o.size, &o.sha), &text("sig")) {
        return Err(Fail { why: crate::lang::tf("새 판 {v} 의 서명이 맞지 않아 받지 않음", &[("v", &version)]), unsigned: true });
    }
    Ok((version, Some(o)))
}

/// 받아 확인까지 마친 새 판
#[derive(Debug, Clone)]
pub struct Found {
    pub version: String,
    pub file: PathBuf,
    /// 서명된 latest.json 이 알려 준 크기·sha256 — 제자리에 두기 직전에 한 번 더 견줌
    size: u64,
    sha: String,
}

pub fn curl() -> PathBuf {
    #[cfg(windows)]
    {
        crate::platform::win_tool("curl.exe")
    }
    #[cfg(not(windows))]
    PathBuf::from("/usr/bin/curl")
}

/// (끝내는 중, 지금 도는 curl) — 앱이 끝날 때 함께 멈춤. 남겨 두면 다시 켠 앱의 이어 받기와 둘이 같은 파일에 써서 받은 것을 버리게 됨
static CURLS: Mutex<(bool, Vec<u32>)> = Mutex::new((false, Vec::new()));

/// 앱을 끝내기 전: 도는 curl 을 멈추고 더 부르지 않음. 받던 .part 는 다음에 켤 때 이어 받음
pub fn stop_curls() {
    let pids = {
        let mut g = CURLS.lock().unwrap_or_else(|e| e.into_inner());
        g.0 = true;
        std::mem::take(&mut g.1)
    };
    pids.into_iter().for_each(crate::platform::kill_tree);
}

/// 도는 curl 로 적어 둔 것 — 버리면 목록에서 빠짐
pub struct Listed(u32);

impl Drop for Listed {
    fn drop(&mut self) {
        CURLS.lock().unwrap_or_else(|e| e.into_inner()).1.retain(|p| *p != self.0);
    }
}

/// curl 을 띄우고 적어 둠 — 앱이 끝날 때 함께 멈추게(끝내는 중이면 띄우지 않음)
pub fn start_curl(c: &mut Command) -> Result<(Child, Listed), String> {
    crate::platform::prepare_child(c);
    let mut g = CURLS.lock().unwrap_or_else(|e| e.into_inner());
    if g.0 {
        return Err(crate::lang::t("앱을 끝내는 중").into());
    }
    let child = c.spawn().map_err(|e| crate::lang::tf("curl 을 부르지 못함: {e}", &[("e", &e)]))?;
    g.1.push(child.id());
    let listed = Listed(child.id());
    Ok((child, listed))
}

pub fn run_curl(args: &[&str]) -> Result<Vec<u8>, String> {
    let mut c = Command::new(curl());
    c.args(["-fsSL", "--retry", "2"]).args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let (child, listed) = start_curl(&mut c)?;
    let out = child.wait_with_output();
    drop(listed);
    let out = out.map_err(|e| crate::lang::tf("curl 을 부르지 못함: {e}", &[("e", &e)]))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().chars().take(200).collect());
    }
    Ok(out.stdout)
}

/// 다른 실에서 부름: 새 판이 있으면 받아 확인까지 → Some. now = 사람이 [지금 업데이트]를 누름(6시간 기다림 없이)
pub fn check_and_download(now: bool) -> Result<Option<Found>, Fail> {
    // 아이콘펫 주소가 HTML(로그인 화면·오류 쪽)을 돌려주거나 서명이 안 맞으면 다음 주소로
    let bases = bases();
    let os = os_key();
    let mut miss = Vec::new();
    let ((version, offer), at) = first_ok(&bases, |b| {
        let r = run_curl(&["--max-time", "30", &format!("{b}/latest/download/latest.json")]).map_err(Fail::from).and_then(|body| read_offer(&body, os, env!("CARGO_PKG_VERSION"), crate::sign::PUBLIC_KEYS));
        if let Err(e) = &r {
            miss.push(format!("{b} 안 됨 — {e}"));
        }
        r
    })?;
    // 어느 주소에서 받았는지(아이콘펫 주소가 안 돼 GitHub 로 넘어갔는지) 기록 — 모두 안 되면 부른 쪽이 까닭을 적음
    for m in &miss {
        crate::config::log(format!("새 판 확인: {m}"));
    }
    crate::config::log(format!("새 판 확인: {} 에서 판 {version}", bases[at]));
    let last = if now { None } else { std::fs::read_to_string(crate::config::data_dir().join(LAST)).ok() };
    let Some(offer) = offer.filter(|_| wanted(&version, env!("CARGO_PKG_VERSION"), last.as_deref(), now_secs())) else { return Ok(None) };
    // 판을 알려 준 주소에서 먼저, 안 되면(끊김·다른 파일) 나머지 주소에서
    let mut order = bases.clone();
    order.rotate_left(at);
    let file = fetch_offer(&order, &crate::config::data_dir(), &version, &offer, os)?;
    Ok(Some(Found { version, file, size: offer.size, sha: offer.sha }))
}

/// 새 판 파일을 <앱 자료>/update 에 받음 — 어느 주소든 서명된 크기·sha256·머리가 맞아야 씀
fn fetch_offer(order: &[String], data: &Path, version: &str, Offer { file, size, sha }: &Offer, os: &str) -> Result<PathBuf, Fail> {
    let dir = data.join(DIR);
    crate::config::make_dir(&dir).map_err(|e| e.to_string())?;
    let dest = dir.join(file);
    if std::fs::read(&dest).is_ok_and(|b| verify(&b, *size, sha, os)) {
        return Ok(dest); // 이미 받아 확인해 둔 것
    }
    let got = first_ok(order, |b| {
        let url = format!("{b}/download/v{version}/{file}");
        run_curl(&["--connect-timeout", "30", "--speed-limit", "1024", "--speed-time", "120", "-o", &dest.to_string_lossy(), &url])?;
        let bytes = std::fs::read(&dest).map_err(|e| e.to_string())?;
        if !verify(&bytes, *size, sha, os) {
            let _ = std::fs::remove_file(&dest);
            return Err(Fail { why: crate::lang::tf("받은 {file} 이(가) 알려 준 것과 다름(크기·sha256)", &[("file", file)]), unsigned: true });
        }
        Ok(())
    });
    // 다 해 본 뒤에 적음 — 받는 중에 앱이 꺼진 것은 해 본 것으로 치지 않아 다음에 켜면 바로 다시 받음
    if !CURLS.lock().unwrap_or_else(|e| e.into_inner()).0 {
        let _ = std::fs::write(data.join(LAST), format!("{version} {}\n", now_secs()));
        if got.is_err() {
            let _ = std::fs::remove_file(&dest); // 끊겨 반만 받은 것 — 남으면 다음에 켤 때 받다 꺼진 것으로 보여 바로 다시 받음
        }
    }
    got.map(|_| dest)
}

/// 맥: 지금 도는 .app 묶음(개발용 실행 파일이면 None)
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn current_bundle() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let b = exe.parent()?.parent()?.parent()?.to_path_buf();
    b.extension().is_some_and(|e| e == "app").then_some(b)
}

/// 바꿔 본 뒤: 받은 새 판을 치움(못 바꿨어도 — 켤 때마다 다시 받지 않고 6시간 기다림을 지키게)
pub fn discard() {
    let _ = std::fs::remove_dir_all(crate::config::data_dir().join(DIR));
}

/// 받다 말았거나 바꿔 보기 전에 꺼져 남은 새 판을 지움 — 남아 있었으면 6시간 기다림도 풀어 이번에 바로 다시 받게(바꿔 본 것은 discard 가 이미 치웠음)
fn clear_leftover(data: &Path) {
    let dir = data.join(DIR);
    if std::fs::read_dir(&dir).is_ok_and(|mut r| r.next().is_some()) {
        let _ = std::fs::remove_file(data.join(LAST));
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// 켤 때: 지난번 바꾸며 남긴 것 지우기
pub fn cleanup() {
    clear_leftover(&crate::config::data_dir());
    #[cfg(windows)]
    for n in ["IconPet.old.exe", "IconPet.exe.new", "mypet.old.exe", "mypet.exe.new"] {
        let _ = std::fs::remove_file(crate::install::app_dir().join(n));
    }
    #[cfg(target_os = "macos")]
    if let Some(old) = current_bundle().and_then(|b| b.parent().map(|p| p.join(".mypet-old.app"))) {
        let _ = std::fs::remove_dir_all(old);
    }
}

/// 받아 둔 파일이 아직 그대로인가 → 그 내용. 받은 뒤 바꾸기까지 시간이 뜰 수 있어(그동안 파일이 바뀌면 안 됨) 바꾸기 직전에 다시 봄
fn still_same(found: &Found, os: &str) -> Result<Vec<u8>, String> {
    let bytes = std::fs::read(&found.file).map_err(|e| e.to_string())?;
    if !verify(&bytes, found.size, &found.sha, os) {
        let _ = std::fs::remove_file(&found.file);
        return Err(crate::lang::tf("받은 {file} 이(가) 알려 준 것과 다름(크기·sha256)", &[("file", &found.file.file_name().unwrap_or_default().to_string_lossy())]));
    }
    Ok(bytes)
}

/// 받은 새 판을 제자리에 → 켤 것(윈도우 exe·맥 .app)
#[cfg(windows)]
pub fn apply(found: &Found) -> Result<PathBuf, String> {
    let bytes = still_same(found, "win")?;
    let dir = crate::install::app_dir();
    let exe = crate::install::app_exe();
    let first = !exe.exists();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let new = dir.join("IconPet.exe.new");
    let old = dir.join("IconPet.old.exe");
    std::fs::write(&new, &bytes).map_err(|e| crate::lang::tf("새 판을 쓰지 못함: {e}", &[("e", &e)]))?;
    let _ = std::fs::remove_file(&old);
    if exe.exists() {
        std::fs::rename(&exe, &old).map_err(|e| crate::lang::tf("돌던 판 이름을 바꾸지 못함: {e}", &[("e", &e)]))?;
    }
    if let Err(e) = std::fs::rename(&new, &exe) {
        let _ = std::fs::rename(&old, &exe); // 되돌림
        return Err(crate::lang::tf("새 판을 제자리에 두지 못함: {e}", &[("e", &e)]));
    }
    let _ = std::fs::write(crate::config::data_dir().join("version.txt"), &found.version);
    if first {
        crate::install::make_icons(&exe);
    }
    Ok(exe)
}

#[cfg(target_os = "macos")]
pub fn apply(found: &Found) -> Result<PathBuf, String> {
    still_same(found, "mac")?;
    let bundle = current_bundle().ok_or(crate::lang::t("앱 묶음(.app)에서 돌고 있지 않음"))?;
    let unzip = crate::config::data_dir().join(DIR).join("unzip");
    let _ = std::fs::remove_dir_all(&unzip);
    crate::config::make_dir(&unzip).map_err(|e| e.to_string())?;
    let st = Command::new("/usr/bin/ditto").args(["-x", "-k"]).arg(&found.file).arg(&unzip).status().map_err(|e| e.to_string())?;
    let new_app = unzip.join("mypet.app");
    if !st.success() || !new_app.join("Contents/MacOS/mypet").is_file() {
        return Err(crate::lang::t("받은 zip 을 풀지 못함").into());
    }
    swap_in(&new_app, &bundle)?;
    Ok(bundle)
}

/// 새 앱 묶음을 그 자리에 — 있던 것은 옆에 비켜 두고(다음에 켤 때 cleanup 이 지움), 못 넣으면 되돌림
#[cfg(target_os = "macos")]
pub fn swap_in(new_app: &Path, bundle: &Path) -> Result<(), String> {
    let parent = bundle.parent().ok_or(crate::lang::t("앱 폴더를 모름"))?;
    let old = parent.join(".mypet-old.app");
    let _ = std::fs::remove_dir_all(&old);
    let had = bundle.exists();
    if had {
        std::fs::rename(bundle, &old).map_err(|e| crate::lang::tf("{a0} 에 쓸 수 없음: {e}", &[("a0", &(parent.display())), ("e", &e)]))?;
    }
    let moved = std::fs::rename(new_app, bundle).is_ok()
        || Command::new("/usr/bin/ditto").arg(new_app).arg(bundle).status().is_ok_and(|s| s.success());
    if !moved {
        let _ = std::fs::remove_dir_all(bundle);
        if had {
            let _ = std::fs::rename(&old, bundle); // 되돌림
        }
        return Err(crate::lang::t("새 판을 제자리에 두지 못함").into());
    }
    let _ = Command::new("/usr/bin/xattr").args(["-dr", "com.apple.quarantine"]).arg(bundle).status();
    Ok(())
}

/// 새 판 켜기(새 판이 옛 펫=지금 이 펫을 끝내 달라고 함)
pub fn launch(path: &Path) -> Result<(), String> {
    // 맥: Info.plist 가 두 개 켜기를 막아(LSMultipleInstancesProhibited) `open -n` 이 안 됨 → 묶음 안 실행 파일을 바로 켬
    #[cfg(target_os = "macos")]
    let r = Command::new(path.join("Contents/MacOS/mypet")).spawn();
    #[cfg(not(target_os = "macos"))]
    let r = Command::new(path).spawn();
    r.map(|_| ()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 받기를 멈춰 보는 시험은 한 번에 하나만(멈춤 표시가 프로그램에 하나)
    static CURL_TEST: Mutex<()> = Mutex::new(());

    /// 새 판을 받는 중에 앱이 꺼지면 받아 본 것으로 적지 않음 — 다음에 켜면 바로 다시 받음.
    /// 받아 보고 안 된 것·다른 파일이던 것은 적어 6시간 기다림
    #[test]
    fn stopped_download_is_not_a_try() {
        use std::io::{Read, Write};
        let _one = CURL_TEST.lock().unwrap_or_else(|e| e.into_inner());
        let data = std::env::temp_dir().join(format!("mypet-upd-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        // 반만 주고 가만히 있는 자리(hold) · 다 주지만 다른 파일인 자리
        let serve = |body: &'static [u8], hold: bool| {
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let base = format!("http://{}", l.local_addr().unwrap());
            std::thread::spawn(move || {
                let mut keep = Vec::new();
                for mut s in l.incoming().flatten() {
                    let _ = s.read(&mut [0u8; 1024]);
                    let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 6\r\n\r\n");
                    let _ = s.write_all(body);
                    if hold {
                        keep.push(s);
                    }
                }
            });
            base
        };
        let offer = Offer { file: "a.exe".into(), size: 6, sha: sha256_hex(b"MZ-new") };
        let last = data.join(LAST);
        let (d, o, base) = (data.clone(), offer.clone(), serve(b"MZ-", true));
        let job = std::thread::spawn(move || fetch_offer(&[base], &d, "9.9.9", &o, "win"));
        let t0 = std::time::Instant::now();
        while std::fs::metadata(data.join("update/a.exe")).map(|m| m.len()).unwrap_or(0) < 3 && t0.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(!last.exists(), "받는 동안에는(그대로 전원이 꺼질 수 있음) 아직 안 적음");
        stop_curls();
        assert!(job.join().unwrap().is_err());
        assert!(!last.exists(), "끝내느라 멈춘 것도 안 적음");
        *CURLS.lock().unwrap() = (false, Vec::new());
        // 다른 파일이 옴 — 해 본 것으로 적고, 까닭은 인터넷이 아님
        assert!(fetch_offer(&[serve(b"MZ-bad", false)], &data, "9.9.9", &offer, "win").unwrap_err().unsigned);
        let wait = |last: &Path| wanted("9.9.9", "0.9.88", std::fs::read_to_string(last).ok().as_deref(), now_secs());
        assert!(!wait(&last), "6시간 기다림");
        clear_leftover(&data);
        assert!(!wait(&last), "남은 파일이 없으면 기다림은 그대로");
        // 반만 오고 끊김 — 받다 꺼진 것과 달리 해 본 것이라 기다림이 풀리지 않음
        assert!(!fetch_offer(&[serve(b"MZ-", false)], &data, "9.9.9", &offer, "win").unwrap_err().unsigned);
        clear_leftover(&data);
        assert!(!wait(&last), "끊긴 받기는 켤 때마다 다시 하지 않음");
        // 다 받아 두고 바꾸기 전에 꺼짐 — 다음에 켜면 바로
        fetch_offer(&[serve(b"MZ-new", false)], &data, "9.9.9", &offer, "win").expect("맞는 파일");
        assert!(!wait(&last));
        clear_leftover(&data);
        assert!(wait(&last) && !data.join("update").exists());
        let _ = std::fs::remove_dir_all(&data);
    }

    /// 앱이 끝날 때 도는 받기가 남지 않고, 그 뒤로는 새로 부르지도 않음
    #[test]
    fn curls_stop_with_the_app() {
        let _one = CURL_TEST.lock().unwrap_or_else(|e| e.into_inner());
        // 붙기만 하고 답은 안 하는 서버 — 멈추지 않으면 30초를 기다림
        let quiet = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", quiet.local_addr().unwrap());
        let t0 = std::time::Instant::now();
        let u = url.clone();
        let job = std::thread::spawn(move || run_curl(&["--max-time", "30", &u]));
        // 말로 부르기 모델 받기도 같은 목록에
        let dir = std::env::temp_dir().join(format!("mypet-curls-{}", std::process::id()));
        let model = crate::voice::ModelFile { name: "m.bin", url: url.clone().leak(), size: 9, sha: "" };
        let d = dir.clone();
        let voice = std::thread::spawn(move || crate::voice::fetch(&d, &model, &|_| {}, &std::sync::atomic::AtomicBool::new(false)));
        while CURLS.lock().unwrap().1.len() < 2 && t0.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(CURLS.lock().unwrap().1.len(), 2);
        stop_curls();
        assert!(job.join().unwrap().is_err() && voice.join().unwrap().is_err(), "멈춘 받기는 못 받은 것");
        assert!(t0.elapsed() < Duration::from_secs(20), "기다리지 않고 바로 멈춤");
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(run_curl(&["--max-time", "30", &url]), Err(crate::lang::t("앱을 끝내는 중").to_string()));
        *CURLS.lock().unwrap() = (false, Vec::new());
    }

    #[test]
    fn when() {
        assert!(wanted("0.2.4", "0.2.3", None, 1000));
        assert!(!wanted("0.2.3", "0.2.3", None, 1000), "같은 판");
        assert!(!wanted("0.2.2", "0.2.3", None, 1000), "옛 판");
        assert!(!wanted("", "0.2.3", None, 1000), "판을 모름");
        assert!(!wanted("0.2.4-beta", "0.2.3", None, 1000), "모양이 다름");
        assert!(!wanted("0.2.4", "0.2.3", Some("0.2.4 900\n"), 1000), "같은 판을 방금 받아 봄 — 되풀이 안 함");
        assert!(wanted("0.2.4", "0.2.3", Some("0.2.4 900"), 900 + 6 * 3600), "6시간 지나면 다시");
        assert!(wanted("0.2.5", "0.2.3", Some("0.2.4 900"), 1000), "다른 판이면 바로");
    }

    /// 가짜 배포 자리(MYPET_UPDATE_URL, 9.9.9 판)·빈 데이터 폴더(MYPET_DATA_DIR)로:
    /// 지금 업데이트 = 6시간 기다림 없이 받음, 받아 둔 건 다시 받지 않음, 저절로 확인은 6시간 기다림을 지킴
    #[test]
    #[ignore]
    fn check_now() {
        let f = check_and_download(true).expect("확인").expect("9.9.9 을 받아야");
        assert_eq!(f.version, "9.9.9");
        let t0 = std::fs::metadata(&f.file).and_then(|m| m.modified()).unwrap();
        assert!(check_and_download(false).expect("확인").is_none(), "저절로 확인은 방금 받은 판을 6시간 다시 안 받음");
        std::thread::sleep(Duration::from_millis(1100));
        let g = check_and_download(true).expect("확인").expect("누르면 바로");
        assert_eq!(std::fs::metadata(&g.file).and_then(|m| m.modified()).unwrap(), t0, "받아 둔 것을 그대로 씀");
    }

    /// 아이콘펫 주소 먼저, 안 되면 GitHub 로 한 번 더. 시험 주소(MYPET_UPDATE_URL)는 그것만
    #[test]
    fn addresses() {
        let both = vec![UPDATE_BASE.to_owned(), UPDATE_FALLBACK.to_owned()];
        assert!(UPDATE_BASE.starts_with("https://iconpet.co.kr/"), "기본은 아이콘펫 주소");
        assert_eq!(UPDATE_FALLBACK, "https://github.com/vaccorp/mypet-releases/releases", "깔린 옛 판과 같은 GitHub 자리");
        assert_eq!(bases_from(None), both);
        assert_eq!(bases_from(Some("  ".into())), both, "빈 값은 없는 것과 같음");
        assert_eq!(bases_from(Some("http://127.0.0.1:9/rel/".into())), vec!["http://127.0.0.1:9/rel".to_owned()], "시험 주소 하나만, 끝 / 뗌");
        // 아이콘펫이 안 되면 GitHub 로, 된 주소 번호를 알려 줌
        let mut tried = Vec::new();
        let r = first_ok(&both, |b| {
            tried.push(b.to_owned());
            if b == UPDATE_BASE { Err("이름 전파 전".to_owned().into()) } else { Ok(7) }
        });
        assert_eq!(r, Ok((7, 1)));
        assert_eq!(tried, both, "차례대로 두 번");
        // 아이콘펫이 되면 GitHub 는 안 봄
        let mut n = 0;
        assert_eq!(first_ok(&both, |_| { n += 1; Ok(1) }), Ok((1, 0)));
        assert_eq!(n, 1);
        // 둘 다 안 되면 주소마다 까닭
        let e = first_ok::<u8>(&both, |_| Err("끊김".to_owned().into())).unwrap_err();
        assert!(!e.unsigned && e.why.contains("iconpet.co.kr") && e.why.contains("github.com") && e.why.matches("끊김").count() == 2, "{e}");
        // 한 곳은 서명이 안 맞고 다른 곳은 끊김 → 서명이 까닭
        let e = first_ok::<u8>(&both, |b| Err(Fail { why: "x".into(), unsigned: b == UPDATE_BASE })).unwrap_err();
        assert!(e.unsigned);
        // 파일은 판을 알려 준 주소부터
        let mut order = both.clone();
        order.rotate_left(1);
        assert_eq!(order[0], UPDATE_FALLBACK);
    }

    fn key(n: u8) -> (ed25519_dalek::SigningKey, String) {
        let k = ed25519_dalek::SigningKey::from_bytes(&[n; 32]);
        let p = k.verifying_key().as_bytes().iter().map(|x| format!("{x:02x}")).collect();
        (k, p)
    }

    /// 서명한 latest.json(윈도우 칸 하나)
    fn signed(k: &ed25519_dalek::SigningKey, version: &str, bytes: &[u8]) -> Value {
        use ed25519_dalek::Signer;
        let (size, sha) = (bytes.len() as u64, sha256_hex(bytes));
        let sig: String = k.sign(crate::sign::message(version, "win", "a.exe", size, &sha).as_bytes()).to_bytes().iter().map(|x| format!("{x:02x}")).collect();
        serde_json::json!({ "version": version, "win": { "file": "a.exe", "size": size, "sha256": sha, "sig": sig } })
    }

    /// 우리 키로 서명한 판만 받음 — 한 칸이라도 바뀌었거나 서명이 없거나 다른 키면 안 받음
    #[test]
    fn only_signed() {
        let (k, p) = key(7);
        let keys = [p.as_str()];
        let read = |v: &Value| read_offer(v.to_string().as_bytes(), "win", "0.9.85", &keys);
        let good = signed(&k, "0.9.86", b"MZ-new");
        let (v, o) = read(&good).expect("맞는 서명");
        let o = o.expect("새 판");
        assert_eq!((v.as_str(), o.file.as_str(), o.size), ("0.9.86", "a.exe", 6));
        assert!(verify(b"MZ-new", o.size, &o.sha, "win"));
        assert!(!verify(b"MZ-nex", o.size, &o.sha, "win"), "한 바이트 바뀐 파일");
        // 바뀐 파일에 맞춰 sha256 까지 고쳐 적어도 서명이 안 맞음
        let mut bad = good.clone();
        bad["win"]["sha256"] = sha256_hex(b"MZ-nex").into();
        assert!(read(&bad).unwrap_err().unsigned);
        assert!(!read_offer(b"<html>", "win", "0.9.85", &keys).unwrap_err().unsigned, "로그인 화면 같은 답은 서명 탓이 아님");
        for (k, x) in [("size", Value::from(7)), ("file", "b.exe".into()), ("sig", "".into()), ("sig", Value::Null), ("sig", "00".repeat(64).into())] {
            let mut bad = good.clone();
            bad["win"][k] = x;
            assert!(read(&bad).is_err(), "{k} 를 바꿈");
        }
        // 예전에 서명한 파일을 더 높은 판이라고 속임
        let mut bad = good.clone();
        bad["version"] = "0.9.99".into();
        assert!(read(&bad).is_err());
        // 다른 사람의 키 · 다른 운영체제 칸의 서명
        assert!(read(&signed(&key(8).0, "0.9.86", b"MZ-new")).is_err());
        let mut mac = good.clone();
        mac["mac"] = good["win"].clone();
        assert!(read_offer(mac.to_string().as_bytes(), "mac", "0.9.85", &keys).is_err());
        // 지금 판·옛 판은 서명이 없어도 오류가 아님(그냥 새 판이 없는 것)
        assert_eq!(read_offer(br#"{"version":"0.9.84","win":{}}"#, "win", "0.9.85", &keys), Ok(("0.9.84".into(), None)));
    }

    /// 앱에 박힌 공개키는 쓸 수 있는 모양이고, 시험 키로 한 서명은 받지 않음
    #[test]
    fn built_in_key() {
        for k in crate::sign::PUBLIC_KEYS {
            assert!(ed25519_dalek::VerifyingKey::from_bytes(&crate::sign::hex_bytes::<32>(k).expect("16진수 64자")).is_ok());
        }
        assert!(read_offer(signed(&key(7).0, "9.9.9", b"MZ").to_string().as_bytes(), "win", "0.9.85", crate::sign::PUBLIC_KEYS).is_err());
    }

    /// 직접 빌드한 판은 시험용 환경값이 있어도 스스로 업데이트하지 않음(공식 판은 이 시험이 아무것도 보지 않음)
    #[test]
    fn custom_build_never_self_updates() {
        if !official() {
            unsafe { std::env::set_var("MYPET_UPDATE_TEST", "1") };
            assert!(!enabled() && off_note().is_some());
        }
    }

    /// 받아 확인한 뒤 바꾸기 전에 파일이 바뀌면 쓰지 않음(그 파일은 버림)
    #[test]
    fn changed_after_download_is_refused() {
        let file = std::env::temp_dir().join(format!("mypet-found-{}.zip", std::process::id()));
        std::fs::write(&file, b"PK-new").unwrap();
        let found = Found { version: "9.9.9".into(), file: file.clone(), size: 6, sha: sha256_hex(b"PK-new") };
        assert_eq!(still_same(&found, "mac").unwrap(), b"PK-new");
        std::fs::write(&file, b"PK-bad").unwrap();
        #[cfg(target_os = "macos")]
        assert!(apply(&found).is_err());
        assert!(still_same(&found, "mac").is_err() && !file.exists());
    }

    #[test]
    fn files() {
        assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        let sha = sha256_hex(b"MZ-new");
        assert!(verify(b"MZ-new", 6, &sha, "win"));
        assert!(!verify(b"MZ-new", 7, &sha, "win"), "크기가 다름");
        assert!(!verify(b"MZ-new", 6, &sha256_hex(b"MZ-old"), "win"), "다른 파일");
        assert!(!verify(b"MZ-new", 6, &sha, "mac"), "맥은 zip");
        assert!(verify(b"PK-zip", 6, &sha256_hex(b"PK-zip"), "mac"));
    }
}
