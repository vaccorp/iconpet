//! 아이콘펫이 만드는 파일의 목록 — 지울 때 여기 적힌 것만 지움(install.rs).
//!
//! 사람은 아이콘펫 폴더와 펫 자료 폴더 안 어디에나 자기 파일을 둘 수 있다. 그래서 폴더를 통째로 지우지 않고,
//! 앱이 만드는 파일을 자리마다 적어 둔 아래 목록과 하나씩 맞춰 본다. 목록에 없으면 남의 것이라 그대로 둔다.
//! · 폴더는 목록에 있고 비었을 때만 지움. 링크는 따라가지도, 지우지도 않음.
//! · 펫·캐릭터 폴더는 이름이 제각각이라 앱이 그 안에 적어 둔 속 번호(pet.json·char.json)로 앎.
//! · 웹 화면 자료(EBWebView)만 통째로 — 속 파일 이름을 브라우저가 정함.
//! · 앱이 새 파일을 만들게 되면 여기에도 적음. 빠뜨리면 지운 뒤에 그 파일이 남음(시험 `everything_the_app_writes_is_listed`).
#![cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]

use crate::home;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use unicode_normalization::UnicodeNormalization;

/// 권한을 좁히려고 새로 만드는 동안 잠깐 쓰는 이름 끝(파일 복사본 · 비켜 둔 폴더, acl.rs)
pub const COPY: &str = ".iconpet-copy";
pub const ASIDE: &str = ".iconpet-aside";

// ---------------------------------------------------------------- 목록

/// 설치 폴더 바로 아래의 프로그램(윈도우) — 바꾸다 남은 것과 쓰기 시험까지
#[cfg_attr(not(windows), allow(dead_code))]
const PROGRAM: &[&str] = &[
    crate::install::EXE_NAME,
    crate::install::UNINSTALL_EXE,
    "IconPet.exe.new",
    "IconPet.old.exe",
    "mypet.exe.new",
    "mypet.old.exe",
    ".iconpet-write-test-{n}",
    ".아이콘펫-쓰기-시험-{n}",
];

/// 앱 자료(Data) 안
const DATA: &[&str] = &[
    "settings.json",
    "settings.tmp",
    "version.txt",
    "private.txt",
    "THIRD-PARTY-NOTICES.txt",
    "IconPet.ico",
    "아이콘펫.ico",
    "iconpet.log",
    "iconpet.log.1",
    "mypet.log",
    "mypet.log.1",
    "mypet.lock",
    "mypet.port",
    "uninstall.lock",
    "bridge.json",
    "bridge.tmp",
    "quick.json",
    "quick.tmp",
    "models.json",
    "models.tmp",
    "history.json",
    "moved.json",
    "moved.tmp",
    "옮겨 옴.json",
    "official-pets.json",
    "official-pets.json.tmp",
    "sync.json",
    "sync.hdr",
    ".sync.json.new",
    ".쓰기-시험",
    "login-{id}.command",
    "webview/EBWebView/**",
    "site-icons/{hex}.png",
    "site-icons/{hex}.tmp",
    // 새 판 받기
    "update.last",
    "update/iconpet-win-x64.exe",
    "update/iconpet-mac-arm64.zip",
    "update/mypet-win-x64.exe",
    "update/mypet-mac-arm64.zip",
    "update/unzip/mypet.app/**",
    "공식 펫 채우기/{move}.webp",
    // 펫 공방
    "받는 중/.studio-in-{n}-{n}.zip",
    "studio/prefs.json",
    "studio/prefs.json.tmp",
    "studio/cost.json",
    "studio/refs/{n}.{pic}",
    "studio/jobs/{n}/job.json",
    "studio/jobs/{n}/job.json.tmp",
    "studio/jobs/{n}/prompt.txt",
    "studio/jobs/{n}/look.json",
    "studio/jobs/{n}/out.part",
    "studio/jobs/{n}/ref{n}.{pic}",
    "studio/jobs/{n}/out.{pic}",
    "studio/jobs/{n}/out.{clip}",
    "studio/work/{id}-{n}/system.md",
    "studio/work/{id}-{n}/look.json",
    "studio/work/{id}-{n}/opencode.json",
    "studio/work/{id}-{n}/material{n}.{pic}",
    // 사진으로 펫 만들기
    "만든 펫/받은사진.{ext}",
    "만든 펫/{when}-{any}/photo.png",
    "만든 펫/{when}-{any}/make.json",
    "만든 펫/{when}-{any}/plan/photo.png",
    "만든 펫/{when}-{any}/plan/look.json",
    "만든 펫/{when}-{any}/plan/opencode.json",
    "만든 펫/{when}-{any}/sheet-{n}/guide.png",
    "만든 펫/{when}-{any}/sheet-{n}/photo.png",
    "만든 펫/{when}-{any}/sheet-{n}/prompt.txt",
    "만든 펫/{when}-{any}/sheet-{n}/look.json",
    "만든 펫/{when}-{any}/sheet-{n}/out.part",
    "만든 펫/{when}-{any}/sheet-{n}/sheet.png",
    "만든 펫/{when}-{any}/sheet-{n}/sheet-{n}.png",
    "만든 펫/{when}-{any}/sheet-{n}/out.{pic}",
    "만든 펫/{when}-{any}/{move}/cells.png",
    "만든 펫/{when}-{any}/{move}/cells.json",
    "만든 펫/{when}-{any}/pack/pet.json",
    "만든 펫/{when}-{any}/pack/preview.png",
    "만든 펫/{when}-{any}/pack/motions/{move}.png",
];

/// 펫 폴더 하나 안
const PET: &[&str] = &[
    "pet.json",
    "pet.tmp",
    "history.json",
    "history.tmp",
    "history-old.jsonl",
    "memory.md",
    "icon.png",
    "icon.tmp",
    "system.md",
    "mcp.json",
    "회고/{day}.md",
    "지난 대화/{n}.json",
    "지난 대화/{n}.tmp",
    "지난 대화/{n}-{n}.json",
    "지난 대화/{n}-{n}.tmp",
];

/// 캐릭터 폴더 하나 안
const CHAR: &[&str] =
    &["char.json", "char.tmp", "char.json.tmp", ".char.json.new", "face.png", "still-{mood}.png", "move-{move}.png", ".move-{move}.png.new"];

/// 캐릭터들이 든 폴더 바로 아래의 넣다 만 것(파일 · 캐릭터 폴더)
const CHARS_TEMP: &[&str] = &[".studio-in-{n}-{n}.zip", ".sync-in-{n}-{id}.zip"];
const CHAR_TEMP: &[&str] = &[".new-{id}", ".old-{id}-{n}"];

/// 예전 자리(home::legacy_dir)의 프로그램
#[cfg_attr(not(windows), allow(dead_code))]
const OLD_PROGRAM: &[&str] = &[
    "app/mypet.exe",
    "app/mypet.exe.new",
    "app/mypet.old.exe",
    "app/mypet.ico",
    "app/version.txt",
    "mypet.lock",
    "mypet.port",
    "update/iconpet-win-x64.exe",
    "update/mypet-win-x64.exe",
];

// ---------------------------------------------------------------- 이름 맞추기

/// 목록의 {…} 자리에 앱이 지어 붙이는 글자인가
fn made(kind: &str, s: &str) -> bool {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let shape = |s: &str, want: &str| s.len() == want.len() && s.bytes().zip(want.bytes()).all(|(b, w)| if w == b'0' { b.is_ascii_digit() } else { b == w });
    let one_of = |all: &[&str]| all.contains(&s.to_ascii_lowercase().as_str());
    match kind {
        "n" => digits(s),
        "hex" => s.len() == 16 && s.bytes().all(|b| b.is_ascii_hexdigit()),
        "id" => !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._".contains(&b)),
        "day" => shape(s, "0000-00-00"),
        "stamp" => shape(s, "0000-00-00 0000"),
        "when" => shape(s, "0000-000000"),
        "ext" => (1..=5).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric()),
        "pic" => one_of(&["png", "jpg", "jpeg", "webp", "gif"]),
        "clip" => one_of(&["mp4", "webm", "mov"]),
        "move" => crate::pack::is_move(s),
        "mood" => crate::pack::MOODS.contains(&s),
        "any" => !s.is_empty(),
        _ => unreachable!("모르는 꼴 {{{kind}}}"),
    }
}

/// 목록의 이름 하나와 맞는가
fn fits(pat: &str, s: &str) -> bool {
    let Some((head, tail)) = pat.split_once('{') else { return pat == s };
    let Some(rest) = s.strip_prefix(head) else { return false };
    let (kind, after) = tail.split_once('}').expect("닫지 않은 {");
    rest.char_indices().map(|(i, _)| i).chain([rest.len()]).any(|i| made(kind, &rest[..i]) && fits(after, &rest[i..]))
}

/// 목록과 맞춰 볼 이름 — 앱이 비켜 두며 뒤에 붙인 것(home::make_room · acl.rs)을 뗌
fn plain(name: &str) -> String {
    let n: String = name.nfc().collect();
    let n = [COPY, ASIDE].iter().find_map(|end| n.strip_suffix(end)).unwrap_or(&n);
    match n.rsplit_once(" (새로 생김 ") {
        Some((head, tail)) if fits("{stamp})", tail) || fits("{stamp}) {n}", tail) => head.to_owned(),
        _ => n.to_owned(),
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Is {
    /// 목록에 없음
    Other,
    File,
    /// 우리 파일이 든 폴더
    Folder,
    /// 통째로 우리 것인 폴더
    Whole,
}

/// 폴더에서부터의 자리(이름들)가 목록에 있는가
fn look(at: &[String], list: &[&str]) -> Is {
    for pat in list {
        let names: Vec<&str> = pat.split('/').collect();
        let whole = names.last() == Some(&"**");
        let names = if whole { &names[..names.len() - 1] } else { &names[..] };
        if at.len() > names.len() || !at.iter().zip(names).all(|(s, p)| fits(p, s)) {
            continue;
        }
        return match (at.len() == names.len(), whole) {
            (true, true) => Is::Whole,
            (true, false) => Is::File,
            _ => Is::Folder,
        };
    }
    Is::Other
}

// ---------------------------------------------------------------- 찾기

/// 폴더 안에서 찾은 우리 것
#[derive(Default, Debug)]
pub struct Ours {
    files: Vec<PathBuf>,
    /// 통째로 우리 것인 폴더
    whole: Vec<PathBuf>,
    /// 우리가 만든 폴더(깊은 것부터) — 비면 지움
    dirs: Vec<PathBuf>,
    /// 둘러본 폴더에 있던 남의 것
    others: Vec<PathBuf>,
}

/// 폴더 안의 (자리, 목록과 맞춰 볼 이름, 진짜 폴더인가). 링크는 폴더로 치지 않음
fn entries(dir: &Path) -> Vec<(PathBuf, String, bool)> {
    let mut v: Vec<_> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        // Finder 가 폴더를 열 때마다 저절로 만드는 것 — 남의 것으로 치지 않고, 다른 것이 없을 때 폴더와 함께 치움(`drop_dir`)
        .filter(|e| !(cfg!(target_os = "macos") && e.file_name() == ".DS_Store"))
        .map(|e| (e.path(), plain(&e.file_name().to_string_lossy()), e.file_type().is_ok_and(|t| t.is_dir())))
        .collect();
    v.sort();
    v
}

fn is_link(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink())
}

fn is_file(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.is_file())
}

/// 앱이 폴더에 적어 둔 속 번호 → (번호, 이름). 우리가 만든 폴더가 아니면 None
fn mark(dir: &Path, file: &str) -> Option<(String, String)> {
    let folder = dir.file_name()?.to_string_lossy().into_owned();
    let p = dir.join(file);
    if !is_file(&p) {
        return home::legacy_pet_id(&folder).then(|| (folder.clone(), folder)); // 번호를 적기 전 판의 펫(이름이 곧 번호)
    }
    let Ok(v) = serde_json::from_slice::<Value>(&fs::read(&p).ok()?) else {
        return Some((folder.clone(), folder)); // 쓰다 끊겨 깨짐 — 이 이름으로 두는 것은 앱뿐
    };
    let text = |k: &str| v[k].as_str().unwrap_or_default().to_owned();
    // 펫 묶음(zip)을 사람이 풀어 둔 것도 pet.json 이 있음 — 그것은 motions 가 적혀 있음
    let ok = if file == "pet.json" { !text("id").is_empty() && v["motions"].is_null() } else { v["moves"].is_array() };
    ok.then(|| (if text("id").is_empty() { folder } else { text("id") }, text("name")))
}

/// dir 바로 아래의 우리 폴더들. 같은 번호가 여럿이면(사람이 베껴 둔 것) 앱이 짓는 이름 하나만
fn marked(dir: &Path, file: &str) -> Vec<PathBuf> {
    let mut v: Vec<(String, bool, usize, PathBuf)> = entries(dir)
        .into_iter()
        .filter(|(_, _, is_dir)| *is_dir)
        .filter_map(|(p, folder, _)| {
            let (id, name) = mark(&p, file)?;
            Some((id, !home::name_fits(&folder, &name), folder.len(), p))
        })
        .collect();
    v.sort();
    v.dedup_by(|b, a| a.0 == b.0);
    v.into_iter().map(|(_, _, _, p)| p).collect()
}

impl Ours {
    /// 목록에 맞는 것을 모음(at = 목록의 어느 자리에 와 있는가)
    fn walk(&mut self, dir: &Path, at: &mut Vec<String>, list: &[&str]) {
        for (p, name, is_dir) in entries(dir) {
            at.push(name);
            match look(at, list) {
                Is::File if is_file(&p) => self.files.push(p),
                Is::Whole if is_dir => self.whole.push(p),
                Is::Folder if is_dir => {
                    self.walk(&p, at, list);
                    self.dirs.push(p);
                }
                _ => self.others.push(p),
            }
            at.pop();
        }
    }

    /// 목록 하나로 다 아는 폴더
    fn folder(&mut self, dir: &Path, list: &[&str]) {
        self.walk(dir, &mut Vec::new(), list);
        self.dirs.push(dir.to_owned());
    }

    /// 펫(또는 캐릭터) 폴더들이 든 폴더. gone = 지운 것을 옮겨 둔 폴더(같은 번호가 여럿일 수 있음)
    fn group(&mut self, dir: &Path, file: &str, gone: bool) {
        let list = if file == "pet.json" { PET } else { CHAR };
        let ours = marked(dir, file);
        for (p, name, is_dir) in entries(dir) {
            // 번호를 적기 전 판은 지운 것을 "<번호>-<때>" 로 옮겼음
            let old = || name.split_once('-').is_some_and(|(id, at)| (home::legacy_pet_id(id) || crate::pack::valid_id(id)) && made("n", at));
            let kept = if gone { old() || mark(&p, file).is_some() } else { CHAR_TEMP.iter().any(|t| fits(t, &name)) };
            if is_dir && (kept || ours.contains(&p)) {
                self.folder(&p, list);
            } else if is_file(&p) && CHARS_TEMP.iter().any(|t| fits(t, &name)) {
                self.files.push(p);
            } else {
                self.others.push(p);
            }
        }
        self.dirs.push(dir.to_owned());
    }

    fn pets(&mut self, home: &Path) {
        let ours = marked(home, "pet.json");
        for (p, name, is_dir) in entries(home) {
            match name.as_str() {
                home::CHARS | home::OLD_CHARS if is_dir => self.group(&p, "char.json", false),
                home::GONE_PETS | home::OLD_GONE_PETS if is_dir => self.group(&p, "pet.json", true),
                home::GONE_CHARS | home::OLD_GONE_CHARS if is_dir => self.group(&p, "char.json", true),
                _ if is_dir && ours.contains(&p) => self.folder(&p, PET),
                n if is_file(&p) && fits(".iconpet-write-test-{n}", n) => self.files.push(p),
                _ => self.others.push(p),
            }
        }
        self.dirs.push(home.to_owned());
    }
}

/// 앱 자료 폴더의 목록(목소리·말 알아듣기 모델은 받는 쪽의 목록 그대로)
fn data_list() -> Vec<String> {
    let models = crate::voice::file_names().into_iter().map(|n| format!("models/{n}")).chain(crate::tts::file_names().into_iter().map(|n| format!("models/voice/{n}")));
    let official = crate::official::REFS.iter().flat_map(|r| [r.code, r.gid]).flat_map(|c| ["{id}.zip", "{id}.part", "{id}/{move}.webp"].map(|n| format!("공식 펫 받기/{c}-{n}")));
    DATA.iter().map(|s| (*s).to_owned()).chain(official).chain(models.flat_map(|n| [format!("{n}.part"), format!("{n}.ok"), n])).collect()
}

/// 자료 폴더(아이콘펫 폴더, 아니면 다른 곳에 둔 펫 자료 폴더)에서 우리 것을 찾음
pub fn find(dir: &Path) -> Ours {
    if dir == home::root() { in_root(dir) } else { in_pets(dir) }
}

/// 아이콘펫 폴더의 자료(설정·기록·펫). 프로그램은 `program`
fn in_root(root: &Path) -> Ours {
    let mut o = Ours::default();
    let list = data_list();
    let list: Vec<&str> = list.iter().map(String::as_str).collect();
    for (p, name, _) in entries(root) {
        // 사람이 이 두 폴더를 다른 디스크로 이어 두었으면(링크) 그 안의 우리 것도 봄 — 링크 자체는 남의 것
        if is_link(&p) {
            o.others.push(p.clone());
        }
        match name.as_str() {
            home::APP_DATA | home::OLD_APP_DATA if p.is_dir() => o.folder(&p, &list),
            home::PETS | home::OLD_PETS if p.is_dir() => o.pets(&p),
            _ if !is_link(&p) => o.others.push(p),
            _ => {}
        }
    }
    o.dirs.push(root.to_owned());
    o
}

/// 다른 곳에 둔 펫 자료 폴더
fn in_pets(home: &Path) -> Ours {
    let mut o = Ours::default();
    o.pets(home);
    o
}

/// 설치 폴더의 프로그램 파일
#[cfg_attr(not(windows), allow(dead_code))]
pub fn program(root: &Path) -> Vec<PathBuf> {
    entries(root).into_iter().filter(|(p, name, _)| is_file(p) && PROGRAM.iter().any(|t| fits(t, name))).map(|(p, _, _)| p).collect()
}

/// 예전 자리 — 프로그램만, all 이면 아직 옮기지 못한 자료도
#[cfg_attr(not(windows), allow(dead_code))]
pub fn in_legacy(dir: &Path, all: bool) -> Ours {
    let mut o = Ours::default();
    let mut list: Vec<String> = OLD_PROGRAM.iter().map(|s| (*s).to_owned()).collect();
    if all {
        list.extend(data_list());
        for (n, file, gone) in [("pets", "pet.json", false), ("characters", "char.json", false), (home::OLD_GONE_PETS, "pet.json", true), (home::OLD_GONE_CHARS, "char.json", true)] {
            if fs::symlink_metadata(dir.join(n)).is_ok_and(|m| m.is_dir()) {
                o.group(&dir.join(n), file, gone);
            }
        }
    }
    o.folder(dir, &list.iter().map(String::as_str).collect::<Vec<_>>());
    o
}

// ---------------------------------------------------------------- 지우기

/// 빈 폴더 하나를 지움(Finder 가 만든 것만 남았으면 그것과 함께)
fn drop_dir(p: &Path) {
    if is_link(p) || fs::read_dir(p).is_err() || !entries(p).is_empty() {
        return;
    }
    if cfg!(target_os = "macos") {
        let _ = fs::remove_file(p.join(".DS_Store"));
    }
    // 막 지운 파일을 다른 프로그램이 놓는 중이면 잠깐 뒤에 됨
    for _ in 0..5 {
        if fs::remove_dir(p).is_ok() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
}

/// 속이 빈 폴더들만 깊은 것부터 지움
#[cfg(any(target_os = "macos", test))]
fn drop_empty(p: &Path) {
    for (kid, _, is_dir) in entries(p) {
        if is_dir {
            drop_empty(&kid);
        }
    }
    drop_dir(p);
}

impl Ours {
    /// 아주 지움. 막 끝난 프로그램(웹 화면)이 잡고 있는 것은 1초씩 쉬며 tries 번까지
    #[cfg(any(windows, test))]
    pub fn remove(mut self, tries: u32) {
        let left = |r: std::io::Result<()>| r.is_err_and(|e| e.kind() != std::io::ErrorKind::NotFound);
        for i in 0..tries {
            if i > 0 {
                std::thread::sleep(std::time::Duration::from_secs(1));
            }
            self.files.retain(|p| left(fs::remove_file(p)));
            self.whole.retain(|p| left(fs::remove_dir_all(p)));
            if self.files.is_empty() && self.whole.is_empty() {
                break;
            }
        }
        self.dirs.iter().for_each(|d| drop_dir(d));
    }

    /// 휴지통으로(되살릴 수 있음). 남의 것이 없으면 top 을 통째로, 있으면 우리 것만 같은 꼴의 폴더에 모아 보내고 남의 것은 제자리에.
    /// 못 보내면 모은 것을 제자리로
    #[cfg(any(target_os = "macos", test))]
    pub fn trash(self, top: &Path, send: impl Fn(&Path) -> Result<(), String>) -> Result<(), String> {
        if self.others.is_empty() && !is_link(top) {
            return send(top);
        }
        // 이름만 바꿔 모으므로 같은 디스크 안이어야 함 — 이어 둔(링크) 폴더의 것은 그 폴더 안에 따로 모아 먼저 보냄(막히면 나머지도 그대로 두려고)
        let mut tops: Vec<&Path> = self.others.iter().map(PathBuf::as_path).filter(|p| p.parent() == Some(top) && is_link(p)).collect();
        tops.push(top);
        let hold = |t: &Path| t.join(format!(".iconpet-trash-{}", std::process::id()));
        let bag = |t: &Path| hold(t).join(t.file_name().unwrap_or_default());
        let put = |p: &Path| -> std::io::Result<PathBuf> {
            let t = tops.iter().find(|t| p.starts_with(t)).unwrap_or(&top);
            let to = bag(t).join(p.strip_prefix(t).map_err(std::io::Error::other)?);
            fs::create_dir_all(to.parent().unwrap_or(t))?;
            fs::rename(p, &to)?;
            Ok(to)
        };
        let mut moved: Vec<(&Path, PathBuf)> = Vec::new();
        let r = (self.files.iter().chain(&self.whole)).try_for_each(|p| put(p).map(|to| moved.push((p, to))).map_err(|e| e.to_string()));
        let r = r.and_then(|()| tops.iter().map(|t| bag(t)).filter(|b| b.exists()).try_for_each(|b| send(&b)));
        if r.is_err() {
            for (p, to) in moved.iter().rev() {
                let _ = fs::rename(to, p);
            }
        }
        tops.iter().for_each(|t| drop_empty(&hold(t)));
        r?;
        self.dirs.iter().for_each(|d| drop_dir(d));
        Ok(())
    }
}

/// 앱 자료 폴더의 at 자리에 있는 dir 에서 목록에 없는 것
#[cfg(test)]
pub fn unlisted_data(dir: &Path, at: &[&str]) -> Vec<PathBuf> {
    let (mut o, list) = (Ours::default(), data_list());
    o.walk(dir, &mut at.iter().map(|s| (*s).to_owned()).collect(), &list.iter().map(String::as_str).collect::<Vec<_>>());
    o.others
}

/// 캐릭터들이 든 폴더에서 목록에 없는 것
#[cfg(test)]
pub fn unlisted_chars(dir: &Path) -> Vec<PathBuf> {
    let mut o = Ours::default();
    o.group(dir, "char.json", false);
    o.others
}

#[cfg(test)]
impl Ours {
    pub fn unlisted(&self) -> &[PathBuf] {
        &self.others
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 앱이 만든 것(지운 뒤 하나도 남지 않아야 함)
    const APP: &[&str] = &[
        "Data/settings.json",
        "Data/settings.json (새로 생김 2026-12-16 0352)",
        "Data/iconpet.log (새로 생김 2026-12-16 0352) 2",
        "Data/uninstall.lock",
        "Data/bridge.json",
        "Data/login-claude-install.command",
        "Data/site-icons/00ff00ff00ff00ff.png",
        "Data/models/silero-vad-v6.2-F32.gguf",
        "Data/models/silero-vad-v6.2-F32.gguf.ok",
        "Data/models/voice/voice.bin.part",
        "Data/webview/EBWebView/Default/Cache/아무 이름",
        "Data/webview (새로 생김 2026-12-16 0352)/EBWebView/Local State",
        "Data/update/iconpet-win-x64.exe",
        "Data/공식 펫 받기/ref-bok-2f6161d1be.part",
        "Data/studio/refs/3.png",
        "Data/studio/jobs/12/job.json",
        "Data/studio/jobs/12/ref1.jpg",
        "Data/studio/jobs/12/out.mp4",
        "Data/만든 펫/1215-093012-판다/photo.png",
        "Data/만든 펫/1215-093012-판다/sheet-1/sheet.png",
        "Data/만든 펫/1215-093012-판다/idle/cells.json",
        "Pets/판다/pet.json",
        "Pets/판다/history.json",
        "Pets/판다/memory.md.iconpet-copy",
        "Pets/판다/회고/2026-12-15.md",
        "Pets/판다/지난 대화/1765000000-2.json",
        "Pets/p6623cf99b833c/memory.md",
        "Pets/Characters/냥냥/char.json",
        "Pets/Characters/냥냥/move-walk.png",
        "Pets/Characters/냥냥/move-x-solo-yawn1.png",
        "Pets/Characters/냥냥/still-idle.png",
        "Pets/Characters/.old-u0123456789-h-4242/char.json",
        "Pets/Characters/.new-u0123456789/move-idle.png",
        "Pets/Characters/.studio-in-4242-0.zip",
        "Pets/Deleted Pets/뽀삐 2026-12-16 0352/pet.json",
        "Pets/Deleted Pets/p6623cf99b833d-1700000000/history.json",
        "Pets/Deleted Characters/콩이 2026-12-16 0352/char.json",
        "Pets/Deleted Characters/콩이 2026-12-16 0352/face.png",
    ];

    /// 사람이 둔 것(그대로 남아야 함) — 앱 폴더 안 어느 깊이든, 앱 파일과 비슷한 이름이어도
    const PERSON: &[&str] = &[
        "내 글.txt",
        "딴 폴더/a.txt",
        "iconpet-win-x64.exe",
        "Data/가계부.xlsx",
        "Data/settings (1).json",
        "Data/studio/내 사진.png",
        "Data/studio/refs/고양이.png",
        "Data/studio/jobs/12/메모.txt",
        "Data/update/다른 앱.exe",
        "Data/models/내 모델.gguf",
        "Data/webview/메모.txt",
        "Data/공식 펫 받기/내-사진.zip",
        "Data/만든 펫/1215-093012-판다/원본.psd",
        "Data/만든 펫/1215-093012-판다/sheet-1/고친 것.png",
        "Data/새 폴더/settings.json",
        "Pets/사진.jpg",
        "Pets/내 폴더/memory.md",
        "Pets/판다/일기.txt",
        "Pets/판다/회고/내 생각.md",
        "Pets/판다/지난 대화/모음.txt",
        "Pets/판다 - 복사본/pet.json",
        "Pets/판다 - 복사본/memory.md",
        "Pets/푼 묶음/pet.json",
        "Pets/푼 묶음/motions/idle.png",
        "Pets/Characters/냥냥/원본.png",
        "Pets/Characters/냥냥/move-내 그림.png",
        "Pets/Characters/내 그림/face.png",
        "Pets/Deleted Pets/여행-2024/history.json",
        "Pets/Deleted Characters/콩이 2026-12-16 0352/메모.txt",
    ];

    fn temp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("mypet-ours-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn put(root: &Path, list: &[&str]) {
        for f in list {
            let p = root.join(f);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            let body = match *f {
                "Pets/푼 묶음/pet.json" => r#"{"format":"iconpet-pet","id":"p1","name":"묶음","motions":{}}"#,
                "Pets/판다/pet.json" | "Pets/판다 - 복사본/pet.json" => r#"{"id":"p1","name":"판다"}"#,
                _ if f.ends_with("/pet.json") => r#"{"id":"p2","name":"뽀삐"}"#,
                _ if f.ends_with("/char.json") => r#"{"id":"u0123456789","name":"냥냥","moves":["walk"]}"#,
                _ => f,
            };
            fs::write(p, body).unwrap();
        }
    }

    /// 폴더 안의 모든 자리(파일과 폴더)
    fn all(root: &Path) -> Vec<String> {
        fn go(d: &Path, root: &Path, out: &mut Vec<String>) {
            for e in fs::read_dir(d).into_iter().flatten().flatten() {
                let n: String = e.path().strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/").nfc().collect();
                out.push(n);
                if e.file_type().unwrap().is_dir() {
                    go(&e.path(), root, out);
                }
            }
        }
        let mut v = Vec::new();
        go(root, root, &mut v);
        v.sort();
        v
    }

    /// 사람 것과 그것이 든 폴더만
    fn person_only(extra: &str) -> Vec<String> {
        let mut want: Vec<String> = PERSON.iter().flat_map(|f| f.match_indices('/').map(|(i, _)| f[..i].to_owned()).chain([(*f).to_owned()])).chain([extra.to_owned()]).collect();
        want.sort();
        want.dedup();
        want
    }

    /// 목록의 {…} 는 모두 아는 꼴이고, 목록 자체가 서로 다름
    #[test]
    fn list_is_well_formed() {
        let data = data_list();
        for pat in data.iter().map(String::as_str).chain([PROGRAM, PET, CHAR, CHARS_TEMP, CHAR_TEMP, OLD_PROGRAM].concat()) {
            for part in pat.split('{').skip(1) {
                made(part.split_once('}').unwrap_or_else(|| panic!("{pat}")).0, "x");
            }
        }
        let mut seen = data.clone();
        seen.sort();
        seen.dedup();
        assert_eq!(seen.len(), data.len());
    }

    #[test]
    fn person_files_stay_wherever_they_are() {
        for how in ["지움", "휴지통"] {
            let d = temp(if how == "지움" { "stay-rm" } else { "stay-trash" });
            let root = d.join("IconPet");
            put(&root, APP);
            put(&root, PERSON);
            fs::create_dir_all(root.join("빈 폴더")).unwrap();
            let before: Vec<Vec<u8>> = PERSON.iter().map(|f| fs::read(root.join(f)).unwrap()).collect();
            if how == "지움" {
                in_root(&root).remove(1);
            } else {
                let bin = d.join("휴지통");
                in_root(&root).trash(&root, |p| fs::rename(p, &bin).map_err(|e| e.to_string())).unwrap();
                let mut sent: Vec<String> = all(&bin).into_iter().filter(|f| bin.join(f).is_file()).collect();
                let mut want: Vec<String> = APP.iter().map(|s| (*s).to_owned()).collect();
                sent.sort();
                want.sort();
                assert_eq!(sent, want, "휴지통에는 우리 것이 제자리 꼴 그대로");
            }
            assert_eq!(all(&root), person_only("빈 폴더"), "{how}");
            assert_eq!(before, PERSON.iter().map(|f| fs::read(root.join(f)).unwrap()).collect::<Vec<_>>(), "{how}: 속도 그대로");
            let _ = fs::remove_dir_all(&d);
        }
    }

    #[test]
    fn nothing_of_ours_is_left() {
        let d = temp("clean");
        let root = d.join("IconPet");
        put(&root, APP);
        let o = in_root(&root);
        assert!(o.others.is_empty(), "{:?}", o.others);
        o.remove(1);
        assert_eq!(all(&d), Vec::<String>::new(), "폴더까지 남지 않음");
        // 휴지통도 폴더 하나로 — 되살리기 쉽게
        put(&root, APP);
        let sent = std::cell::RefCell::new(Vec::new());
        in_root(&root)
            .trash(&root, |p| {
                sent.borrow_mut().push(p.to_owned());
                Ok(())
            })
            .unwrap();
        assert_eq!(*sent.borrow(), [root.clone()]);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn failed_trash_puts_everything_back() {
        let d = temp("back");
        let root = d.join("IconPet");
        put(&root, APP);
        put(&root, PERSON);
        let before = all(&root);
        assert_eq!(in_root(&root).trash(&root, |_| Err("막힘".into())), Err("막힘".into()));
        assert_eq!(all(&root), before);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn program_only() {
        let d = temp("program");
        put(&d, &["IconPet.exe", "Uninstall IconPet.exe", "IconPet.old.exe", ".iconpet-write-test-77", "iconpet-win-x64.exe", "내 글.txt", "IconPet.exe.txt", "Data/settings.json", "mypet.exe.new/a.txt"]);
        let got: Vec<String> = program(&d).iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(got, [".iconpet-write-test-77", "IconPet.exe", "IconPet.old.exe", "Uninstall IconPet.exe"]);
        let _ = fs::remove_dir_all(&d);
    }

    /// 예전 자리: 앱만이면 옮기지 못한 펫은 남고, 모두면 우리 것만 지움
    #[test]
    fn legacy_place() {
        let d = temp("legacy");
        let pet = ["settings.json", "pets/p6623cf99b833c/history.json", "characters/u0123456789/char.json", "지운 펫/p6623cf99b833d-1700000000/memory.md"];
        put(&d, &["app/mypet.exe", "mypet.lock"]);
        put(&d, &pet);
        put(&d, &["내 글.txt", "pets/p6623cf99b833c/일기.txt"]);
        in_legacy(&d, false).remove(1);
        assert!(!d.join("app").exists() && !d.join("mypet.lock").exists());
        assert!(pet.iter().all(|f| d.join(f).is_file()));
        in_legacy(&d, true).remove(1);
        assert_eq!(all(&d), ["pets", "pets/p6623cf99b833c", "pets/p6623cf99b833c/일기.txt", "내 글.txt"]);
        let _ = fs::remove_dir_all(&d);
    }

    /// 사람이 이어 둔 링크: 속은 건드리지 않음. Pets 자체를 다른 디스크로 이어 두었으면 그 안의 우리 것만
    #[cfg(unix)]
    #[test]
    fn links_are_not_ours() {
        let d = temp("link");
        let (root, away, pets) = (d.join("IconPet"), d.join("내 자료"), d.join("다른 디스크"));
        put(&root, &["Data/settings.json"]);
        put(&away, &["prefs.json", "refs/1.png"]);
        put(&pets, &["판다/memory.md", "내 글.txt"]);
        fs::write(pets.join("판다/pet.json"), r#"{"id":"p1","name":"판다"}"#).unwrap();
        std::os::unix::fs::symlink(&away, root.join("Data/studio")).unwrap();
        std::os::unix::fs::symlink(&pets, root.join("Pets")).unwrap();
        in_root(&root).remove(1);
        assert_eq!(all(&d), ["IconPet", "IconPet/Data", "IconPet/Data/studio", "IconPet/Pets", "내 자료", "내 자료/prefs.json", "내 자료/refs", "내 자료/refs/1.png", "다른 디스크", "다른 디스크/내 글.txt"]);
        let _ = fs::remove_dir_all(&d);
    }

    /// 다른 디스크로는 이름을 바꿔 옮길 수 없음 — 이어 둔 Pets 의 것은 그 디스크 안에 따로 모아 보냄
    #[cfg(unix)]
    #[test]
    fn linked_pets_go_to_trash_from_their_own_disk() {
        for fail in [false, true] {
            let d = temp("disk");
            let (root, pets) = (d.join("IconPet"), d.join("다른 디스크"));
            put(&root, &["Data/settings.json"]);
            put(&pets, &["판다/memory.md", "내 글.txt"]);
            fs::write(pets.join("판다/pet.json"), r#"{"id":"p1","name":"판다"}"#).unwrap();
            std::os::unix::fs::symlink(&pets, root.join("Pets")).unwrap();
            let before = all(&d);
            let sent = std::cell::RefCell::new(Vec::new());
            let r = in_root(&root).trash(&root, |p| {
                if fail {
                    return Err("막힘".into());
                }
                let real = p.canonicalize().unwrap();
                let disk = if real.starts_with(pets.canonicalize().unwrap()) { "다른 디스크" } else { "이 디스크" };
                sent.borrow_mut().push((disk, all(&real)));
                fs::remove_dir_all(real).map_err(|e| e.to_string())
            });
            if fail {
                assert_eq!((r, all(&d)), (Err("막힘".into()), before));
            } else {
                r.unwrap();
                let want = |l: &[&str]| l.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
                assert_eq!(*sent.borrow(), [("다른 디스크", want(&["판다", "판다/memory.md", "판다/pet.json"])), ("이 디스크", want(&["Data", "Data/settings.json"]))]);
                assert_eq!(all(&d), ["IconPet", "IconPet/Pets", "다른 디스크", "다른 디스크/내 글.txt"]);
            }
            let _ = fs::remove_dir_all(&d);
        }
    }
}
