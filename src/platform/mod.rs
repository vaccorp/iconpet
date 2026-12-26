//! OS 마다 다른 일 — 모니터 작업 영역, 창 자리, 마우스, 브라우저·폴더 열기, 로그인할 때 켜기, 로그인 창(터미널) 띄우기,
//! 자식 프로그램 창 숨기기·끝내기. 바깥에서 부르는 이름은 맥·윈도우가 같다.

#[cfg(target_os = "macos")]
mod mac;
#[cfg(target_os = "macos")]
pub use mac::*;

#[cfg(windows)]
mod win;
#[cfg(windows)]
pub use win::*;

// 바탕화면 아이콘을 휴지통으로(게임 모드) — 이름 맞추기·알리는 말은 trash.rs, 윈도우 일은 trash_win.rs, 맥은 "아직 안 돼요"
mod trash;
#[cfg(not(windows))]
pub use trash::trash_icon;
#[cfg(windows)]
mod trash_win;
#[cfg(windows)]
pub use trash_win::trash_icon;
// 바로 열기(대화창 아래 칸 — quick.rs): 윈도우는 바탕화면 셸 항목·아이콘·열기
#[cfg(windows)]
mod quick_win;
#[cfg(windows)]
pub use quick_win::{quick_items, quick_open};

/// 다른 프로그램 창이 모니터 전체(작업 표시줄·메뉴 막대 자리까지)를 덮는가 — 전체 화면(게임·영상) 판단. 1 점 오차는 봐 줌
pub fn covers_screen(win: &crate::geom::Rect, screen: &crate::geom::Rect) -> bool {
    screen.w > 0.0
        && screen.h > 0.0
        && win.x <= screen.x + 1.0
        && win.y <= screen.y + 1.0
        && win.x + win.w >= screen.x + screen.w - 1.0
        && win.y + win.h >= screen.y + screen.h - 1.0
}

/// http·https 주소만 기본 브라우저로 연다(그 밖의 것은 무시)
pub fn safe_web_url(url: &str) -> Option<&str> {
    let u = url.trim();
    let lower = u.get(..8).unwrap_or(u).to_ascii_lowercase();
    if (lower.starts_with("https://") || lower.starts_with("http://")) && !u.chars().any(|c| c.is_control() || c == ' ') {
        Some(u)
    } else {
        None
    }
}

/// 메일 쓰기 주소(mailto:)를 운영체제에 넘겨도 되는 꼴로. 메일 주소가 아니면 None.
/// 받는 이와 제목·본문·참조만 남기고(파일 붙이기 같은 다른 칸은 뺌), 주소에 못 쓰는 글자는 %XX 로 바꿈
pub fn safe_mail_url(url: &str) -> Option<String> {
    let u = url.trim();
    let rest = u.get(7..).filter(|_| u[..7].eq_ignore_ascii_case("mailto:"))?;
    let (to, query) = rest.split_once('?').unwrap_or((rest, ""));
    if !to.contains('@') {
        return None;
    }
    let keep: Vec<&str> = query.split('&').filter(|p| p.split_once('=').is_some_and(|(k, _)| ["subject", "body", "cc", "bcc"].contains(&k.to_ascii_lowercase().as_str()))).collect();
    let text = if keep.is_empty() { to.to_owned() } else { format!("{to}?{}", keep.join("&")) };
    let mut out = String::from("mailto:");
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~%@+,;:=&?!$*()".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    Some(out)
}

/// http·https 주소를 기본 브라우저로(그 밖의 것은 무시)
pub fn open_url(url: &str) {
    if let Some(u) = safe_web_url(url) {
        open_address(u);
    }
}

/// 사람이 누른 대화 속 링크 — 메일 주소는 메일 앱으로, 나머지는 open_url
pub fn open_link(url: &str) {
    match safe_mail_url(url) {
        Some(u) => open_address(&u),
        None => open_url(url),
    }
}

/// npm 이 만든 껍데기(.cmd) 글 → (node 로 부르면 그 앞 인자 · 바로 부르는 exe 면 None, 껍데기 폴더에서부터의 진짜 파일). 다른 꼴이면 None
#[cfg(any(windows, test))]
fn npm_shim(text: &str) -> Option<(Option<Vec<&str>>, &str)> {
    let line = text.lines().rev().find(|l| l.trim_end().ends_with("%*"))?;
    let (head, tail) = line.split_once(r#""%dp0%\"#)?;
    let (file, rest) = tail.split_once('"')?;
    if rest.trim() != "%*" || file.contains(['%', '^']) {
        return None;
    }
    if head.trim().is_empty() {
        return file.to_ascii_lowercase().ends_with(".exe").then_some((None, file));
    }
    let flags: Vec<&str> = head.rsplit_once(r#""%_prog%""#)?.1.split_whitespace().collect();
    (text.contains(r#"SET "_prog=node""#) && flags.iter().all(|f| f.starts_with("--") && !f.contains(['%', '^', '"']))).then_some((Some(flags), file))
}

// ---------- 하나만 켜지게 ----------

/// 데이터 폴더의 잠금 파일(앱이 끝나면 OS 가 풂)
pub fn single_instance() -> Option<std::fs::File> {
    let dir = crate::config::data_dir();
    let _ = std::fs::create_dir_all(&dir);
    let f = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(dir.join("mypet.lock")).ok()?;
    f.try_lock().ok()?;
    Some(f)
}

/// 두 번째로 켜졌을 때 떠 있는 펫에게 한 줄 묻기 — 답(앞뒤 빈칸 뺌)을 돌려줌. 닿지 않으면 None, 답이 없으면 빈 글.
/// 첫 번째가 이 컴퓨터 안(127.0.0.1) 임의 포트에서 기다리고, 그 포트를 데이터 폴더 mypet.port 에 적어 둔다.
/// 말: "show"(펫을 보이고 대화창을 엶 → "ok") · "version"(→ "ok <판>", 0.2.0 은 답 없음) · "quit"(끝냄 → "ok").
pub fn ask_running(line: &str) -> Option<String> {
    use std::io::{Read, Write};
    let port = std::fs::read_to_string(crate::config::data_dir().join("mypet.port")).ok().and_then(|s| s.trim().parse::<u16>().ok())?;
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let mut s = std::net::TcpStream::connect_timeout(&addr, std::time::Duration::from_secs(2)).ok()?;
    s.write_all(format!("{line}\n").as_bytes()).ok()?;
    let _ = s.set_read_timeout(Some(std::time::Duration::from_millis(1500)));
    let mut buf = [0u8; 64];
    let n = s.read(&mut buf).unwrap_or(0);
    Some(String::from_utf8_lossy(&buf[..n]).trim().to_owned())
}

/// 떠 있는 펫을 보이게 했으면 true
pub fn ask_running_show() -> bool {
    ask_running("show").is_some_and(|r| r.starts_with("ok"))
}

/// 첫 번째: 두 번째 실행의 말을 기다리는 실(쉬는 동안 CPU 를 쓰지 않음 — accept 에서 잠)
pub fn listen_for_show(on_show: impl Fn() + Send + 'static, on_quit: impl Fn() + Send + 'static) {
    use std::io::{Read, Write};
    let listener = match std::net::TcpListener::bind(("127.0.0.1", 0)) {
        Ok(l) => l,
        Err(e) => {
            crate::config::log(format!("다시 보이기 창구를 열지 못했습니다: {e}"));
            return;
        }
    };
    let port = listener.local_addr().map(|a| a.port()).unwrap_or(0);
    let _ = std::fs::write(crate::config::data_dir().join("mypet.port"), port.to_string());
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut s = stream;
            let _ = s.set_read_timeout(Some(std::time::Duration::from_secs(2)));
            let mut buf = [0u8; 32];
            let Ok(n) = s.read(&mut buf) else { continue };
            // 낱말 하나만 온 것만(웹 페이지가 이 창구로 보내는 글은 늘 뒤에 주소가 붙음)
            let said = buf[..n].trim_ascii();
            if said == b"show" {
                let _ = s.write_all(b"ok\n");
                on_show();
            } else if said == b"version" {
                let _ = s.write_all(format!("ok {}\n", env!("CARGO_PKG_VERSION")).as_bytes());
            } else if said == b"quit" {
                let _ = s.write_all(b"ok\n");
                on_quit();
            }
        }
    });
}

/// a 가 b 보다 새 판인지("0.2.10" > "0.2.9")
pub fn newer(a: &str, b: &str) -> bool {
    let key = |s: &str| -> Vec<u64> { s.trim().split(|c: char| !c.is_ascii_digit()).filter(|x| !x.is_empty()).take(3).map(|x| x.parse().unwrap_or(0)).collect() };
    key(a) > key(b)
}

/// 셸 한 따옴표 안에 넣을 글(맥 .command 파일용)
#[cfg_attr(windows, allow(dead_code))]
pub fn sh_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// 윈도우에 들어 있는 프로그램의 온 경로. 이름만 적어 부르면 윈도우가 이 앱이 놓인 폴더(내려받기 폴더일 수 있음)나
/// 지금 폴더부터 찾아, 거기 있는 같은 이름의 다른 파일이 돌 수 있음
#[cfg_attr(not(windows), allow(dead_code))]
pub fn win_tool(name: &str) -> std::path::PathBuf {
    let sys = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into())).join("System32");
    if name == "powershell.exe" { sys.join("WindowsPowerShell").join("v1.0").join(name) } else { sys.join(name) }
}

/// 파워셸 작은따옴표 글. 파워셸은 둥근 따옴표(‘ ’ ‚ ‛)도 작은따옴표로 읽으므로 모두 두 번 적어 글 안에 머물게 함
#[cfg_attr(not(windows), allow(dead_code))]
pub fn ps_quote(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('\'');
    for c in s.chars() {
        if matches!(c, '\'' | '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}') {
            o.push(c);
        }
        o.push(c);
    }
    o.push('\'');
    o
}

#[cfg(test)]
mod tests {
    /// npm 껍데기에서 진짜 프로그램 찾기 — 모르는 꼴이면 껍데기 그대로 부르게 None
    #[test]
    fn npm_shim_target() {
        let head = "@ECHO off\r\nGOTO start\r\n:find_dp0\r\nSET dp0=%~dp0\r\nEXIT /b\r\n:start\r\nSETLOCAL\r\nCALL :find_dp0\r\n";
        let node = format!("{head}\r\nIF EXIST \"%dp0%\\node.exe\" (\r\n  SET \"_prog=%dp0%\\node.exe\"\r\n) ELSE (\r\n  SET \"_prog=node\"\r\n  SET PATHEXT=%PATHEXT:;.JS;=;%\r\n)\r\n\r\nendLocal & goto #_undefined_# 2>NUL || title %COMSPEC% & \"%_prog%\" FLAGS \"%dp0%\\node_modules\\@openai\\codex\\bin\\codex.js\" %*\r\n");
        let js = r"node_modules\@openai\codex\bin\codex.js";
        assert_eq!(super::npm_shim(&node.replace("FLAGS", "")), Some((Some(vec![]), js)));
        assert_eq!(super::npm_shim(&node.replace("FLAGS", "--no-warnings --enable-source-maps")), Some((Some(vec!["--no-warnings", "--enable-source-maps"]), js)));
        assert_eq!(super::npm_shim(&format!("{head}\"%dp0%\\node_modules\\a\\bin\\claude.exe\"   %*\r\n")), Some((None, r"node_modules\a\bin\claude.exe")));
        for odd in [node.replace("FLAGS", "& calc &"), node.replace("_prog=node\"", "_prog=sh\"").replace("FLAGS", ""), format!("{head}\"%dp0%\\a.js\" %*"), "@node \"%~dp0\\a.js\" %*".into(), "@whoami.exe\r\n".into(), String::new()] {
            assert_eq!(super::npm_shim(&odd), None, "{odd}");
        }
    }

    #[test]
    fn powershell_text_stays_text() {
        assert_eq!(super::ps_quote("회의 준비"), "'회의 준비'");
        assert_eq!(super::ps_quote("don't"), "'don''t'");
        for q in ['\'', '\u{2018}', '\u{2019}', '\u{201A}', '\u{201B}'] {
            let s = super::ps_quote(&format!("a{q}b{q}{q}"));
            // 처음·끝 따옴표를 뺀 안쪽에서 따옴표는 늘 짝수로 이어짐 = 글이 중간에 끝나지 않음
            let inner = &s[1..s.len() - 1];
            assert_eq!(inner, format!("a{q}{q}b{q}{q}{q}{q}"));
        }
    }

    /// 바깥 프로그램은 모두 온 경로로 부름(윈도우 것은 win_tool) — 이름만 적은 자리가 다시 생기면 걸림
    #[test]
    fn tools_by_full_path() {
        fn walk(d: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for e in std::fs::read_dir(d).unwrap().flatten() {
                if e.path().is_dir() {
                    walk(&e.path(), out);
                } else if e.path().extension().is_some_and(|x| x == "rs") {
                    out.push(e.path());
                }
            }
        }
        let mut files = Vec::new();
        walk(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut files);
        let mut bad = Vec::new();
        for f in files {
            let text = std::fs::read_to_string(&f).unwrap();
            let code = text.split("#[cfg(test)]\nmod tests").next().unwrap();
            for (i, l) in code.lines().enumerate().filter(|(_, l)| !l.trim_start().starts_with("//")) {
                let bare = l.split("Command::new(\"").skip(1).any(|r| !r.starts_with('/'));
                // 콘솔 창·지우기에 넘기는 명령 글 속 프로그램
                let inside = ["& powershell ", "& ping ", "|| ping ", " ping -n"].iter().any(|w| l.contains(w));
                if bare || inside {
                    bad.push(format!("{}:{}", f.display(), i + 1));
                }
            }
        }
        assert!(bad.is_empty(), "이름만 적어 부르는 자리: {bad:#?}");
        assert!(super::win_tool("powershell.exe").ends_with("System32/WindowsPowerShell/v1.0/powershell.exe") || cfg!(windows));
    }

    #[test]
    fn fullscreen_cover() {
        use super::covers_screen;
        use crate::geom::Rect;
        let mon = Rect::new(0.0, 0.0, 1920.0, 1080.0);
        assert!(covers_screen(&Rect::new(0.0, 0.0, 1920.0, 1080.0), &mon), "전체 화면");
        assert!(covers_screen(&Rect::new(-8.0, -8.0, 1936.0, 1096.0), &mon), "테두리가 밖으로 나간 전체 화면");
        assert!(!covers_screen(&Rect::new(-8.0, -8.0, 1936.0, 1048.0), &mon), "최대화(작업 표시줄은 보임)");
        assert!(!covers_screen(&Rect::new(0.0, 25.0, 1920.0, 1055.0), &mon), "맥 메뉴 막대 아래까지만");
        assert!(!covers_screen(&Rect::new(1920.0, 0.0, 1920.0, 1080.0), &mon), "다른 모니터");
    }

    /// 다시 보이기 창구: 정해진 낱말 하나에만 움직임
    #[test]
    fn running_door_takes_one_word() {
        use std::io::{Read, Write};
        let (tx, rx) = std::sync::mpsc::channel();
        let tx2 = tx.clone();
        super::listen_for_show(move || tx.send("show").unwrap(), move || tx2.send("quit").unwrap());
        let port: u16 = std::fs::read_to_string(crate::config::data_dir().join("mypet.port")).unwrap().trim().parse().unwrap();
        let say = |t: &str| {
            let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
            s.write_all(t.as_bytes()).unwrap();
            let _ = s.shutdown(std::net::Shutdown::Write);
            let mut out = String::new();
            let _ = s.read_to_string(&mut out);
            out
        };
        assert_eq!(say("quit / HTTP/1.1\r\nHost: x\r\n\r\n"), "");
        assert_eq!(say("show me\n"), "");
        assert!(rx.try_recv().is_err(), "주소가 붙은 글에는 움직이지 않음");
        assert_eq!(say("version\n").trim(), format!("ok {}", env!("CARGO_PKG_VERSION")));
        assert_eq!(say("show\n").trim(), "ok");
        assert_eq!(rx.recv_timeout(std::time::Duration::from_secs(2)), Ok("show"));
    }

    #[test]
    fn only_web_urls() {
        assert_eq!(super::safe_web_url(" https://code.claude.com/docs "), Some("https://code.claude.com/docs"));
        assert_eq!(super::safe_web_url("HTTP://a.b"), Some("HTTP://a.b"));
        assert_eq!(super::safe_web_url("file:///etc/passwd"), None);
        assert_eq!(super::safe_web_url("javascript:alert(1)"), None);
        assert_eq!(super::safe_web_url("https://a.b/\nx"), None);
    }

    #[test]
    fn mail_urls() {
        let m = super::safe_mail_url;
        assert_eq!(m("mailto:help@example.com").as_deref(), Some("mailto:help@example.com"));
        assert_eq!(m(" MailTo:a+b@example.com?subject=안녕&body=x%20y ").as_deref(), Some("mailto:a+b@example.com?subject=%EC%95%88%EB%85%95&body=x%20y"));
        assert_eq!(m("mailto:a@example.com?attach=C:\\x.txt&cc=b@example.com").as_deref(), Some("mailto:a@example.com?cc=b@example.com"), "파일 붙이기 칸은 뺌");
        assert_eq!(m("mailto:a@example.com\" /x \"").as_deref(), Some("mailto:a@example.com%22%20%2Fx%20%22"), "따옴표·빈칸이 그대로 나가지 않음");
        for no in ["mailto:", "mailto:?subject=x", "https://example.com/a@b", "file:///a@b", "한글@example.com"] {
            assert_eq!(m(no), None, "{no}");
        }
        assert_eq!(super::safe_web_url("mailto:a@example.com"), None, "웹 주소만 받는 자리는 그대로");
    }

    #[test]
    fn versions() {
        assert!(super::newer("0.2.1", "0.2.0"));
        assert!(super::newer("0.2.10", "0.2.9"));
        assert!(!super::newer("0.2.0", "0.2.0"));
        assert!(!super::newer("0.1.9", "0.2.0"));
    }

    #[test]
    fn quotes() {
        assert_eq!(super::sh_quote("/a b/c"), "'/a b/c'");
        assert_eq!(super::sh_quote("it's"), "'it'\\''s'");
    }

    /// 어떤 글을 감싸도 셸은 그 글 하나로만 읽음
    #[cfg(unix)]
    #[test]
    fn shell_reads_quoted_text_as_is() {
        let odd = ["'; touch /tmp/x; '", "$(id)", "`id`", "a\nb", "\\", "\\'", "''", "-n", "!!", "*", "~", "\u{2019}; id", ""];
        for a in odd {
            for b in odd {
                let t = format!("{a}{b}");
                let out = std::process::Command::new("/bin/sh").args(["-c", &format!("/usr/bin/printf '%s|' {} 끝", super::sh_quote(&t))]).output().unwrap();
                assert_eq!(String::from_utf8_lossy(&out.stdout), format!("{t}|끝|"));
            }
        }
    }
}

/// RGBA → PNG(아이콘 펫 그림)
#[cfg_attr(not(windows), allow(dead_code))]
pub fn encode_png(w: u32, h: u32, rgba: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    {
        let mut e = png::Encoder::new(&mut out, w, h);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        let mut wr = e.write_header().ok()?;
        wr.write_image_data(rgba).ok()?;
    }
    Some(out)
}

