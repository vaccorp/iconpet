//! 말로 맡기는 알림("3시 55분 되면 알려 줘").
//!
//! 어느 AI(Claude·Codex·Gemini·로컬)에 붙었든 같게: AI 에게 맡기지 않고 **앱이 사람 말에서 시각을 알아듣고** 바로 예약한다.
//! AI 에겐 "[앱이 한 일] 3시 55분에 알림 예약함 — 확인만 해 줘" 한 줄을 붙여 보내 펫이 자기 말투로 확인하게 한다.
//! - 알아듣는 꼴: "3시 55분에 알려줘" · "15:55" · "3시 반" · "오후 3시" · "세 시" · "10분 뒤에" · "1시간 30분 후" · "30초 뒤" · "5분 타이머" ·
//!   "내일 아침 9시에 회의" · "모레 저녁 7시" · "금요일 3시" · "매일 9시에" · "평일 아침 8시" · "주말 10시" · "매주 월요일 9시".
//! - "알림 뭐 있어?" → 목록 · "3시 55분 알림 지워줘" / "알림 다 지워" → 지움.
//! - 시각만 있고 할 일 말이 없는 짧은 말("10분 뒤에", "매일 9시에")도 알림으로 봄.
//! 여기엔 계산만(시험할 수 있게). 저장(settings.json reminders)·울리기는 main.rs.

use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, NaiveTime, TimeZone, Timelike};
use serde::{Deserialize, Serialize};

/// 알림 하나
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct Reminder {
    pub id: String,
    /// 맡긴 펫(그 펫이 알려 줌 — 숨었거나 없으면 다른 펫·시스템 알림)
    pub pet: String,
    /// 울릴 때(유닉스 초)
    pub at: i64,
    /// 무엇("회의" — 비면 시각만)
    pub what: String,
    /// 되풀이: 비면 한 번. "daily" 매일 · "days" 아래 요일마다
    pub every: String,
    /// 되풀이 요일(0=일 … 6=토)
    pub days: Vec<u8>,
    /// 되풀이 시각 "HH:MM"
    pub hm: String,
    pub made: i64,
}

/// 사람 말에서 알아들은 것
#[derive(Debug, Clone, PartialEq)]
pub enum Req {
    Add { at: DateTime<Local>, what: String, every: String, days: Vec<u8> },
    List,
    /// 지우기 — hm: 그 시각(시·분, 12시간 꼴이면 오전·오후 둘 다)의 알림만, None 이면 하나뿐일 때 그것 · all 이면 모두
    Delete { hm: Option<(u32, u32)>, all: bool },
}

const ADD_WORDS: [&str; 16] = ["알려", "알림", "알람", "깨워", "리마인드", "타이머", "말해 줘", "말해줘", "불러 줘", "불러줘", "챙겨", "잊지 않게", "잊지않게", "상기", "얘기해 줘", "얘기해줘"];
const DEL_WORDS: [&str; 9] = ["지워", "지우", "취소", "빼 줘", "빼줘", "없애", "삭제", "꺼 줘", "꺼줘"];
const LIST_WORDS: [&str; 9] = ["뭐 있", "뭐있", "목록", "보여", "몇 개", "몇개", "있어?", "있니", "확인"];
/// 부탁 말이 없을 때도 시각과 같이 오면 알림으로 보는 일정 낱말
const PLAN_WORDS: [&str; 14] = ["회의", "미팅", "약속", "일정", "전화", "출발", "퇴근", "점심", "저녁 먹", "약 먹", "마감", "수업", "예약", "기상"];
const NATIVE: [(&str, u32); 12] = [("열두", 12), ("열한", 11), ("다섯", 5), ("여섯", 6), ("일곱", 7), ("여덟", 8), ("아홉", 9), ("한", 1), ("두", 2), ("세", 3), ("네", 4), ("열", 10)];
const SINO: [(char, u32); 9] = [('일', 1), ('이', 2), ('삼', 3), ('사', 4), ('오', 5), ('육', 6), ('칠', 7), ('팔', 8), ('구', 9)];
const WEEK: [&str; 7] = ["일요일", "월요일", "화요일", "수요일", "목요일", "금요일", "토요일"];
const WEEK_KO: [&str; 7] = ["일", "월", "화", "수", "목", "금", "토"];

/// 낱말 경계(앞이 한글 글자가 아님) — "내일"의 '일'을 숫자로 읽지 않게
fn edge(c: &[char], i: usize) -> bool {
    i == 0 || !('가'..='힣').contains(&c[i - 1])
}
fn starts(c: &[char], i: usize, w: &str) -> bool {
    let w: Vec<char> = w.chars().collect();
    c.len() >= i + w.len() && c[i..i + w.len()] == w[..]
}
fn skip_sp(c: &[char], mut i: usize) -> usize {
    while i < c.len() && c[i] == ' ' {
        i += 1;
    }
    i
}

/// i 에서 숫자(아라비아 · 고유어 한~열두 · 한자어 일~구십구) → (값, 다음 자리). 한글 숫자는 바로 뒤(띄어쓰기 건넘)에 단위(시·분·초)가 와야 함
fn number(c: &[char], i: usize) -> Option<(u32, usize)> {
    if i >= c.len() {
        return None;
    }
    if c[i].is_ascii_digit() {
        let (mut j, mut v) = (i, 0u32);
        while j < c.len() && c[j].is_ascii_digit() && j - i < 4 {
            v = v * 10 + c[j].to_digit(10)?;
            j += 1;
        }
        return Some((v, j));
    }
    if !edge(c, i) {
        return None;
    }
    let unit = |j: usize| {
        let k = skip_sp(c, j);
        ["시", "분", "초"].iter().any(|u| starts(c, k, u))
    };
    for (w, v) in NATIVE {
        let n = w.chars().count();
        if starts(c, i, w) && unit(i + n) {
            return Some((v, i + n));
        }
    }
    // 한자어: [이-구]?십[일-구]? | [일-구]
    let d = |ch: char| SINO.iter().find(|(s, _)| *s == ch).map(|(_, v)| *v);
    let (mut j, mut v) = (i, 0);
    if let Some(t) = c.get(j).copied().and_then(d) {
        if c.get(j + 1) == Some(&'십') {
            v = t * 10;
            j += 2;
        } else {
            return unit(j + 1).then_some((t, j + 1));
        }
    } else if c.get(j) == Some(&'십') {
        v = 10;
        j += 1;
    }
    if v == 0 {
        return None;
    }
    if let Some(o) = c.get(j).copied().and_then(d) {
        v += o;
        j += 1;
    }
    unit(j).then_some((v, j))
}

/// 알아들은 시각 조각
#[derive(Default, Debug)]
struct Found {
    /// 지금부터(초)
    rel: Option<i64>,
    /// 시·분
    clock: Option<(u32, u32)>,
    /// 오전(Some(false))·오후(Some(true))
    pm: Option<bool>,
    /// 밤·새벽(밤 12시 = 다음 날 0시, 밤 1시 = 다음 날 새벽)
    night: bool,
    /// 오늘부터 며칠 뒤
    day: Option<i64>,
    weekday: Option<u32>,
    every: String,
    days: Vec<u8>,
    /// 시각·날·되풀이 말이 있던 자리(할 일 말에서 뺄 곳)
    spans: Vec<(usize, usize)>,
}

/// 붙은 토씨를 건넌 끝
fn eat(c: &[char], mut e: usize, tails: &[&str]) -> usize {
    for t in tails {
        let s = skip_sp(c, e);
        if starts(c, s, t) {
            e = s + t.chars().count();
            break;
        }
    }
    e
}

fn scan(c: &[char]) -> Found {
    let mut f = Found::default();
    let mut i = 0;
    const WORDS: [(&str, u8); 16] = [
        ("오늘", 0), ("내일", 1), ("모레", 2), ("글피", 3), ("오전", 10), ("오후", 11), ("아침", 10), ("새벽", 12), ("낮", 11), ("저녁", 11), ("밤", 13),
        ("매일", 20), ("날마다", 20), ("평일", 21), ("주말", 22), ("매주", 23),
    ];
    while i < c.len() {
        // 날·때·되풀이 말
        if let Some((w, k)) = WORDS.iter().find(|(w, _)| edge(c, i) && starts(c, i, w)) {
            match k {
                0..=3 => f.day = Some(*k as i64),
                10 => f.pm = Some(false),
                11 => f.pm = Some(true),
                12 => (f.pm, f.night) = (Some(false), true),
                13 => (f.pm, f.night) = (Some(true), true),
                20 => f.every = "daily".into(),
                21 => (f.every, f.days) = ("days".into(), vec![1, 2, 3, 4, 5]),
                22 => (f.every, f.days) = ("days".into(), vec![0, 6]),
                _ => f.every = "days".into(),
            }
            let e = eat(c, i + w.chars().count(), &["마다", "에는", "에", "부터"]);
            f.spans.push((i, e));
            i = e;
            continue;
        }
        // 요일(월요일 …)
        if let Some(d) = (0..7).find(|&d| edge(c, i) && starts(c, i, WEEK[d])) {
            if f.every == "days" && f.days.is_empty() {
                f.days = vec![d as u8];
            } else if f.every.is_empty() {
                f.weekday = Some(d as u32);
            }
            let e = eat(c, i + 3, &["마다", "에", "날"]);
            f.spans.push((i, e));
            i = e;
            continue;
        }
        // HH:MM
        if c[i].is_ascii_digit() {
            if let Some((h, j)) = number(c, i) {
                if c.get(j) == Some(&':') {
                    if let Some((m, k)) = number(c, j + 1).filter(|(m, _)| h < 24 && *m < 60) {
                        f.clock = Some((h, m));
                        let e = eat(c, k, &["쯤에", "쯤", "에는", "에"]);
                        f.spans.push((i, e));
                        i = e;
                        continue;
                    }
                }
            }
        }
        // 숫자 + 단위(시간·시·분·초) 줄 — "1시간 30분 뒤" · "3시 55분" · "3시 반"
        if let Some((v, j)) = number(c, i) {
            let (mut hours, mut mins, mut secs, mut clock_h) = (None, None, None, None);
            let mut cur = Some((v, skip_sp(c, j)));
            let mut end = i;
            while let Some((v, at)) = cur {
                let k;
                if starts(c, at, "시간") {
                    hours = Some(v);
                    k = at + 2;
                } else if starts(c, at, "시") && clock_h.is_none() && hours.is_none() {
                    clock_h = Some(v);
                    let s = skip_sp(c, at + 1);
                    k = if starts(c, s, "반") {
                        mins = Some(30);
                        s + 1
                    } else {
                        at + 1
                    };
                } else if starts(c, at, "분") && mins.is_none() {
                    mins = Some(v);
                    k = at + 1;
                } else if starts(c, at, "초") && secs.is_none() {
                    secs = Some(v);
                    k = at + 1;
                } else {
                    break;
                }
                end = k;
                cur = number(c, skip_sp(c, k)).map(|(v, j)| (v, skip_sp(c, j)));
            }
            if end > i {
                let s = skip_sp(c, end);
                let rel_word = ["뒤", "후", "있다가", "이따가", "지나서", "타이머"].into_iter().find(|w| starts(c, s, w));
                if clock_h.is_none() {
                    f.rel = Some(hours.unwrap_or(0) as i64 * 3600 + mins.unwrap_or(0) as i64 * 60 + secs.unwrap_or(0) as i64);
                    let e = eat(c, rel_word.map_or(end, |w| s + w.chars().count()), &["에"]);
                    f.spans.push((i, e));
                    i = e;
                    continue;
                }
                if let Some(h) = clock_h.filter(|h| *h <= 24) {
                    f.clock = Some((h % 24, mins.unwrap_or(0).min(59)));
                    let e = eat(c, end, &["쯤에", "쯤", "정각에", "정각", "에는", "에"]);
                    f.spans.push((i, e));
                    i = e;
                    continue;
                }
            }
        }
        i += 1;
    }
    f
}

fn local(d: NaiveDate, h: u32, m: u32) -> Option<DateTime<Local>> {
    Local.from_local_datetime(&d.and_hms_opt(h, m, 0)?).earliest()
}

/// 12시간 꼴 시를 정함 → (24시간 시, 더할 날). 오전·오후 말이 있으면 그대로, 없으면 그날 안 아직 안 지난 가장 이른 것 — 날을 정했으면 1~6시는 오후
fn hour24(h: u32, pm: Option<bool>, night: bool, fixed_day: bool, now: &DateTime<Local>, date: NaiveDate, m: u32) -> (u32, i64) {
    if h >= 13 || h == 0 {
        return (h % 24, 0);
    }
    match pm {
        Some(true) if night && h == 12 => (0, 1),
        Some(true) if night && h < 6 => (h, 1), // 밤 1시 = 다음 날 새벽 1시
        Some(true) => (if h == 12 { 12 } else { h + 12 }, 0),
        Some(false) => (if h == 12 { 0 } else { h }, 0),
        None if fixed_day => (if h <= 6 { h + 12 } else { h }, 0),
        None => {
            for hh in [h % 12, h % 12 + 12] {
                if local(date, hh, m).is_some_and(|t| t > *now) {
                    return (hh, 0);
                }
            }
            (if h <= 6 { h + 12 } else { h % 12 }, 1)
        }
    }
}

/// 되풀이 알림의 다음 때(now 뒤)
pub fn next_repeat(every: &str, days: &[u8], hm: (u32, u32), now: &DateTime<Local>) -> Option<DateTime<Local>> {
    for add in 0..8 {
        let d = now.date_naive() + Duration::days(add);
        if every == "days" && !days.contains(&(d.weekday().num_days_from_sunday() as u8)) {
            continue;
        }
        let t = Local.from_local_datetime(&d.and_time(NaiveTime::from_hms_opt(hm.0, hm.1, 0)?)).earliest()?;
        if t > *now {
            return Some(t);
        }
    }
    None
}

/// 사람 말 → 알림 부탁(아니면 None)
pub fn parse(text: &str, now: &DateTime<Local>) -> Option<Req> {
    let t = text.trim();
    let c: Vec<char> = t.chars().collect();
    let has = |ws: &[&str]| ws.iter().any(|w| t.contains(w));
    let about = has(&["알림", "알람", "타이머", "리마인드"]);
    let f = scan(&c);
    let timed = f.rel.is_some() || f.clock.is_some();
    if about && has(&DEL_WORDS) {
        return Some(Req::Delete { hm: f.clock, all: has(&["모두", "전부", "다 지", "다지", "싹"]) });
    }
    if about && !timed && has(&LIST_WORDS) {
        return Some(Req::List);
    }
    if !timed {
        return None;
    }
    let what = leftover(&c, &f.spans);
    let asked = has(&ADD_WORDS) || has(&PLAN_WORDS) || what.is_empty();
    // 지난 일을 묻거나 말하는 것("3시에 뭐 했어?", "어제 3시에 회의였어")은 아님
    if !asked || (!has(&ADD_WORDS) && has(&["했어", "했지", "했니", "였어", "었어", "뭐야", "어제"])) {
        return None;
    }
    if let Some(s) = f.rel {
        return (s > 0).then(|| Req::Add { at: *now + Duration::seconds(s), what, every: String::new(), days: Vec::new() });
    }
    let (h, m) = f.clock?;
    if !f.every.is_empty() {
        let date = day_of(&f, now, h, m);
        let (hh, _) = hour24(h, f.pm, f.night, true, now, date, m); // 되풀이는 '매일 9시' = 오전 9시
        let days = if f.every == "days" && f.days.is_empty() { f.weekday.map(|d| vec![d as u8]).unwrap_or_default() } else { f.days.clone() };
        let every = if f.every == "days" && days.is_empty() { "daily".to_owned() } else { f.every.clone() };
        let at = next_repeat(&every, &days, (hh, m), now)?;
        return Some(Req::Add { at, what, every, days });
    }
    let at = once_at(&f, now)?;
    Some(Req::Add { at, what, every: String::new(), days: Vec::new() })
}

/// 시각이 오는 날(요일을 말했으면 다음 그 요일 — 오늘이 그 요일인데 시각이 지났으면 다음 주)
fn day_of(f: &Found, now: &DateTime<Local>, h: u32, m: u32) -> NaiveDate {
    let mut date = now.date_naive() + Duration::days(f.day.unwrap_or(0));
    if let Some(wd) = f.weekday {
        let mut add = (wd + 7 - now.weekday().num_days_from_sunday()) % 7;
        if add == 0 {
            let (hh, _) = hour24(h, f.pm, f.night, true, now, now.date_naive(), m);
            if !local(now.date_naive(), hh, m).is_some_and(|x| x > *now) {
                add = 7;
            }
        }
        date = now.date_naive() + Duration::days(add as i64);
    }
    date
}

/// 한 번 오는 시각(되풀이 아님) — "오후 6시" · "내일 9시" · "금요일 3시". 날을 정했는데 지났으면 None, 아니면 오늘 지난 시각은 내일
fn once_at(f: &Found, now: &DateTime<Local>) -> Option<DateTime<Local>> {
    let (h, m) = f.clock?;
    let fixed = f.day.is_some() || f.weekday.is_some();
    let date = day_of(f, now, h, m);
    let (hh, plus) = hour24(h, f.pm, f.night, fixed, now, date, m);
    let mut at = local(date + Duration::days(plus), hh, m)?;
    if at <= *now {
        if fixed {
            return None;
        }
        at += Duration::days(1); // 오늘 이미 지난 시각("09:00") → 내일
    }
    Some(at)
}

/// 말 속의 '언제까지' — "오후 6시까지"(시각) · "10분 동안"(지금부터). 알림과 같은 시각 계산(말로 맡기는 움직임 order.rs 가 씀)
pub fn until(text: &str, now: &DateTime<Local>) -> Option<DateTime<Local>> {
    let c: Vec<char> = text.trim().chars().collect();
    let f = scan(&c);
    if let Some(s) = f.rel {
        return (s > 0).then(|| *now + Duration::seconds(s));
    }
    once_at(&f, now)
}

/// 시각·날 말과 부탁 말을 뺀 나머지 = 할 일("회의")
fn leftover(c: &[char], spans: &[(usize, usize)]) -> String {
    let mut s: String = c.iter().enumerate().filter(|(i, _)| !spans.iter().any(|(a, b)| i >= a && i < b)).map(|(_, ch)| *ch).collect();
    // 부탁 말부터 끝까지 뺌("회의 있다고 알려줘" → "회의 있다고")
    for w in ADD_WORDS.iter().chain(["되면", "될 때", "될때", "맞춰", "맞춰줘"].iter()) {
        if let Some(p) = s.find(w) {
            s.truncate(p);
        }
    }
    let mut s = s.replace(['?', '!', '.', ',', '~'], " ");
    for _ in 0..3 {
        for tail in ["있다고", "한다고", "좀", "꼭", "나한테", "저한테", "내게", "제게", "에게", "에", "을", "를", "때", "쯤"] {
            if let Some(x) = s.trim_end().strip_suffix(tail) {
                s = x.to_owned();
            }
        }
    }
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let s = s.trim_start_matches(['에', ' ']).trim().to_owned();
    if s.chars().count() <= 1 || ["요", "좀", "줘", "줄래", "수 있어", "주세요"].contains(&s.as_str()) {
        return String::new();
    }
    s
}

/// "오후 3시 55분" · "내일 오전 9시" · "12월 18일(금) 오후 2시"
pub fn when_ko(at: &DateTime<Local>, now: &DateTime<Local>) -> String {
    let day = match (at.date_naive() - now.date_naive()).num_days() {
        0 => String::new(),
        1 => crate::lang::t("내일 ").into(),
        2 => crate::lang::t("모레 ").into(),
        _ if crate::lang::ui() != "ko" => at.format("%b %-d (%a) ").to_string(),
        _ => format!("{}월 {}일({}) ", at.month(), at.day(), WEEK_KO[at.weekday().num_days_from_sunday() as usize]),
    };
    format!("{day}{}", hm_ui(at.hour(), at.minute()))
}

/// 화면·알림에 보일 시각 — 앱 언어가 한국어면 hm_ko("오후 3시 5분") 그대로, 아니면 영어 꼴("3:05 PM")
pub fn hm_ui(h: u32, m: u32) -> String {
    if crate::lang::ui() == "ko" {
        return hm_ko(h, m);
    }
    let h12 = if h % 12 == 0 { 12 } else { h % 12 };
    format!("{h12}:{m:02} {}", if h < 12 { "AM" } else { "PM" })
}

pub fn hm_ko(h: u32, m: u32) -> String {
    let (ap, h12) = match h {
        0 => ("밤", 12),
        1..=5 => ("새벽", h),
        6..=11 => ("오전", h),
        12 => ("낮", 12),
        _ => ("오후", h - 12),
    };
    if m == 0 { format!("{ap} {h12}시") } else { format!("{ap} {h12}시 {m}분") }
}

/// 되풀이 말("매일" · "평일마다" · "월요일마다")
pub fn every_ko(every: &str, days: &[u8]) -> String {
    match every {
        "daily" => crate::lang::t("매일").into(),
        "days" if days == [1, 2, 3, 4, 5] => crate::lang::t("평일마다").into(),
        "days" if days == [0, 6] => crate::lang::t("주말마다").into(),
        "days" if crate::lang::ui() != "ko" => {
            let en = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
            format!("Every {}", days.iter().map(|d| en[*d as usize % 7]).collect::<Vec<_>>().join("·"))
        }
        "days" => format!("{}요일마다", days.iter().map(|d| WEEK_KO[*d as usize % 7]).collect::<Vec<_>>().join("·")),
        _ => String::new(),
    }
}

/// 알림 한 줄("오후 3시 55분 · 회의" · "매일 오전 9시")
pub fn line(r: &Reminder, now: &DateTime<Local>) -> String {
    let at = Local.timestamp_opt(r.at, 0).single().unwrap_or(*now);
    let when = if r.every.is_empty() { when_ko(&at, now) } else { format!("{} {}", every_ko(&r.every, &r.days), hm_ui(at.hour(), at.minute())) };
    if r.what.is_empty() { when } else { format!("{when} · {}", r.what) }
}

/// 말로 지울 때 그 시각에 맞는 알림인지(12시간 꼴 "3시 55분"이면 03:55·15:55 둘 다)
pub fn matches(r: &Reminder, hm: (u32, u32)) -> bool {
    let Some(at) = Local.timestamp_opt(r.at, 0).single() else { return false };
    at.minute() == hm.1 && (at.hour() == hm.0 || (hm.0 <= 12 && at.hour() % 12 == hm.0 % 12))
}

/// 울린 뒤: 되풀이면 다음 때로 옮긴 것, 한 번짜리면 None
pub fn after_fire(r: &Reminder, now: &DateTime<Local>) -> Option<Reminder> {
    if r.every.is_empty() {
        return None;
    }
    let (h, m) = r.hm.split_once(':').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))?;
    let at = next_repeat(&r.every, &r.days, (h, m), now)?;
    Some(Reminder { at: at.timestamp(), ..r.clone() })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 뒤죽박죽 글에도 멈추지 않음
    #[test]
    fn odd_text() {
        crate::oddtext::each(|s| {
            if let Some(Req::Add { at, .. }) = parse(s, &now()) {
                when_ko(&at, &now());
            }
            until(s, &now());
        });
    }

    fn now() -> DateTime<Local> {
        Local.with_ymd_and_hms(2026, 12, 16, 14, 30, 0).unwrap() // 수요일 오후 2시 30분
    }
    fn add(t: &str) -> (String, String, String) {
        match parse(t, &now()) {
            Some(Req::Add { at, what, every, .. }) => (at.format("%m-%d %H:%M:%S").to_string(), what, every),
            x => panic!("{t}: {x:?}"),
        }
    }

    #[test]
    fn korean_times() {
        assert_eq!(add("3시55분 되면 알려줄 수 있어?"), ("12-16 15:55:00".into(), "".into(), "".into()));
        assert_eq!(add("3시 55분에 알려줘").0, "12-16 15:55:00");
        assert_eq!(add("15:55에 알람").0, "12-16 15:55:00");
        assert_eq!(add("3시 반에 회의 있다고 알려 줘"), ("12-16 15:30:00".into(), "회의".into(), "".into()));
        assert_eq!(add("10분 뒤에").0, "12-16 14:40:00");
        assert_eq!(add("1시간 30분 후에 알려줘").0, "12-16 16:00:00");
        assert_eq!(add("30초 뒤에 알려줘").0, "12-16 14:30:30");
        assert_eq!(add("5분 타이머 맞춰 줘").0, "12-16 14:35:00");
        assert_eq!(add("내일 아침 9시에 회의"), ("12-17 09:00:00".into(), "회의".into(), "".into()));
        assert_eq!(add("내일 3시에 알려줘").0, "12-17 15:00:00");
        assert_eq!(add("오전 11시에 알려줘").0, "12-17 11:00:00"); // 오늘 11시는 지남 → 내일
        assert_eq!(add("9시에 알려줘").0, "12-16 21:00:00"); // 오늘 21시가 아직
        assert_eq!(add("저녁 7시에 약 먹으라고 알려줘").1, "약 먹으라고");
        assert_eq!(add("세 시에 알려 줘").0, "12-16 15:00:00");
        assert_eq!(add("다섯 시 반에 알려줘").0, "12-16 17:30:00");
        assert_eq!(add("삼십 분 뒤에 알려줘").0, "12-16 15:00:00");
        assert_eq!(add("금요일 오후 2시에 마감 알려줘"), ("12-18 14:00:00".into(), "마감".into(), "".into()));
        assert_eq!(add("밤 12시에 알려줘").0, "12-17 00:00:00");
        assert_eq!(add("매일 9시에"), ("12-17 09:00:00".into(), "".into(), "daily".into()));
        match parse("평일 아침 8시에 깨워 줘", &now()) {
            Some(Req::Add { every, days, at, .. }) => assert_eq!((every.as_str(), days, at.format("%d %H").to_string()), ("days", vec![1, 2, 3, 4, 5], "17 08".into())),
            x => panic!("{x:?}"),
        }
        match parse("매주 월요일 9시에 주간 회의 알려줘", &now()) {
            Some(Req::Add { every, days, at, what }) => assert_eq!((every.as_str(), days, at.format("%m-%d %H").to_string(), what.as_str()), ("days", vec![1], "12-21 09".into(), "주간 회의")),
            x => panic!("{x:?}"),
        }
    }

    #[test]
    fn list_delete_and_not_asks() {
        assert_eq!(parse("알림 뭐 있어?", &now()), Some(Req::List));
        assert_eq!(parse("3시 55분 알림 지워줘", &now()), Some(Req::Delete { hm: Some((3, 55)), all: false }));
        assert_eq!(parse("알람 다 지워", &now()), Some(Req::Delete { hm: None, all: true }));
        for t in ["안녕", "3시에 뭐 했어?", "내일 날씨 어때?", "오늘 일 많았어", "어제 3시에 회의였어", "내일 시간 있어?", "지금 몇 시야?", "오늘 며칠이야?"] {
            assert_eq!(parse(t, &now()), None, "{t}");
        }
        let r = Reminder { at: Local.with_ymd_and_hms(2026, 12, 16, 15, 55, 0).unwrap().timestamp(), ..Default::default() };
        assert!(matches(&r, (3, 55)) && matches(&r, (15, 55)) && !matches(&r, (3, 50)));
    }

    #[test]
    fn repeat_rolls_forward() {
        let r = Reminder { every: "daily".into(), hm: "09:00".into(), ..Default::default() };
        let n = after_fire(&r, &now()).unwrap();
        assert_eq!(Local.timestamp_opt(n.at, 0).unwrap().format("%m-%d %H:%M").to_string(), "12-17 09:00");
        assert!(after_fire(&Reminder::default(), &now()).is_none());
        assert_eq!(hm_ko(15, 55), "오후 3시 55분");
        assert_eq!(when_ko(&Local.with_ymd_and_hms(2026, 12, 17, 9, 0, 0).unwrap(), &now()), "내일 오전 9시");
    }
}
