//! 말로 맡기는 움직임 — "너는 오늘 왼쪽부터 오른쪽까지 오후 6시까지 달려"·"계속 날아다녀" 같은 말로
//! 펫에게 움직임을 시킴.
//!
//! 알림(remind.rs)과 같은 원칙 — 어느 AI 에 붙었든 같게:
//! - 흔한 꼴은 **앱이 사람 말에서 바로 알아듣고**(동작·다닐 자리·언제까지) 그 펫을 움직인다. 시각 계산은 remind::until 그대로.
//! - 앱이 못 알아들은 움직임 말은 AI 가 답 끝에 정해진 꼴 한 줄(`[움직임] {"act":"run","area":"all","until":"18:00"}`)을 적으면
//!   앱이 그 줄을 읽어 움직이고 화면 글에서는 지운다(from_ai).
//! - AI 에겐 "[앱이 한 일] …" 한 줄을 붙여 펫이 자기 말투로 확인하게 한다. 때가 되면 평소대로(main.rs check_orders), 앱을 다시 켜도 이어짐(펫 설정에 저장).
//! 여기엔 알아듣기·글만(시험할 수 있게). 저장·보내기는 main.rs, 움직이기는 ui/pet.html(order).

use chrono::{DateTime, Local, TimeZone};
use serde::{Deserialize, Serialize};

/// 맡긴 움직임 하나(펫 설정 order 에 저장)
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct Order {
    /// run 달리기 · walk 걷기 · fly 날기 · sleep 자기 · stay 가만히(앉아) · dance 춤
    pub act: String,
    /// 다닐 자리: all 화면 끝에서 끝 · left · middle · right · corner 가까운 구석 · here 지금 자리
    pub area: String,
    /// 언제까지(유닉스 초) — 0 이면 그만하라고 할 때까지
    pub until: i64,
    /// 맡긴 때(유닉스 초) — 날기 자리 다툼에서 나중에 맡긴 펫이 먼저. 타임바(bar)면 출발 시각
    pub since: i64,
    /// 타임바(왼쪽 끝에서 오른쪽 끝까지 가는 동안이 정한 시간 — 타임바처럼): lr 왼쪽 끝 → 오른쪽 끝 · rl 반대 · 빈 글 = 아님.
    /// since 에 출발해 until 에 반대쪽 끝에 닿도록 일정한 속도로 한 방향으로만 감(되돌아가지 않음). 달리기·걷기만
    pub bar: String,
}

/// 사람 말에서 알아들은 것
#[derive(Debug, Clone, PartialEq)]
pub enum Req {
    Set { act: String, area: String, until: Option<DateTime<Local>>, bar: String },
    Stop,
}

pub const ACTS: [&str; 6] = ["run", "walk", "fly", "sleep", "stay", "dance"];
pub const AREAS: [&str; 6] = ["all", "left", "middle", "right", "corner", "here"];

/// (낱말, 동작) — 긴 것부터 봄
const VERBS: [(&str, &str); 31] = [
    ("날아다니", "fly"), ("날아다녀", "fly"), ("날라다녀", "fly"), ("날아 다녀", "fly"), ("날라 다녀", "fly"), ("날아", "fly"), ("날라", "fly"), ("날기", "fly"),
    ("뛰어다녀", "run"), ("뛰어 다녀", "run"), ("달리기", "run"), ("달려", "run"), ("뛰어", "run"),
    ("걸어다녀", "walk"), ("걸어 다녀", "walk"), ("돌아다녀", "walk"), ("산책해", "walk"), ("산책 해", "walk"), ("걸어라", "walk"),
    ("낮잠 자", "sleep"), ("낮잠자", "sleep"), ("잠 자", "sleep"), ("잠자", "sleep"), ("누워", "sleep"), ("자", "sleep"),
    ("앉아", "stay"), ("가만히 있", "stay"), ("기다려", "stay"),
    ("춤을 춰", "dance"), ("춤 춰", "dance"), ("춤춰", "dance"),
];
/// 시키는 말이 아닌 꼬리("달려야 돼", "날아서", "자고 싶어", "뛰어갔어")
const NOT_ORDER: [&str; 13] = ["야", "서", "고 싶", "고싶", "었", "았", "ㅆ", "도 돼", "도 되", "본 적", "는 법", "는 거 봤", "고 와"];
const STOP: [&str; 9] = ["그만", "멈춰", "멈추", "스톱", "평소대로", "원래대로", "하던 대로", "됐어 이제", "이제 됐어"];
/// 알림 말이면 움직임으로 보지 않음(알림이 먼저 — "6시에 산책 가자고 알려줘")
const REMIND: [&str; 6] = ["알려", "알림", "알람", "깨워", "타이머", "리마인드"];

fn hangul(c: char) -> bool {
    ('가'..='힣').contains(&c)
}

/// 시키는 동작 — 뒤가 끝·띄어쓰기·문장 부호·시키는 말 꼬리(라·봐·줘·요·있어 …)일 때만.
/// 한 글자 "자"는 앞이 처음·띄어쓰기이고("가자"의 '자' 아님) 뒤가 끝·라·요·!·.·~ 일 때만("구석에서 자", "이제 자요" — "자주", "자, 시작하자" 아님).
/// "걸어"만은 "전화 걸어 줘"와 겹쳐 "걸어 다녀"·"걸어라"만
fn verb(t: &str) -> Option<&'static str> {
    let c: Vec<char> = t.chars().collect();
    for (w, act) in VERBS {
        let wc: Vec<char> = w.chars().collect();
        let mut i = 0;
        while i + wc.len() <= c.len() {
            if c[i..i + wc.len()] == wc[..] {
                let rest: String = c[i + wc.len()..].iter().collect();
                let single_ok = wc.len() > 1 || i == 0 || !hangul(c[i - 1]);
                let next = rest.chars().next();
                let tail_ok = match next {
                    None => true,
                    Some(ch) if wc.len() == 1 => matches!(ch, '라' | '요' | '!' | '.' | '~'),
                    Some(ch) if !hangul(ch) => true, // 띄어쓰기·!·~·.·?
                    Some(_) => ["라", "봐", "줘", "요", "있", "고 있", "는 거야"].iter().any(|x| rest.starts_with(x)),
                };
                if single_ok && tail_ok && !NOT_ORDER.iter().any(|x| rest.starts_with(x) || rest.trim_start().starts_with(x)) {
                    return Some(act);
                }
            }
            i += 1;
        }
    }
    None
}

/// 타임바 방향: "왼쪽(끝)에서/부터 오른쪽" → lr · "오른쪽(끝)에서/부터 왼쪽" → rl · 아니면 빈 글. 좌측·우측·왼편·오른편도 같은 말
fn bar_dir(t: &str) -> &'static str {
    let s: String = t.replace("좌측", "왼쪽").replace("우측", "오른쪽").replace("왼편", "왼쪽").replace("오른편", "오른쪽").split_whitespace().collect();
    const JOIN: [&str; 6] = ["에서", "부터", "끝에서", "끝부터", "에서부터", "끝에서부터"];
    let link = |from: &str, to: &str| {
        s.match_indices(from).any(|(i, _)| {
            let rest = &s[i + from.len()..];
            rest.find(to).is_some_and(|j| JOIN.contains(&&rest[..j]))
        })
    };
    if link("왼쪽", "오른쪽") {
        "lr"
    } else if link("오른쪽", "왼쪽") {
        "rl"
    } else {
        ""
    }
}

/// "왼쪽에서 오른쪽으로 걸어"처럼 왼쪽↔오른쪽이 같이 있을 때만 "걸어"를 걷기로("전화 걸어 줘"와 겹치지 않게)
fn walk_across(t: &str) -> Option<&'static str> {
    if bar_dir(t).is_empty() {
        return None;
    }
    let (i, _) = t.match_indices("걸어").next()?;
    let rest = &t[i + "걸어".len()..];
    let ok = match rest.chars().next() {
        None => true,
        Some(ch) if !hangul(ch) => true,
        Some(_) => ["라", "봐", "줘", "요"].iter().any(|x| rest.starts_with(x)),
    };
    (ok && !NOT_ORDER.iter().any(|x| rest.starts_with(x))).then_some("walk")
}

fn area(t: &str, act: &str) -> String {
    let has = |ws: &[&str]| ws.iter().any(|w| t.contains(w));
    let a = if has(&["왼쪽부터 오른쪽", "왼쪽에서 오른쪽", "오른쪽부터 왼쪽", "오른쪽에서 왼쪽", "끝에서 끝", "끝부터 끝", "화면 전체", "여기저기", "온 화면", "화면 가득"]) {
        "all"
    } else if has(&["구석"]) {
        "corner"
    } else if has(&["왼쪽", "왼편"]) {
        "left"
    } else if has(&["오른쪽", "오른편"]) {
        "right"
    } else if has(&["가운데", "중간"]) {
        "middle"
    } else if has(&["여기서", "제자리", "그 자리", "거기서"]) {
        "here"
    } else if matches!(act, "sleep" | "stay" | "dance") {
        "here"
    } else {
        "all"
    };
    a.to_owned()
}

/// 그만 말과 군말만 있는 짧은 말인지
fn only_stop(t: &str) -> bool {
    const FILL: [&str; 12] = ["이제", "좀", "제발", "그냥", "다들", "다", "너", "됐어", "해", "해요", "해라", "하자"];
    const TAIL: [&str; 7] = ["", "해", "해요", "해라", "하자", "해 줘", "요"];
    t.chars().count() <= 14
        && t.split_whitespace().all(|w| {
            let w = w.trim_matches(|c: char| !hangul(c));
            w.is_empty()
                || FILL.contains(&w)
                || STOP.iter().any(|s| w.strip_prefix(s).is_some_and(|r| TAIL.contains(&r)))
                || (w.chars().count() <= 5 && (w.ends_with('야') || w.ends_with('아'))) // 부름("루키야")
        })
}

/// 사람 말 → 움직임 부탁(아니면 None)
pub fn parse(text: &str, now: &DateTime<Local>) -> Option<Req> {
    let t = text.trim();
    if t.is_empty() || REMIND.iter().any(|w| t.contains(w)) {
        return None;
    }
    let act = verb(t).or_else(|| walk_across(t));
    let stop = STOP.iter().any(|w| t.contains(w));
    // 그만: 움직임 낱말과 같이("그만 날아") 오거나, 그만 말과 군말(이제·좀·부름)만 있는 짧은 말("그만!", "이제 평소대로 해", "루키야 멈춰")일 때만
    // — "그만 웃겨 ㅋㅋ", "고민 그만하고 싶어" 같은 대화는 아님
    if stop && (act.is_some() || only_stop(t)) {
        return Some(Req::Stop);
    }
    let act = act?;
    // 묻는 말("날 수 있어?", "달릴까?")은 아님
    if ["수 있", "할까", "릴까", "을까", "니?", "나?"].iter().any(|w| t.contains(w)) {
        return None;
    }
    let until = crate::remind::until(t, now);
    // "<기간> 동안 / <시각>까지 + 왼쪽에서 오른쪽(또는 반대) + 달려·걸어" = 타임바. 시간이 없거나 날기·잠 같은 동작이면 예전처럼(끝에서 끝을 오감)
    let bar = if until.is_some() && matches!(act, "run" | "walk") { bar_dir(t) } else { "" };
    let area = if bar.is_empty() { area(t, act) } else { "all".to_owned() };
    Some(Req::Set { act: act.to_owned(), area, until, bar: bar.to_owned() })
}

/// AI 답 속 정해진 꼴 한 줄 → (움직임 또는 그만, 그 줄을 뺀 답). 없거나 꼴이 틀리면 None
/// `[움직임] {"act":"run","area":"left","until":"18:00"}` · 타임바는 `"bar":"lr"`(왼→오)·`"rl"` 를 더함(until 필수) · until: "HH:MM"(오늘, 지났으면 내일) · "10m"·"2h"(지금부터) · ""(그만할 때까지) · act "stop" = 그만
pub fn from_ai(answer: &str, now: &DateTime<Local>) -> Option<(Req, String)> {
    let mut found = None;
    let mut keep = Vec::new();
    for line in answer.lines() {
        let l = line.trim().trim_matches('`').trim();
        if found.is_none() {
            if let Some(rest) = l.strip_prefix("[움직임]").or_else(|| l.strip_prefix("[MOVE]")) {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(rest.trim()) {
                    let act = v["act"].as_str().unwrap_or("").trim().to_lowercase();
                    if act == "stop" {
                        found = Some(Req::Stop);
                        continue;
                    }
                    if ACTS.contains(&act.as_str()) {
                        let a = v["area"].as_str().unwrap_or("").trim().to_lowercase();
                        let area = if AREAS.contains(&a.as_str()) { a } else if matches!(act.as_str(), "sleep" | "stay" | "dance") { "here".into() } else { "all".into() };
                        let until = until_of(v["until"].as_str().unwrap_or(""), now);
                        let bar = match v["bar"].as_str().unwrap_or("") {
                            b @ ("lr" | "rl") if until.is_some() && matches!(act.as_str(), "run" | "walk") => b.to_owned(),
                            _ => String::new(),
                        };
                        let area = if bar.is_empty() { area } else { "all".into() };
                        found = Some(Req::Set { until, act, area, bar });
                        continue;
                    }
                }
            }
        }
        keep.push(line);
    }
    let req = found?;
    Some((req, keep.join("\n").trim().to_owned()))
}

/// AI 가 적은 '까지' — "18:00" · "10m" · "2h" · "90s"
fn until_of(s: &str, now: &DateTime<Local>) -> Option<DateTime<Local>> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    if let Some((h, m)) = s.split_once(':') {
        let (h, m): (u32, u32) = (h.trim().parse().ok()?, m.trim().parse().ok()?);
        let mut at = Local.from_local_datetime(&now.date_naive().and_hms_opt(h % 24, m.min(59), 0)?).earliest()?;
        if at <= *now {
            at += chrono::Duration::days(1);
        }
        return Some(at);
    }
    let (n, unit) = s.split_at(s.find(|c: char| !c.is_ascii_digit())?);
    let n: i64 = n.parse().ok()?;
    let secs = match unit.trim() {
        "s" => Some(n),
        "m" => n.checked_mul(60),
        "h" => n.checked_mul(3600),
        _ => None,
    }
    .filter(|s| *s > 0)?;
    // 시각으로 셀 수 없는 큰 수는 '까지' 없음으로(더하다 넘치면 앱이 꺼짐)
    now.checked_add_signed(chrono::Duration::try_seconds(secs)?)
}

/// 동작 이름(사람 말)
pub fn act_ko(act: &str) -> &'static str {
    match act {
        "run" => "달리기",
        "walk" => "걸어 다니기",
        "fly" => "날아다니기",
        "sleep" => "자기",
        "stay" => "가만히 앉아 있기",
        "dance" => "춤추기",
        _ => "움직이기",
    }
}

/// 자리 이름(사람 말)
pub fn area_ko(area: &str) -> &'static str {
    match area {
        "all" => "화면 왼쪽 끝부터 오른쪽 끝까지",
        "left" => "화면 왼쪽에서",
        "middle" => "화면 가운데에서",
        "right" => "화면 오른쪽에서",
        "corner" => "가까운 구석에서",
        _ => "지금 자리에서",
    }
}

/// 이 펫이 가진 그림으로 할 동작(없으면 가장 가까운 것) → (할 동작, 바꿨으면 그 말)
/// 달리기는 걷기 그림을 빠르게(달리기 그림은 따로 없음), 날기 그림이 없으면 달리기로, 잠 그림이 없으면 눕기(쉬기), 춤이 없으면 기쁨·몸 흔들기
pub fn art_for(act: &str, moves: &[String]) -> (String, Option<String>) {
    let has = |m: &str| moves.iter().any(|x| x == m);
    match act {
        "fly" if !has("fly") && has("walk") => ("run".into(), Some("날기 그림이 없어서 대신 빠르게 달려".into())),
        "fly" if !has("fly") => ("stay".into(), Some("날기·걷기 그림이 없어서 제자리에 있어".into())),
        "run" | "walk" if !has("walk") => ("stay".into(), Some("걷기 그림이 없어서 제자리에 있어".into())),
        "dance" if !has("dance") => ("dance".into(), Some(if has("cheer") { "춤 그림이 없어서 대신 신나게 기뻐해".into() } else { "춤 그림이 없어서 대신 몸을 흔들어".into() })),
        "sleep" if !has("sleep") => ("sleep".into(), Some("잠 그림이 없어서 대신 누워 쉬어".into())),
        _ => (act.into(), None),
    }
}

/// 언제까지(사람 말)
pub fn until_ko(until: i64, now: &DateTime<Local>) -> String {
    match Local.timestamp_opt(until, 0).single().filter(|_| until > 0) {
        Some(t) => format!("{}까지", crate::remind::when_ko(&t, now)),
        None => "그만하라고 할 때까지".into(),
    }
}

/// 걸린 시간 글 — "1시간" · "30분" · "1시간 30분" · 1분 안이면 초
pub fn dur_ko(secs: i64) -> String {
    let ko = crate::lang::ui() == "ko";
    if secs < 60 {
        return if ko { format!("{}초", secs.max(1)) } else { format!("{} sec", secs.max(1)) };
    }
    let m = (secs + 30) / 60;
    let (h, mm) = (m / 60, m % 60);
    match (ko, h, mm) {
        (true, 0, _) => format!("{mm}분"),
        (true, _, 0) => format!("{h}시간"),
        (true, _, _) => format!("{h}시간 {mm}분"),
        (false, 0, _) => format!("{mm} min"),
        (false, _, 0) => format!("{h} h"),
        (false, _, _) => format!("{h} h {mm} min"),
    }
}

/// 시각 "10:52"
fn hm(ts: i64) -> String {
    Local.timestamp_opt(ts, 0).single().map(|t| t.format("%H:%M").to_string()).unwrap_or_default()
}

/// 타임바 한 줄 — "10:52부터 11:52까지 왼쪽 끝에서 오른쪽 끝까지 달리기"(AI 확인 글·로그)
pub fn bar_line(o: &Order) -> String {
    let way = if o.bar == "rl" { "오른쪽 끝에서 왼쪽 끝까지" } else { "왼쪽 끝에서 오른쪽 끝까지" };
    format!("{}부터 {}까지 {way} {}", hm(o.since), hm(o.until), act_ko(&o.act))
}

/// 타임바가 끝났을 때 펫이 하는 말 — "1시간 다 달렸어요!"(걸린 시간은 실제 값). 때가 한참 지난 뒤(앱이 꺼져 있었음)면 None
pub fn bar_done_say(o: &Order, now: i64) -> Option<String> {
    if o.bar.is_empty() || o.until <= o.since || now - o.until > 120 {
        return None;
    }
    let d = dur_ko(o.until - o.since);
    Some(if crate::lang::ui() == "ko" {
        format!("{d} 다 {}!", if o.act == "walk" { "걸었어요" } else { "달렸어요" })
    } else {
        format!("Finished {} for {d}!", if o.act == "walk" { "walking" } else { "running" })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Timelike;

    /// 뒤죽박죽 글에도 멈추지 않음
    #[test]
    fn odd_text() {
        crate::oddtext::each(|s| {
            parse(s, &now());
            from_ai(s, &now());
            from_ai(&format!("[움직임] {{\"act\":\"run\",\"bar\":\"lr\",\"until\":{}}}", serde_json::json!(s)), &now());
        });
    }

    fn now() -> DateTime<Local> {
        Local.with_ymd_and_hms(2026, 12, 17, 10, 0, 0).unwrap()
    }
    fn set(t: &str) -> (String, String, Option<DateTime<Local>>) {
        match parse(t, &now()) {
            Some(Req::Set { act, area, until, .. }) => (act, area, until),
            o => panic!("{t:?} → {o:?}"),
        }
    }

    #[test]
    fn order_examples() {
        // 기본 예문
        let (act, area, until) = set("너는 오늘 왼쪽부터 오른쪽까지 오후6시까지 달려");
        assert_eq!((act.as_str(), area.as_str()), ("run", "all"));
        assert_eq!(until.map(|t| (t.hour(), t.minute(), t.date_naive() == now().date_naive())), Some((18, 0, true)));
        let (act, area, until) = set("계속 날라다녀라");
        assert_eq!((act.as_str(), area.as_str(), until), ("fly", "all", None));
        assert_eq!(set("계속 날아다녀").0, "fly");
        assert_eq!(parse("그만", &now()), Some(Req::Stop));
        assert_eq!(parse("멈춰!", &now()), Some(Req::Stop));
        assert_eq!(parse("이제 그만 날아", &now()), Some(Req::Stop));
        assert_eq!(parse("이제 평소대로 해", &now()), Some(Req::Stop));
        assert_eq!(parse("루키야 멈춰", &now()), Some(Req::Stop));
        assert_eq!(parse("그만해요~", &now()), Some(Req::Stop));
        assert_eq!(set("이제 자요").0, "sleep");
        assert_eq!(set("왼쪽으로 걸어라").0, "walk");
        let (act, area, _) = set("구석에서 자");
        assert_eq!((act.as_str(), area.as_str()), ("sleep", "corner"));
        let (act, area, until) = set("10분 동안 앉아 있어");
        assert_eq!((act.as_str(), area.as_str()), ("stay", "here"));
        assert_eq!(until, Some(now() + chrono::Duration::minutes(10)));
        assert_eq!(set("왼쪽에서 걸어 다녀").1, "left");
        assert_eq!(set("가운데서 춤춰 봐").0, "dance");
        assert_eq!(set("30분 동안 오른쪽에서 뛰어 다녀").1, "right");
        assert_eq!(set("날아!").0, "fly");
        assert_eq!(set("1시간 동안 낮잠 자").0, "sleep");
    }

    #[test]
    fn order_not_chat() {
        // 대화·알림·묻는 말은 움직임이 아님
        for t in [
            "오늘 3시에 회의 있다고 알려줘",
            "6시에 산책 가자고 알려 줘",
            "나 오늘 달려야 돼",
            "같이 가자",
            "어제 너무 피곤해서 일찍 잤어",
            "날 수 있어?",
            "비행기 타고 날아서 갔어",
            "회의 자료 정리해 줘",
            "자고 싶다",
            "메일 좀 확인해 줘",
            "그만두는 게 나을까? 회사 일 때문에 고민이 많아서 길게 얘기해 보고 싶어",
            "자료 찾아 줘",
            "날씨 어때?",
            "자주 놀러 와",
            "자, 이제 시작하자",
            "전화 좀 걸어 줘",
            "그만 웃겨 ㅋㅋ",
            "고민 그만하고 싶어",
        ] {
            assert_eq!(parse(t, &now()), None, "{t}");
        }
    }

    #[test]
    fn order_from_ai() {
        let a = "알겠어요! 왼쪽에서 달릴게요.\n[움직임] {\"act\":\"run\",\"area\":\"left\",\"until\":\"18:00\"}";
        let (req, rest) = from_ai(a, &now()).unwrap();
        assert_eq!(rest, "알겠어요! 왼쪽에서 달릴게요.");
        match req {
            Req::Set { act, area, until, .. } => {
                assert_eq!((act.as_str(), area.as_str()), ("run", "left"));
                assert_eq!(until.map(|t| t.hour()), Some(18));
            }
            _ => panic!(),
        }
        let (req, _) = from_ai("좋아\n`[움직임] {\"act\":\"fly\",\"until\":\"10m\"}`", &now()).unwrap();
        assert_eq!(req, Req::Set { act: "fly".into(), area: "all".into(), until: Some(now() + chrono::Duration::minutes(10)), bar: String::new() });
        assert_eq!(from_ai("그만할게\n[움직임] {\"act\":\"stop\"}", &now()).unwrap().0, Req::Stop);
        assert!(from_ai("그냥 대답", &now()).is_none());
        assert!(from_ai("[움직임] {\"act\":\"teleport\"}", &now()).is_none(), "모르는 동작은 안 함");
    }

    #[test]
    fn order_art() {
        let m = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(art_for("fly", &m(&["idle", "walk", "fly"])), ("fly".into(), None));
        assert_eq!(art_for("fly", &m(&["idle", "walk"])).0, "run");
        assert!(art_for("fly", &m(&["idle", "walk"])).1.is_some());
        assert_eq!(art_for("run", &m(&["idle", "walk"])), ("run".into(), None));
    }

    fn bar(t: &str) -> (String, String, Option<DateTime<Local>>, String) {
        match parse(t, &now()) {
            Some(Req::Set { act, area, until, bar }) => (act, area, until, bar),
            o => panic!("{t:?} → {o:?}"),
        }
    }

    #[test]
    fn order_timebar() {
        // "지금부터 한시간 동안 좌측에서 우측으로 달려" = 1시간 타임바
        let (act, area, until, b) = bar("팡키 너는 지금부터 한시간 동안 좌측에서 우측으로 달려");
        assert_eq!((act.as_str(), area.as_str(), b.as_str()), ("run", "all", "lr"));
        assert_eq!(until, Some(now() + chrono::Duration::hours(1)));
        let (_, _, until, b) = bar("1시간 동안 왼쪽에서 오른쪽으로 달려");
        assert_eq!((until, b.as_str()), (Some(now() + chrono::Duration::hours(1)), "lr"));
        // 시각까지 + 왼쪽부터 오른쪽까지
        let (act, _, until, b) = bar("오후 6시까지 왼쪽부터 오른쪽까지 달려");
        assert_eq!((act.as_str(), b.as_str()), ("run", "lr"));
        assert_eq!(until.map(|t| (t.hour(), t.minute())), Some((18, 0)));
        // 반대쪽·걷기
        let (act, _, until, b) = bar("30분 동안 오른쪽에서 왼쪽으로 걸어");
        assert_eq!((act.as_str(), b.as_str()), ("walk", "rl"));
        assert_eq!(until, Some(now() + chrono::Duration::minutes(30)));
        assert_eq!(bar("2시간 동안 우측 끝에서 좌측 끝까지 뛰어").3, "rl");
        assert_eq!(bar("1분 동안 왼쪽 끝부터 오른쪽 끝까지 달려").3, "lr");
        // 타임바가 아님: 시간이 없음 · 한쪽만 · 날기·잠 · 오른쪽 → 왼쪽 순서가 뒤섞인 말
        assert_eq!(bar("왼쪽에서 오른쪽으로 달려").3, "");
        assert_eq!(bar("10분 동안 왼쪽에서 달려").3, "");
        assert_eq!(bar("1시간 동안 왼쪽에서 오른쪽으로 날아다녀").3, "");
        assert_eq!(bar("계속 달려").3, "");
        assert_eq!(bar("10분 동안 오른쪽에서 뛰어 다녀").3, "");
    }

    #[test]
    fn order_timebar_say() {
        let o = Order { act: "run".into(), area: "all".into(), until: now().timestamp() + 3600, since: now().timestamp(), bar: "lr".into() };
        assert_eq!(bar_line(&o), "10:00부터 11:00까지 왼쪽 끝에서 오른쪽 끝까지 달리기");
        assert_eq!(bar_done_say(&o, o.until).as_deref(), Some("1시간 다 달렸어요!"));
        assert_eq!(bar_done_say(&o, o.until + 3000), None, "앱이 꺼져 있다 한참 뒤면 말하지 않음");
        assert_eq!(dur_ko(1800), "30분");
        assert_eq!(dur_ko(5400), "1시간 30분");
        assert_eq!(dur_ko(60), "1분");
        assert_eq!(dur_ko(8 * 3600 - 20), "8시간");
        let w = Order { act: "walk".into(), bar: "rl".into(), ..o.clone() };
        assert_eq!(bar_done_say(&w, w.until).as_deref(), Some("1시간 다 걸었어요!"));
        assert_eq!(bar_done_say(&Order { bar: String::new(), ..o }, 0), None);
    }

    /// AI 답에 적힌 '까지'가 아무리 커도 앱이 멈추지 않고 "그만할 때까지"로 봄
    #[test]
    fn huge_until_is_ignored() {
        for u in ["99999999999999h", "9223372036854775807m", "9223372036854775807s", "9000000000000000s", "99999999999999999999999s", "4294967296:99999999999"] {
            let a = format!("달릴게\n[움직임] {{\"act\":\"run\",\"until\":\"{u}\"}}");
            let (req, rest) = from_ai(&a, &now()).expect(u);
            assert_eq!(req, Req::Set { act: "run".into(), area: "all".into(), until: None, bar: String::new() }, "{u}");
            assert_eq!(rest, "달릴게");
        }
    }
}
