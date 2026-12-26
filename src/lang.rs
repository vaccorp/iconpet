//! 앱 언어 — 운영체제 언어 따라가기 — 화면 글자·듣기·말하기가 모두 같은 말로.
//!
//! · 설정 `lang` 이 비었으면(처음 깔았거나 고른 적 없음) 운영체제 선호 언어를 차례대로 보고 앱이 가진 말 중 처음 맞는 것,
//!   없으면 영어. 사람이 고른 말이 있으면 그것(업데이트해도 그대로).
//! · 지금 이 값을 쓰는 곳: 말로 부르기(듣기 말), 대답 소리(새 목소리 모델의 말 꼬리표 · 컴퓨터 목소리의 말), 화면 글자.
//! · 화면 글자: 앱 언어가 한국어면 한국어, 그 밖은 영어(ui()).
//!   문구 모음은 한 곳 — ui/i18n.json { "앱이 정한 한국어 원문": "English" }. 화면(app.html·pet.html·공방)은
//!   앱이 내주는 i18n.js(ui/i18n.js + 사전)의 tl("원문", {자리}) 로, Rust 는 lang::t("원문")·lang::tf("원문", &[자리]) 로 꺼냄.
//!   자리표시는 {이름} — 한국어 조사만 담는 자리는 {j_…}(영어엔 없어도 됨).

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// 앱이 듣고 말할 수 있는 말: (코드, 그 말로 쓴 이름, 한국어 이름)
/// 듣기 모델(Cohere Transcribe 2 nano)이 아는 14개. 새 목소리 모델(Supertonic 3)은 중국어만 없음 → 그땐 컴퓨터 목소리
pub const LANGS: [(&str, &str, &str); 14] = [
    ("ko", "한국어", "한국어"),
    ("en", "English", "영어"),
    ("ja", "日本語", "일본어"),
    ("zh", "中文", "중국어"),
    ("es", "Español", "스페인어"),
    ("fr", "Français", "프랑스어"),
    ("de", "Deutsch", "독일어"),
    ("it", "Italiano", "이탈리아어"),
    ("pt", "Português", "포르투갈어"),
    ("nl", "Nederlands", "네덜란드어"),
    ("pl", "Polski", "폴란드어"),
    ("el", "Ελληνικά", "그리스어"),
    ("vi", "Tiếng Việt", "베트남어"),
    ("ar", "العربية", "아랍어"),
];

/// 새 목소리 모델(Supertonic 3, 31개 말)이 읽는 말 — 위 목록 가운데
const TTS_LANGS: [&str; 13] = ["ko", "en", "ja", "es", "fr", "de", "it", "pt", "nl", "pl", "el", "vi", "ar"];

/// 화면 글자 자료가 있는 말 — 한국어 원문 + 영어(그 밖의 말은 영어로 보임)
pub const UI_LANGS: [&str; 2] = ["ko", "en"];

/// 문구 모음(한국어 원문 → 영어) — 한 곳
const DICT_SRC: &str = include_str!("../ui/i18n.json");
/// 화면이 불러오는 번역 함수(tl·tlDom). `/*I18N*/` 자리에 앱이 언어와 사전을 채워 내줌(ui_js)
const UI_JS: &str = include_str!("../ui/i18n.js");

pub fn codes() -> Vec<&'static str> {
    LANGS.iter().map(|l| l.0).collect()
}

/// 운영체제 언어 이름("ko-KR", "en_US", "zh-Hant-TW", "pt-BR") → 앞 말 코드("ko", "en", "zh", "pt")
pub fn base(tag: &str) -> String {
    tag.trim().split(['-', '_', '.', '@']).next().unwrap_or("").to_ascii_lowercase()
}

/// 쓸 말 고르기 — 사람이 고른 것(가진 말이면) → 운영체제 선호 언어 차례대로 가진 것 → 영어 → 가진 것 첫째
/// choice: 설정 값("" 또는 "auto" = 운영체제 따라가기) · os: 운영체제 선호 언어(앞이 먼저) · have: 앱이 가진 말
pub fn pick(choice: &str, os: &[String], have: &[&str]) -> String {
    let c = base(choice);
    if !c.is_empty() && c != "auto" && have.contains(&c.as_str()) {
        return c;
    }
    for t in os {
        let b = base(t);
        if have.contains(&b.as_str()) {
            return b;
        }
    }
    if have.contains(&"en") {
        return "en".into();
    }
    have.first().map_or_else(|| "en".into(), |s| (*s).to_owned())
}

/// 운영체제 선호 언어(한 번 읽고 둠)
pub fn os() -> &'static [String] {
    static OS: OnceLock<Vec<String>> = OnceLock::new();
    OS.get_or_init(|| {
        let l = crate::platform::os_langs();
        crate::config::log(format!("운영체제 언어: {}", if l.is_empty() { "(못 읽음)".to_owned() } else { l.join(", ") }));
        l
    })
}

static CHOICE: Mutex<String> = Mutex::new(String::new());

/// 설정의 `lang`(사람이 고른 말, 빈 값 = 운영체제 따라가기)을 알려 둠 — 켤 때·바꿀 때
pub fn set_choice(c: &str) {
    *CHOICE.lock().unwrap_or_else(|e| e.into_inner()) = c.trim().to_owned();
}

/// 듣기·말하기에 쓸 말(지금)
pub fn voice() -> String {
    let c = CHOICE.lock().unwrap_or_else(|e| e.into_inner()).clone();
    pick(&c, os(), &codes())
}

/// 화면 글자 말 — 앱 언어(voice)가 한국어면 "ko", 그 밖(영어·일본어·앱에 없는 말 …)은 "en"
pub fn ui() -> &'static str {
    if cfg!(test) {
        return "ko"; // 시험은 운영체제 언어와 무관하게 한국어 원문으로(시험 글자 비교가 컴퓨터마다 달라지지 않게)
    }
    ui_of(&voice())
}

fn ui_of(code: &str) -> &'static str {
    if code == "ko" { "ko" } else { "en" }
}

fn dict() -> &'static HashMap<String, String> {
    static D: OnceLock<HashMap<String, String>> = OnceLock::new();
    D.get_or_init(|| match serde_json::from_str(DICT_SRC) {
        Ok(d) => d,
        Err(e) => {
            crate::config::log(format!("문구 모음(ui/i18n.json)을 읽지 못했습니다 — 한국어로 보입니다: {e}"));
            HashMap::new()
        }
    })
}

/// 앱이 정해 둔 한국어 문구 → 지금 화면 말(영어면 문구 모음의 영어, 없으면 원문 그대로)
pub fn t(ko: &'static str) -> &'static str {
    t_in(ui(), ko)
}

fn t_in(ui: &str, ko: &'static str) -> &'static str {
    // 같은 한국어가 곳에 따라 영어가 다르면 키 앞에 "문맥::"(한국어 화면엔 :: 뒤만) — i18n.js tl 과 같음
    let bare = ko.split_once("::").map_or(ko, |(_, r)| r);
    if ui == "ko" {
        return bare;
    }
    dict().get(ko).map_or(bare, String::as_str)
}

/// t + 자리 채우기: tf("{name} 펫을 지웠어요", &[("name", &name)]). 영어에 없는 자리({j_…} 조사)는 그냥 버려짐
pub fn tf(ko: &'static str, args: &[(&str, &dyn std::fmt::Display)]) -> String {
    fill(t(ko), args)
}

fn fill(s: &str, args: &[(&str, &dyn std::fmt::Display)]) -> String {
    let mut out = String::with_capacity(s.len() + 16);
    let mut rest = s;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        match after.find('}').map(|j| (&after[..j], j)).filter(|(k, _)| !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == ':')) {
            Some((k, j)) => {
                // 영어 복수 {n:s} — n 이 1 이 아니면 s
                if let Some(base) = k.strip_suffix(":s") {
                    if let Some((_, v)) = args.iter().find(|(n, _)| *n == base) {
                        if v.to_string() != "1" {
                            out.push('s');
                        }
                    } else {
                        out.push_str(&rest[i..i + j + 2]);
                    }
                    rest = &after[j + 1..];
                    continue;
                }
                if let Some((_, v)) = args.iter().find(|(n, _)| *n == k) {
                    out.push_str(&v.to_string());
                } else if !k.starts_with("j_") {
                    out.push_str(&rest[i..i + j + 2]);
                }
                rest = &after[j + 1..];
            }
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// 화면이 불러오는 i18n.js — 지금 화면 말과 사전을 채운 것(두 벌을 한 번씩 만들어 둠)
pub fn ui_js() -> &'static [u8] {
    static KO: OnceLock<String> = OnceLock::new();
    static EN: OnceLock<String> = OnceLock::new();
    if ui() == "ko" {
        KO.get_or_init(|| UI_JS.replacen("/*I18N*/", "window.__L = 'ko'; window.__T = {};", 1)).as_bytes()
    } else {
        // 사전은 한 줄 JSON 으로(작게, 표식 줄 하나만 바뀜)
        EN.get_or_init(|| UI_JS.replacen("/*I18N*/", &format!("window.__L = 'en'; window.__T = {};", serde_json::to_string(dict()).unwrap_or_else(|_| "{}".into())), 1)).as_bytes()
    }
}

/// 운영체제를 따라가면 될 말(설정 화면에 "운영체제 따라가기 (지금 ○○)"로 보임)
pub fn os_pick() -> String {
    pick("", os(), &codes())
}

/// 사람이 고를 수 있는 값인가("" = 운영체제 따라가기)
pub fn valid_choice(c: &str) -> bool {
    c.is_empty() || LANGS.iter().any(|l| l.0 == c)
}

/// 새 목소리 모델이 이 말을 읽나
pub fn tts_ok(code: &str) -> bool {
    TTS_LANGS.contains(&code)
}

/// 한국어 이름(알림 글에 씀) — 모르는 코드는 그대로
pub fn ko_name(code: &str) -> &str {
    LANGS.iter().find(|l| l.0 == code).map_or(code, |l| l.2)
}

/// 읽을 글의 말 — 한글이 글자의 반을 넘으면 한국어(앱이 만든 한국어 알림 글·한국어 대답), 아니면 want.
/// 한국어일 땐 섞인 영어도 지금처럼 한국어 읽기(ko.rs)로
pub fn for_text<'a>(text: &str, want: &'a str) -> &'a str {
    if want == "ko" {
        return "ko";
    }
    let (mut hangul, mut letters) = (0usize, 0usize);
    for c in text.chars().filter(|c| c.is_alphabetic()) {
        letters += 1;
        if matches!(c as u32, 0xAC00..=0xD7A3 | 0x1100..=0x11FF | 0x3130..=0x318F) {
            hangul += 1;
        }
    }
    if letters > 0 && hangul * 2 > letters { "ko" } else { want }
}

/// 목소리 들어 보기 글(한국어는 부르는 쪽에서 받침에 맞춰 만듦)
pub fn sample(code: &str, name: &str) -> Option<String> {
    let s = match code {
        "en" => format!("Hello, I'm {name}. I'll answer you with this voice."),
        "ja" => format!("こんにちは、{name}です。この声でお返事しますね。"),
        "zh" => format!("你好，我是{name}。我会用这个声音回答你。"),
        "es" => format!("Hola, soy {name}. Te responderé con esta voz."),
        "fr" => format!("Bonjour, je suis {name}. Je te répondrai avec cette voix."),
        "de" => format!("Hallo, ich bin {name}. Ich antworte dir mit dieser Stimme."),
        "it" => format!("Ciao, sono {name}. Ti risponderò con questa voce."),
        "pt" => format!("Olá, eu sou {name}. Vou responder com esta voz."),
        "nl" => format!("Hallo, ik ben {name}. Ik antwoord je met deze stem."),
        "pl" => format!("Cześć, jestem {name}. Będę odpowiadać tym głosem."),
        "el" => format!("Γεια σου, είμαι {name}. Θα σου απαντώ με αυτή τη φωνή."),
        "vi" => format!("Xin chào, mình là {name}. Mình sẽ trả lời bằng giọng này."),
        "ar" => format!("مرحبًا، أنا {name}. سأجيبك بهذا الصوت."),
        _ => return None,
    };
    Some(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn os(l: &[&str]) -> Vec<String> {
        l.iter().map(|s| (*s).to_owned()).collect()
    }

    /// 운영체제 언어별 결과(보고 표와 같은 것)
    #[test]
    fn follows_os() {
        let have = codes();
        assert_eq!(pick("", &os(&["en-US"]), &have), "en");
        assert_eq!(pick("", &os(&["ko-KR"]), &have), "ko");
        assert_eq!(pick("", &os(&["ja-JP"]), &have), "ja");
        assert_eq!(pick("", &os(&["en_GB"]), &have), "en"); // 맥 밑줄 모양
        assert_eq!(pick("", &os(&["zh-Hant-TW"]), &have), "zh");
        assert_eq!(pick("", &os(&["pt-BR"]), &have), "pt");
        // 앱에 없는 말 → 다음 선호 언어, 그것도 없으면 영어
        assert_eq!(pick("", &os(&["sw-KE", "ja-JP"]), &have), "ja");
        assert_eq!(pick("", &os(&["sw-KE"]), &have), "en");
        assert_eq!(pick("", &os(&["th-TH", "ru-RU"]), &have), "en");
        // 운영체제 언어를 못 읽음 → 영어
        assert_eq!(pick("", &[], &have), "en");
        assert_eq!(pick("auto", &os(&["ko-KR"]), &have), "ko");
    }

    /// 사람이 고른 말은 운영체제와 달라도 그대로(업데이트해도 바뀌지 않음)
    #[test]
    fn keeps_choice() {
        let have = codes();
        assert_eq!(pick("ko", &os(&["en-US"]), &have), "ko");
        assert_eq!(pick("ja", &os(&["ko-KR"]), &have), "ja");
        // 고른 값이 앱에 없는 말이면(손으로 고친 설정) 운영체제로
        assert_eq!(pick("xx", &os(&["ko-KR"]), &have), "ko");
    }

    /// 화면 글자: 앱 언어가 한국어면 한국어, 그 밖(영어·일본어·앱에 없는 말)은 영어
    #[test]
    fn ui_korean_or_english() {
        let have = codes();
        let ui = |os_l: &[&str], choice: &str| ui_of(&pick(choice, &os(os_l), &have));
        assert_eq!(ui(&["ko-KR"], ""), "ko");
        assert_eq!(ui(&["en-US"], ""), "en");
        assert_eq!(ui(&["ja-JP"], ""), "en");
        assert_eq!(ui(&["sw-KE"], ""), "en");
        assert_eq!(ui(&[], ""), "en");
        assert_eq!(ui(&["en-US"], "ko"), "ko"); // 사람이 고른 말이 먼저
        assert_eq!(ui(&["ko-KR"], "ja"), "en");
        assert!(UI_LANGS.contains(&"ko") && UI_LANGS.contains(&"en"));
    }

    #[test]
    fn fill_places() {
        let n = 3;
        assert_eq!(fill("{name}{j_eul} 지울까요? ({n}개)", &[("name", &"루키"), ("j_eul", &"를"), ("n", &n)]), "루키를 지울까요? (3개)");
        assert_eq!(fill("Delete {name}? ({n})", &[("name", &"Rooki"), ("j_eul", &"를"), ("n", &n)]), "Delete Rooki? (3)");
        assert_eq!(fill("{j_eul} 없는 자리", &[]), " 없는 자리");
        assert_eq!(fill("{n} frame{n:s}", &[("n", &1)]), "1 frame");
        assert_eq!(fill("{n} frame{n:s}", &[("n", &3)]), "3 frames");
        assert_eq!(fill("{a} { b } {", &[]), "{a} { b } {");
        assert_eq!(t_in("ko", "설정"), "설정");
        assert_eq!(t_in("ko", "요일::일"), "일");
    }

    /// 자리표시 이름들({name} … , JS 의 ${…} 는 자리가 아님)
    fn holes(s: &str) -> Vec<String> {
        let mut v = Vec::new();
        let mut rest = s;
        while let Some(i) = rest.find('{') {
            let after = &rest[i + 1..];
            if i > 0 && rest.as_bytes()[i - 1] == b'$' {
                rest = after;
                continue;
            }
            match after.find('}') {
                Some(j) if j > 0 && after[..j].chars().all(|c| c.is_ascii_alphanumeric() || c == '_') => {
                    v.push(after[..j].to_owned());
                    rest = &after[j + 1..];
                }
                _ => rest = after,
            }
        }
        v.sort();
        v.dedup();
        v
    }

    fn is_hangul(c: char) -> bool {
        matches!(c as u32, 0xAC00..=0xD7A3 | 0x1100..=0x11FF | 0x3130..=0x318F)
    }

    /// 문구 모음: 모든 한국어 원문에 영어가 있고(빈 값·한글 섞임 없음), 자리표시가 맞음
    #[test]
    fn dict_complete() {
        let d: HashMap<String, String> = serde_json::from_str(DICT_SRC).expect("ui/i18n.json 이 JSON 이 아님");
        let mut bad = Vec::new();
        for (ko, en) in &d {
            if ko.trim().is_empty() {
                bad.push(format!("빈 키 → {en:?}"));
                continue;
            }
            if en.trim().is_empty() {
                bad.push(format!("영어 없음: {ko:?}"));
            }
            if en.chars().any(is_hangul) {
                bad.push(format!("영어에 한글: {ko:?} → {en:?}"));
            }
            let (hk, he) = (holes(ko), holes(en));
            for h in &he {
                if !hk.contains(h) {
                    bad.push(format!("영어에만 있는 자리 {{{h}}}: {ko:?} → {en:?}"));
                }
            }
            for h in &hk {
                if !h.starts_with("j_") && !he.contains(h) {
                    bad.push(format!("영어에 빠진 자리 {{{h}}}: {ko:?} → {en:?}"));
                }
            }
        }
        assert!(bad.is_empty(), "문구 모음 문제 {}개:\n{}", bad.len(), bad.join("\n"));
        assert_eq!(UI_JS.matches("/*I18N*/").count(), 1, "ui/i18n.js 에 사전 자리(/*I18N*/)가 줄 하나로 꼭 한 번");
        assert!(UI_JS.lines().any(|l| l.trim() == "/*I18N*/"), "사전 자리는 그 줄 하나(주석 안이면 안 됨)");
    }

    /// 소스에서 꺼내 쓰는 원문(tl('…')·lang::t("…")·lang::tf("…"))이 문구 모음에 모두 있음
    #[test]
    fn dict_covers_sources() {
        let d: HashMap<String, String> = serde_json::from_str(DICT_SRC).expect("ui/i18n.json 이 JSON 이 아님");
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut files = vec![root.join("ui/app.html"), root.join("ui/pet.html"), root.join("site/index.html")];
        for dir in ["site/js", "src", "src/platform", "src/tts"] {
            if let Ok(rd) = std::fs::read_dir(root.join(dir)) {
                files.extend(rd.flatten().map(|e| e.path()).filter(|p| matches!(p.extension().and_then(|x| x.to_str()), Some("js" | "rs"))));
            }
        }
        let mut miss = Vec::new();
        let mut used = 0usize;
        for f in &files {
            if f.ends_with("src/lang.rs") {
                continue; // 이 시험 자체
            }
            let Ok(src) = std::fs::read_to_string(f) else { continue };
            // 주석 줄(// · /// · //! · * )의 예시는 빼고
            let src: String = src.lines().filter(|l| !matches!(l.trim_start().get(..2), Some("//" | "* " | "/*"))).collect::<Vec<_>>().join("\n");
            let rs = f.extension().is_some_and(|x| x == "rs");
            for key in calls(&src, rs) {
                used += 1;
                if !d.contains_key(&key) {
                    miss.push(format!("{}: {key:?}", f.strip_prefix(root).unwrap_or(f).display()));
                }
            }
        }
        miss.sort();
        miss.dedup();
        assert!(used > 0, "꺼내 쓰는 곳을 하나도 못 찾음");
        assert!(miss.is_empty(), "문구 모음에 없는 원문 {}개:\n{}", miss.len(), miss.join("\n"));
    }

    /// 소스 한 파일에서 tl('…') / tl("…") / tl(`…`) (JS) · lang::t("…") / lang::tf("…" (Rust) 의 첫 글 인자
    fn calls(src: &str, rs: bool) -> Vec<String> {
        let pats: &[&str] = if rs { &["lang::t(\"", "lang::tf(\""] } else { &["tl('", "tl(\"", "tl(`"] };
        let mut out = Vec::new();
        for p in pats {
            let q = p.chars().last().unwrap_or('"');
            let mut rest = src;
            while let Some(i) = rest.find(p) {
                // 이름 앞이 글자면 다른 함수(예: ctl(·utl()
                let prev = rest[..i].chars().last();
                rest = &rest[i + p.len()..];
                if prev.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '.' || c == '$') && !rs {
                    continue;
                }
                let mut s = String::new();
                let mut it = rest.char_indices();
                let mut end = None;
                while let Some((k, c)) = it.next() {
                    if c == '\\' {
                        if let Some((_, n)) = it.next() {
                            match n {
                                'n' => s.push('\n'),
                                't' => s.push('\t'),
                                '\\' | '\'' | '"' | '`' => s.push(n),
                                'u' if rs => s.push_str("\\u"),
                                _ => {
                                    s.push('\\');
                                    s.push(n);
                                }
                            }
                        }
                        continue;
                    }
                    if c == q {
                        end = Some(k);
                        break;
                    }
                    s.push(c);
                }
                if let Some(k) = end {
                    rest = &rest[k + 1..];
                    out.push(s);
                }
            }
        }
        out
    }

    #[test]
    fn text_language() {
        assert_eq!(for_text("3시 55분이에요 — 회의", "en"), "ko");
        assert_eq!(for_text("Hello, I'm 루키. I'll answer you with this voice.", "en"), "en");
        assert_eq!(for_text("Claude 로 일해요", "ko"), "ko");
        assert_eq!(for_text("こんにちは", "ja"), "ja");
        assert_eq!(for_text("12:30", "en"), "en");
    }

    #[test]
    fn lists_agree() {
        assert!(TTS_LANGS.iter().all(|c| codes().contains(c)));
        assert!(LANGS.iter().all(|l| l.0 == "ko" || sample(l.0, "루키").is_some()));
        assert!(valid_choice("") && valid_choice("en") && !valid_choice("xx"));
    }
}
