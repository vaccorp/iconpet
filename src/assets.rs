//! 실행 파일 안에 넣은 그림(assets/ — build.rs 가 목록을 만듦)과 화면 두 장을 앱 안 주소로 내준다.
//! 맥은 `mypet://localhost/<경로>`, 윈도우는 `http://mypet.localhost/<경로>`(wry 가 이렇게 바꿈). 바깥 주소는 쓰지 않는다.

include!(concat!(env!("OUT_DIR"), "/assets.rs"));

use sha2::{Digest, Sha256};
use std::sync::OnceLock;

pub const PET_HTML: &str = include_str!("../ui/pet.html");
pub const APP_HTML: &str = include_str!("../ui/app.html");
pub const ASK_HTML: &str = include_str!("../ui/ask.html");

/// 화면 주소(페이지가 처음 여는 곳)
pub fn page_url(page: &str) -> String {
    if cfg!(windows) { format!("http://mypet.localhost/{page}") } else { format!("mypet://localhost/{page}") }
}

/// 앱 안 주소인가(페이지가 다른 곳으로 가지 않게)
pub fn is_own_url(url: &str) -> bool {
    let l = url.to_ascii_lowercase();
    ["mypet://localhost/", "http://mypet.localhost/", "https://mypet.localhost/"].iter().any(|p| l.starts_with(p))
}

/// 화면이 쓸 수 있는 것(Content-Security-Policy) — 우리 실행 파일 안의 스크립트만 돎. 화면에 흘러든 글이 태그가 되더라도
/// 바로 적힌 스크립트·on… 속성·javascript: 주소는 돌지 않고, 바깥 그림·바깥 주소도 부르지 못함.
/// {script} = 화면 파일에 바로 적힌 우리 스크립트의 지문, {connect} = 그 화면만 부르는 주소.
const CSP: &str = "default-src 'none'; script-src 'self'{script}; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; media-src 'self' data: blob:; font-src 'self' data:; connect-src 'self' data: blob:{connect}; worker-src blob:; child-src blob:; object-src 'none'; base-uri 'none'; form-action 'none'";
/// 펫 만들기 창이 더 쓰는 것: 3D 그림 풀기(wasm) · 이 컴퓨터에서 도는 앱 찾기(site/js/20-app.js) · 그 창 안의 <form>
const CSP_STUDIO_SCRIPT: &str = " 'wasm-unsafe-eval'";
const CSP_STUDIO_CONNECT: &str = " http://127.0.0.1:*";

/// 화면 파일(/pet.html …)에 붙일 정책. 화면이 아니면 None
pub fn csp(path: &str) -> Option<&'static str> {
    static ALL: OnceLock<[String; 4]> = OnceLock::new();
    let all = ALL.get_or_init(|| {
        let page = |html: &str| CSP.replace("{script}", &inline_hashes(html)).replace("{connect}", "");
        [page(PET_HTML), page(APP_HTML), page(ASK_HTML), CSP.replace("{script}", CSP_STUDIO_SCRIPT).replace("{connect}", CSP_STUDIO_CONNECT).replace("form-action 'none'", "form-action 'self'")]
    });
    let p = path.trim_start_matches('/').split(['?', '#']).next().unwrap_or("");
    let p = p.strip_prefix("assets/").unwrap_or(p); // get() 이 같은 화면을 이 이름으로도 줌
    let i = match p {
        "pet.html" => 0,
        "app.html" => 1,
        "ask.html" => 2,
        "studio" => 3,
        _ if p.starts_with("studio/") && (p.ends_with('/') || p.ends_with(".html")) => 3,
        _ => return None,
    };
    Some(&all[i])
}

/// 화면 파일에 바로 적힌 <script> 의 지문(" 'sha256-…'"). 웹뷰는 줄 끝을 LF 로 읽고 재므로 같게 맞춤
fn inline_hashes(html: &str) -> String {
    html.split("<script>")
        .skip(1)
        .filter_map(|r| r.split("</script>").next())
        .map(|code| format!(" 'sha256-{}'", crate::voice::base64(&Sha256::digest(code.replace("\r\n", "\n").as_bytes()))))
        .collect()
}

/// 경로("/characters/rooki/face.png") → (내용, 종류). 없으면 None
pub fn get(path: &str) -> Option<(&'static [u8], &'static str)> {
    let p = path.trim_start_matches('/');
    let p = p.split(['?', '#']).next().unwrap_or("");
    match p {
        "pet.html" => return Some((PET_HTML.as_bytes(), "text/html; charset=utf-8")),
        "app.html" => return Some((APP_HTML.as_bytes(), "text/html; charset=utf-8")),
        "ask.html" => return Some((ASK_HTML.as_bytes(), "text/html; charset=utf-8")),
        // 화면 글자 언어(번역 함수 + 지금 말의 문구 모음 — lang.rs ui_js). 앱 안 공방은 ../i18n.js 로 같은 것을
        "i18n.js" => return Some((crate::lang::ui_js(), "text/javascript; charset=utf-8")),
        _ => {}
    }
    // 펫 만들기 창이 참고 펫 그림을 "../assets/characters/…" 로 찾음(공방 REF_BASE) — 앱 안에선 실행 파일의 같은 그림
    let p = p.strip_prefix("assets/").unwrap_or(p);
    let p = if p == "studio" || p == "studio/" { "studio/index.html" } else { p };
    let data = FILES.iter().find(|(name, _)| *name == p)?.1;
    let mime = match p.rsplit('.').next().unwrap_or("") {
        "png" => "image/png",
        "webm" => "video/webm",
        "json" => "application/json",
        "webp" => "image/webp",
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "svg" => "image/svg+xml",
        "glb" => "model/gltf-binary",
        _ => "application/octet-stream",
    };
    Some((data, mime))
}

/// 캐릭터마다 있는 움직이는 그림 이름(move-<이름>.<png|webm>) — 페이지에 알려 줌
pub fn moves(character: &str) -> Vec<String> {
    let pre = format!("characters/{character}/move-");
    FILES.iter().filter_map(|(name, _)| name.strip_prefix(&pre)).filter_map(|rest| rest.split('.').next()).map(str::to_owned).collect()
}

/// PNG → RGBA(트레이·창 아이콘)
pub fn rgba(path: &str) -> Option<(Vec<u8>, u32, u32)> {
    let (bytes, _) = get(path)?;
    let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
    dec.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = dec.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    buf.truncate(info.buffer_size());
    let px = match info.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::Rgb => buf.chunks(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
        png::ColorType::GrayscaleAlpha => buf.chunks(2).flat_map(|c| [c[0], c[0], c[0], c[1]]).collect(),
        png::ColorType::Grayscale => buf.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        _ => return None,
    };
    Some((px, info.width, info.height))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_character_has_its_art() {
        for (c, _) in crate::config::CHARACTERS {
            for f in ["face", "still-idle", "still-look", "still-think", "still-work", "still-hello", "still-cheer", "still-sad", "still-sleep"] {
                assert!(get(&format!("/characters/{c}/{f}.png")).is_some(), "{c} {f}");
            }
            let m = moves(c);
            for f in ["idle", "think", "work", "hello", "cheer", "sleep", "walk", "climb", "cling", "turn"] {
                assert!(m.iter().any(|x| x == f), "{c} 움직임 {f}");
            }
            for n in [32, 44, 64] {
                let (px, w, h) = rgba(&format!("characters/{c}/icon-{n}.png")).expect("아이콘");
                assert_eq!((w, h, px.len()), (n, n, (n * n * 4) as usize));
            }
        }
        // 움직이는 그림은 운영체제마다 한 가지만
        let webm = FILES.iter().any(|(n, _)| n.ends_with(".webm"));
        assert_eq!(webm, cfg!(windows));
    }

    /// 화면마다 정책이 붙고, 바로 적힌 스크립트는 우리 것(지문이 맞는 것)만 돎
    #[test]
    fn every_page_has_policy() {
        for (page, html) in [("/pet.html", PET_HTML), ("/app.html", APP_HTML), ("/ask.html?x=1", ASK_HTML)] {
            let p = csp(page).expect(page);
            assert_eq!(html.matches("<script").count(), 2, "{page}: i18n.js 와 바로 적힌 것 하나");
            assert_eq!(html.matches("<script>").count(), 1, "{page}");
            assert_eq!(p.matches("'sha256-").count(), 1, "{page}");
            assert_eq!(inline_hashes(html), inline_hashes(&html.replace("\r\n", "\n").replace('\n', "\r\n")), "{page}: 줄 끝이 달라도 같은 지문");
        }
        let studio = csp("/studio/index.html").unwrap();
        assert_eq!((csp("/studio"), csp("/studio/")), (Some(studio), Some(studio)));
        let html = std::str::from_utf8(get("/studio/index.html").unwrap().0).unwrap();
        assert_eq!(html.matches("<script").count(), html.matches("<script src=\"").count(), "펫 만들기 창에는 바로 적힌 스크립트가 없음");
        for p in ["/pet.html", "/app.html", "/ask.html", "/studio/"] {
            let p = csp(p).unwrap();
            let script = p.split(';').find(|d| d.trim().starts_with("script-src")).unwrap();
            assert!(p.starts_with("default-src 'none'") && !p.contains('{'), "{p}");
            assert!(!script.contains("unsafe-inline") && !script.contains("'unsafe-eval'") && !script.contains("http"), "{script}");
        }
        // 앱이 내주는 화면(html)은 어느 이름으로 불러도 정책이 붙음
        for (name, _) in FILES.iter().filter(|(n, _)| n.ends_with(".html")) {
            for p in [format!("/{name}"), format!("/assets/{name}")] {
                assert!(get(&p).is_some() && csp(&p).is_some(), "{p}");
            }
        }
        assert!(csp("/i18n.js").is_none() && csp("/characters/rooki/face.png").is_none() && csp("/studio/js/00-base.js").is_none());
    }

    /// 화면에 on… 속성·javascript: 주소를 바로 적지 않음(적으면 정책이 막아 조용히 안 돎)
    #[test]
    fn no_inline_handlers() {
        let studio = std::str::from_utf8(get("/studio/index.html").unwrap().0).unwrap();
        for (page, html) in [("pet", PET_HTML), ("app", APP_HTML), ("ask", ASK_HTML), ("studio", studio)] {
            let body = html.split("<script>").next().unwrap();
            assert!(!body.contains("javascript:"), "{page}");
            for w in body.split_whitespace() {
                assert!(!(w.starts_with("on") && w.contains("=\"")), "{page}: {w}");
            }
        }
    }

    #[test]
    fn pages_and_urls() {
        assert!(get("/pet.html").is_some() && get("app.html?x=1").is_some());
        assert!(get("/../Cargo.toml").is_none());
        assert!(is_own_url(&page_url("pet.html")));
        assert!(!is_own_url("https://example.com/"));
        assert!(!is_own_url("mypet://evil.com/"));
    }
}
