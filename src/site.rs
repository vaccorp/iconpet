//! 웹사이트 바로가기(아이콘 펫이 여는 것이 웹 주소일 때).
//! · 주소 다듬기(https:// 붙이기)·이름(사이트 이름)·바로가기 파일(.url·.webloc)에서 주소 뽑기
//! · 사이트 아이콘(파비콘): 그 사이트에서만 받음(다른 회사 서비스에 주소를 보내지 않음). 운영체제에 든 curl 로, 받은 것은 96×96 PNG 로 줄여 보관.
//!   못 받으면 기본 지구 그림.
use std::path::PathBuf;
use std::process::Command;

const SIZE: u32 = 96;

/// 사람이 적은 주소를 열 수 있는 꼴로(앞에 https:// 가 없으면 붙임). 웹 주소가 아니면 None
pub fn normalize(input: &str) -> Option<String> {
    let t = input.trim().trim_matches(|c| c == '<' || c == '>' || c == '"');
    if t.is_empty() || t.len() > 2000 {
        return None;
    }
    let lower = t.to_ascii_lowercase();
    let u = if lower.starts_with("http://") || lower.starts_with("https://") {
        t.to_owned()
    } else if t.contains("://") || t.contains(' ') {
        return None;
    } else {
        format!("https://{t}")
    };
    crate::platform::safe_web_url(&u)?;
    let h = host(&u)?;
    // 점이 있는 이름이거나 localhost·숫자 주소
    (h.contains('.') || h == "localhost").then_some(u)
}

/// 주소의 사이트 이름 부분(포트·계정 빼고, 작은 글자)
pub fn host(url: &str) -> Option<String> {
    let rest = url.split_once("://")?.1;
    let auth = rest.split(['/', '?', '#']).next()?;
    let h = auth.rsplit('@').next()?.split(':').next()?.trim().to_ascii_lowercase();
    (!h.is_empty() && h.chars().all(|c| c.is_alphanumeric() || c == '.' || c == '-')).then_some(h)
}

/// 펫 이름으로 쓸 짧은 이름: www. 를 떼고 첫 마디(naver.com → naver)
pub fn name(url: &str) -> String {
    let h = host(url).unwrap_or_default();
    let h = h.strip_prefix("www.").unwrap_or(&h);
    let first = h.split('.').next().unwrap_or(h);
    let n = if first.chars().all(|c| c.is_ascii_digit()) { h } else { first };
    n.chars().take(20).collect()
}

/// 바로가기 파일(윈도우 .url · 맥 .webloc) 안의 주소
pub fn from_shortcut(bytes: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(&bytes[..bytes.len().min(64 * 1024)]);
    for line in text.lines() {
        let l = line.trim();
        if l.len() > 4 && l.is_char_boundary(4) && l[..4].eq_ignore_ascii_case("url=") {
            return normalize(&l[4..]);
        }
    }
    let a = text.find("<string>")? + 8;
    let b = text[a..].find("</string>")? + a;
    normalize(&text[a..b].replace("&amp;", "&"))
}

fn origin(url: &str) -> Option<String> {
    let (scheme, rest) = url.split_once("://")?;
    let auth = rest.split(['/', '?', '#']).next()?;
    Some(format!("{}://{}", scheme.to_ascii_lowercase(), auth.rsplit('@').next()?))
}

fn cache_file(url: &str) -> Option<PathBuf> {
    let o = origin(url)?.to_ascii_lowercase();
    let mut h: u64 = 0xcbf29ce484222325;
    for b in o.bytes() {
        h = (h ^ b as u64).wrapping_mul(0x100000001b3);
    }
    Some(crate::config::data_dir().join("site-icons").join(format!("{h:016x}.png")))
}

/// 전에 받아 둔 사이트 아이콘(96×96 PNG)
pub fn cached(url: &str) -> Option<Vec<u8>> {
    std::fs::read(cache_file(url)?).ok().filter(|b| b.len() > 8)
}

fn curl(url: &str, secs: &str, max: &str) -> Option<Vec<u8>> {
    let mut c = Command::new(crate::update::curl());
    c.args(["-sL", "--max-time", secs, "--max-filesize", max, "--max-redirs", "5", "--proto", "=http,https", "--proto-redir", "=http,https"]);
    c.args(["-A", "Mozilla/5.0 (compatible; iconpet)", "--", url]);
    crate::platform::prepare_child(&mut c);
    let out = c.output().ok()?;
    (out.status.success() && !out.stdout.is_empty()).then_some(out.stdout)
}

/// 사이트 아이콘을 그 사이트에서 받아 96×96 PNG 로 보관(몇 초 걸릴 수 있음 — 다른 실에서 부름). 못 받으면 None
pub fn fetch(url: &str) -> Option<Vec<u8>> {
    let org = origin(url)?;
    let mut tries: Vec<String> = Vec::new();
    if let Some(html) = curl(&org, "5", "1500000") {
        tries.extend(icon_links(&String::from_utf8_lossy(&html[..html.len().min(400_000)]), &org));
    }
    tries.truncate(2);
    tries.push(format!("{org}/favicon.ico"));
    tries.dedup();
    for u in &tries {
        let Some(bytes) = curl(u, "4", "2000000") else { continue };
        let Some((px, w, h)) = image(&bytes) else { continue };
        let Ok(png) = crate::pack::encode(SIZE, SIZE, &resize(&px, w, h, SIZE)) else { continue };
        if let Some(f) = cache_file(url) {
            if let Some(d) = f.parent() {
                let _ = crate::config::make_dir(d);
            }
            crate::config::write_atomic(&f, &png);
        }
        return Some(png);
    }
    None
}

/// 페이지 머리의 아이콘 주소들 — 좋은 것 먼저(96 넘는 것 가운데 가장 작은 것 → 그보다 작은 것은 큰 것부터). SVG 는 못 읽어 뺌
fn icon_links(html: &str, org: &str) -> Vec<String> {
    let lower = html.to_ascii_lowercase();
    if lower.len() != html.len() {
        return Vec::new();
    }
    let mut found: Vec<(u32, String)> = Vec::new();
    let mut at = 0;
    while let Some(i) = lower[at..].find("<link") {
        let a = at + i;
        let Some(e) = lower[a..].find('>') else { break };
        let (tag, tag_l) = (&html[a..a + e], &lower[a..a + e]);
        at = a + e;
        let rel = attr(tag, tag_l, "rel").unwrap_or_default().to_ascii_lowercase();
        if !rel.split_whitespace().any(|r| r == "icon" || r == "apple-touch-icon" || r == "apple-touch-icon-precomposed") {
            continue;
        }
        let Some(href) = attr(tag, tag_l, "href") else { continue };
        let href = href.trim().replace("&amp;", "&");
        if href.is_empty() || href.starts_with("data:") || href.to_ascii_lowercase().split(['?', '#']).next().is_some_and(|p| p.ends_with(".svg")) {
            continue;
        }
        let abs = if href.starts_with("//") {
            format!("{}:{href}", org.split(':').next().unwrap_or("https"))
        } else if href.contains("://") {
            href
        } else if let Some(p) = href.strip_prefix('/') {
            format!("{org}/{p}")
        } else {
            format!("{org}/{href}")
        };
        if crate::platform::safe_web_url(&abs).is_none() {
            continue;
        }
        let size = attr(tag, tag_l, "sizes").and_then(|s| s.to_ascii_lowercase().split('x').next().and_then(|n| n.trim().parse::<u32>().ok())).unwrap_or(0);
        let score = if rel.contains("apple-touch-icon") { size.max(180) } else { size.max(16) };
        found.push((score, abs));
    }
    found.sort_by_key(|(s, _)| if *s >= SIZE { (0, *s) } else { (1, u32::MAX - *s) });
    found.into_iter().map(|(_, u)| u).collect()
}

fn attr(tag: &str, tag_l: &str, name: &str) -> Option<String> {
    let mut at = 0;
    while let Some(i) = tag_l[at..].find(name) {
        let a = at + i;
        at = a + name.len();
        let before_ok = a == 0 || tag_l.as_bytes()[a - 1].is_ascii_whitespace();
        let rest = tag[at..].trim_start();
        if !before_ok || !rest.starts_with('=') {
            continue;
        }
        let v = rest[1..].trim_start();
        return Some(match v.chars().next()? {
            q @ ('"' | '\'') => v[1..].split(q).next()?.to_owned(),
            _ => v.split(|c: char| c.is_whitespace() || c == '>').next()?.to_owned(),
        });
    }
    None
}

/// 받은 그림(PNG 또는 ICO)을 RGBA 로
fn image(b: &[u8]) -> Option<(Vec<u8>, u32, u32)> {
    if b.starts_with(&[0x89, b'P', b'N', b'G']) {
        return crate::pack::decode(b).ok().filter(|(_, w, h)| *w > 0 && *h > 0 && *w <= 2048 && *h <= 2048);
    }
    ico(b)
}

/// ICO: 가장 큰 칸(PNG 가 들었거나 24·32비트 BMP)
fn ico(b: &[u8]) -> Option<(Vec<u8>, u32, u32)> {
    let u16at = |o: usize| b.get(o..o + 2).map(|s| u16::from_le_bytes([s[0], s[1]]) as usize);
    let u32at = |o: usize| b.get(o..o + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]) as usize);
    if u16at(0)? != 0 || u16at(2)? != 1 {
        return None;
    }
    let n = u16at(4)?.min(64);
    let mut entries: Vec<(usize, usize, usize, usize)> = (0..n)
        .filter_map(|i| {
            let e = 6 + i * 16;
            let w = *b.get(e)? as usize;
            Some((if w == 0 { 256 } else { w }, u16at(e + 6)?, u32at(e + 8)?, u32at(e + 12)?))
        })
        .collect();
    entries.sort_by_key(|(w, bpp, _, _)| std::cmp::Reverse((*w, *bpp)));
    for (_, _, len, off) in entries {
        let Some(d) = off.checked_add(len).and_then(|end| b.get(off..end)) else { continue };
        if d.starts_with(&[0x89, b'P', b'N', b'G']) {
            if let Ok(r) = crate::pack::decode(d) {
                return Some(r);
            }
            continue;
        }
        if let Some(r) = ico_bmp(d) {
            return Some(r);
        }
    }
    None
}

fn ico_bmp(d: &[u8]) -> Option<(Vec<u8>, u32, u32)> {
    let u32at = |o: usize| d.get(o..o + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]) as usize);
    let head = u32at(0)?;
    let (w, h2) = (u32at(4)?, u32at(8)?);
    let bpp = u16::from_le_bytes([*d.get(14)?, *d.get(15)?]) as usize;
    if !(40..=124).contains(&head) || u32at(16)? != 0 || !(bpp == 32 || bpp == 24) || w == 0 || w > 256 || h2 < 2 || h2 > 512 {
        return None;
    }
    let h = h2 / 2;
    let row = (w * bpp / 8).div_ceil(4) * 4;
    let mask_row = w.div_ceil(32) * 4;
    let xor = d.get(head..head + row * h)?;
    let and = d.get(head + row * h..head + row * h + mask_row * h);
    let mut px = vec![0u8; w * h * 4];
    let mut any_alpha = false;
    for y in 0..h {
        let src = &xor[(h - 1 - y) * row..];
        for x in 0..w {
            let s = &src[x * bpp / 8..];
            let o = (y * w + x) * 4;
            px[o] = s[2];
            px[o + 1] = s[1];
            px[o + 2] = s[0];
            px[o + 3] = if bpp == 32 { s[3] } else { 255 };
            any_alpha |= bpp == 32 && s[3] != 0;
        }
    }
    if !any_alpha {
        // 투명도가 없는 꼴: 가림 판(AND)으로
        for y in 0..h {
            for x in 0..w {
                let hidden = and.is_some_and(|m| m[(h - 1 - y) * mask_row + x / 8] & (0x80 >> (x % 8)) != 0);
                px[(y * w + x) * 4 + 3] = if hidden { 0 } else { 255 };
            }
        }
    }
    Some((px, w as u32, h as u32))
}

/// 네모 n×n 으로(비율은 지키고 가운데에) — 칸마다 원본을 고르게 섞음(투명도 곱해서)
fn resize(px: &[u8], w: u32, h: u32, n: u32) -> Vec<u8> {
    let k = (n as f64 / w as f64).min(n as f64 / h as f64);
    let (dw, dh) = (((w as f64 * k).round() as u32).clamp(1, n), ((h as f64 * k).round() as u32).clamp(1, n));
    let (ox, oy) = ((n - dw) / 2, (n - dh) / 2);
    let mut out = vec![0u8; (n * n * 4) as usize];
    const S: u32 = 3;
    for y in 0..dh {
        for x in 0..dw {
            let (mut r, mut g, mut b, mut a) = (0f64, 0f64, 0f64, 0f64);
            for sy in 0..S {
                for sx in 0..S {
                    let fx = (((x as f64 + (sx as f64 + 0.5) / S as f64) / k) as u32).min(w - 1);
                    let fy = (((y as f64 + (sy as f64 + 0.5) / S as f64) / k) as u32).min(h - 1);
                    let p = &px[((fy * w + fx) * 4) as usize..][..4];
                    let pa = p[3] as f64;
                    r += p[0] as f64 * pa;
                    g += p[1] as f64 * pa;
                    b += p[2] as f64 * pa;
                    a += pa;
                }
            }
            let o = (((y + oy) * n + x + ox) * 4) as usize;
            if a > 0.0 {
                out[o] = (r / a).round() as u8;
                out[o + 1] = (g / a).round() as u8;
                out[o + 2] = (b / a).round() as u8;
                out[o + 3] = (a / (S * S) as f64).round() as u8;
            }
        }
    }
    out
}

/// 기본 지구 그림(사이트 아이콘을 못 받았을 때) — 96×96 PNG
pub fn globe() -> Vec<u8> {
    let n = SIZE * 2;
    let (c, r) = (n as f64 / 2.0, n as f64 * 0.44);
    let mut px = vec![0u8; (n * n * 4) as usize];
    let line = 5.0;
    for y in 0..n {
        for x in 0..n {
            let (dx, dy) = (x as f64 + 0.5 - c, y as f64 + 0.5 - c);
            let d = (dx * dx + dy * dy).sqrt();
            if d > r {
                continue;
            }
            // 테두리·적도·가운데 날줄·굽은 날줄·씨줄 둘
            let lat = |f: f64| (dy - r * f).abs() < line / 2.0;
            let mer = |f: f64| (((dx / f).powi(2) + dy * dy).sqrt() - r).abs() < line;
            let on = d > r - line || lat(0.0) || dx.abs() < line / 2.0 || mer(0.5) || lat(0.5) || lat(-0.5);
            let col: [u8; 4] = if on { [235, 244, 255, 255] } else { [59, 130, 246, 255] };
            px[((y * n + x) * 4) as usize..][..4].copy_from_slice(&col);
        }
    }
    crate::pack::encode(SIZE, SIZE, &resize(&px, n, n, SIZE)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 뒤죽박죽 글에도 멈추지 않음
    #[test]
    fn odd_text() {
        crate::oddtext::each(|s| {
            normalize(s);
            name(s);
            from_shortcut(s.as_bytes());
            icon_links(s, "https://a.b");
            icon_links(&format!("<link rel=\"icon\" sizes=\"{s}\" href=\"{s}\">"), s);
            let b = s.as_bytes();
            image(b);
            // 머리는 맞고 나머지가 뒤죽박죽인 ICO
            image(&[&[0, 0, 1, 0, 2, 0][..], b, &[22, 0, 0, 0], b].concat());
            image(&[&[0, 0, 1, 0, 1, 0, 3, 3, 0, 0, 1, 0, 32, 0, 60, 0, 0, 0, 22, 0, 0, 0, 40, 0, 0, 0, 3, 0, 0, 0, 6, 0, 0, 0, 1, 0, 32, 0, 0, 0, 0, 0][..], b].concat());
        });
    }

    #[test]
    fn normalize_and_names() {
        assert_eq!(normalize("naver.com").as_deref(), Some("https://naver.com"));
        assert_eq!(normalize("  https://www.Google.com/search?q=a ").as_deref(), Some("https://www.Google.com/search?q=a"));
        assert_eq!(normalize("http://localhost:3000/x").as_deref(), Some("http://localhost:3000/x"));
        assert!(normalize("file:///etc/passwd").is_none());
        assert!(normalize("javascript:alert(1)").is_none());
        assert!(normalize("그냥 글").is_none());
        assert!(normalize("").is_none());
        assert_eq!(name("https://www.naver.com/"), "naver");
        assert_eq!(name("https://mail.google.com/mail"), "mail");
        assert_eq!(name("http://192.0.2.10:8080"), "192.0.2.10");
        assert_eq!(host("https://user@Example.com:8443/a").as_deref(), Some("example.com"));
    }

    #[test]
    fn shortcut_files() {
        assert_eq!(from_shortcut(b"[InternetShortcut]\r\nURL=https://example.com/a?b=1\r\nIconIndex=0\r\n").as_deref(), Some("https://example.com/a?b=1"));
        let webloc = br#"<?xml version="1.0"?><plist version="1.0"><dict><key>URL</key><string>https://example.com/?a=1&amp;b=2</string></dict></plist>"#;
        assert_eq!(from_shortcut(webloc).as_deref(), Some("https://example.com/?a=1&b=2"));
        assert!(from_shortcut(b"hello").is_none());
    }

    #[test]
    fn finds_icon_links() {
        let html = r#"<html><head><LINK REL="shortcut icon" href="/favicon.ico"><link rel="icon" type="image/png" sizes="32x32" href="img/f32.png">
            <link rel='apple-touch-icon' href='//cdn.example.com/touch.png'><link rel="icon" href="/logo.svg"><link rel="stylesheet" href="/a.css"></head>"#;
        let l = icon_links(html, "https://example.com");
        assert_eq!(l, vec!["https://cdn.example.com/touch.png", "https://example.com/img/f32.png", "https://example.com/favicon.ico"]);
    }

    /// 진짜 사이트에서 받아 보기(망이 필요해 평소엔 안 돎): MYPET_SITE_OUT=폴더 cargo test fetch_real -- --ignored
    #[test]
    #[ignore]
    fn fetch_real() {
        let out = std::env::var("MYPET_SITE_OUT").expect("MYPET_SITE_OUT");
        std::fs::write(format!("{out}/globe.png"), globe()).unwrap();
        for u in ["https://www.naver.com", "https://www.google.com/search?q=a", "https://github.com", "https://www.daum.net", "https://www.youtube.com"] {
            let got = fetch(u);
            println!("{u}: {:?}", got.as_ref().map(Vec::len));
            if let Some(png) = got {
                std::fs::write(format!("{out}/{}.png", name(u)), png).unwrap();
            }
        }
    }

    #[test]
    fn reads_ico_and_draws_globe() {
        // 2×2 32비트 BMP 한 칸짜리 ICO: 아래 줄부터(BGRA)
        let mut d = vec![0u8; 40];
        d[0] = 40;
        d[4] = 2;
        d[8] = 4;
        d[12] = 1;
        d[14] = 32;
        d.extend([0, 0, 255, 255, 0, 255, 0, 255]); // 아래 줄: 빨강, 초록
        d.extend([255, 255, 255, 255, 255, 0, 0, 128]); // 위 줄: 흰, 파랑(반투명)
        d.extend([0u8; 8]); // 가림 판
        let mut ico_file = vec![0, 0, 1, 0, 1, 0, 2, 2, 0, 0, 1, 0, 32, 0];
        ico_file.extend((d.len() as u32).to_le_bytes());
        ico_file.extend(22u32.to_le_bytes());
        ico_file.extend(&d);
        let (px, w, h) = image(&ico_file).expect("ICO");
        assert_eq!((w, h), (2, 2));
        assert_eq!(&px[0..4], &[255, 255, 255, 255]);
        assert_eq!(&px[4..8], &[0, 0, 255, 128]);
        assert_eq!(&px[8..12], &[255, 0, 0, 255]);
        let big = resize(&px, w, h, 96);
        assert_eq!(big.len(), 96 * 96 * 4);
        assert_eq!(&big[0..4], &[255, 255, 255, 255]);
        let g = globe();
        let (gp, gw, gh) = crate::pack::decode(&g).unwrap();
        assert_eq!((gw, gh), (96, 96));
        assert_eq!(gp[3], 0, "모서리는 투명");
        assert_eq!(gp[((48 * 96 + 30) * 4 + 3) as usize], 255, "안쪽은 그려짐");
    }
}
