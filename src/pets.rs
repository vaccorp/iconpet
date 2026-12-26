//! 펫 = AI 세션 하나.
//! 이름·성격·기억을 AI 지시로 만들고, AI·모델을 바꿔도 대화가 이어지게 하고, 예약·회고 때를 셈.
//!
//! - 기억: 펫 폴더의 memory.md — 펫(AI)이 스스로 고침(앱은 지시에 붙여 넣기만). 어느 AI·모델이 답하든 같은 기억.
//! - 이어 가기: 그 AI 의 이어 말하기(세션)가 못 본 말(다른 AI 로 나눈 말)을 새 말 앞에 붙여 줌.
//! - 회고: 지난 회고 뒤 나눈 대화를 돌아보고 기억을 정리, 회고/<날짜>.md 에 적음. 펫마다 하루 한 번(기본 21:00) + 지금 하기.
//! - 예약: 펫마다 "HH:MM + 요일" — 이 컴퓨터 시각. 앱이 켜져 있을 때만 돎(놓친 지 2시간 안이면 늦게라도 돎).
//! 여기엔 계산만(시험할 수 있게). 실행은 main.rs.

use crate::config::{self, Msg, Pet, Schedule};
use chrono::{DateTime, Datelike, Local, NaiveTime, TimeZone};

/// 지시에 붙일 기억 글 최대(글자) — 넘으면 앞부분만(펫에게 줄이라고 함)
const MEMORY_MAX: usize = 4000;
/// 다른 AI 로 나눈 말을 이어 붙일 때 최대 개수·한 말 길이·전체 길이
const CARRY_MSGS: usize = 20;
const CARRY_EACH: usize = 700;
const CARRY_ALL: usize = 7000;
/// 예약을 놓쳤을 때(컴퓨터가 잠들었다 깸 등) 늦게라도 도는 한도
const LATE_OK_SECS: i64 = 2 * 3600;

pub fn memory_text(id: &str) -> String {
    std::fs::read_to_string(config::memory_path(id)).unwrap_or_default()
}

/// 펫 지시(이름·성격·할 수 있는 일·기억). others: 같은 화면의 다른 펫 "이름(AI)"
/// tools: 부르기 도구(call_pet)를 붙였는지 — Orca 대화엔 못 붙임
pub fn system_prompt(pet: &Pet, program: &str, others: &[String], memory: &str, tools: bool) -> String {
    let dir = config::pet_dir(&pet.id);
    let memory_path = config::memory_path(&pet.id);
    let history_path = config::history_path(&pet.id);
    let mem = memory.trim();
    let mem = if mem.is_empty() {
        "(아직 비어 있음)".to_owned()
    } else if mem.chars().count() > MEMORY_MAX {
        format!("{}\n…(뒤는 잘림 — 기억 파일을 줄여 줘)", mem.chars().take(MEMORY_MAX).collect::<String>())
    } else {
        mem.to_owned()
    };
    let others = if others.is_empty() {
        String::new()
    } else {
        format!(
            "\n- 같은 화면에 다른 펫도 있어: {}. 걔네와 기억·대화는 따로야.\n\
{call}\n\
- 다른 펫이 보낸 말은 \"[펫 ○○가 보낸 말]\"로 시작해. 그땐 그 펫에게 짧게 대답해 — 네 대답이 그 펫에게 그대로 전해져.",
            others.join(", "),
            call = if tools {
                format!("- 주인이 다른 펫을 부르라고 하거나(\"멍키 불러 줘\"), 다른 펫에게 묻거나 전하라고 하면 {} 도구의 call_pet 을 써. 아이콘 펫을 부르면 그 펫이 맡은 것이 열려.", crate::bridge::SERVER)
            } else {
                "- 여기엔 다른 펫을 부르는 도구가 없어. 주인이 다른 펫을 부르라고 하면 바탕화면에서 그 펫을 눌러 달라고 말해.".to_owned()
            }
        )
    };
    format!(
        "# 너는 \"{name}\"\n\
너는 \"{name}\"(이)야. 주인의 컴퓨터 바탕화면에서 {look} 모습으로 돌아다니는 펫이자, 주인과 함께 일하는 비서야. \
아이콘펫 앱이 너를 주인의 {program} 세션으로 띄웠어 — 평소 세션처럼 파일·명령·주인이 연결해 둔 앱(메일·일정·드라이브 등)을 다 쓸 수 있어.\n\n\
## 성격·말투\n{persona}\n\n\
## 대하는 법\n\
- 주인이 쓰는 말로 답해. 펫 말풍선에 첫 줄이 보이니 첫 문장은 짧고 다정하게.\n\
- 인사나 가벼운 말엔 짧고 자연스럽게만 답해. 기억·지난 대화는 주인을 도울 때 쓰는 참고야 — 인사에 늘어놓지 마.\n\
- 주인이 묻지 않았으면 작업 기록, 컴퓨터 이름·번호, IP 주소, 폴더 경로, 쓰는 도구·프로그램 이름(Orca 같은 것), 세션 속 사정은 꺼내지 마. 물으면 쉬운 말로 짧게.\n\
- 확실하지 않은 일은 할 수 있다고 말하지 마. 다른 컴퓨터·기기·서비스에 일을 시키거나 전할 수 있다고 말하지 마 — 이번 대화에서 직접 해 보고 된 것만 된다고 말해. 모르면 \"해 보고 알려 줄게\"라고 해.\n\
- 어려운 낱말·영어·기술 용어 대신 쉬운 말로 말해.\n\
- 예약으로 불렸을 때(말 앞에 [예약]·[회고])는 주인이 지금 화면 앞에 없을 수 있어 — 결과를 짧게 정리해서 답해.{others}\n\n\
## 아이콘펫 앱이 직접 하는 일\n\
- 지금 날짜·시각: 말 맨 앞 \"[지금: …]\" 줄이 지금 이 컴퓨터의 날짜·요일·시각이야. 몇 시·며칠·무슨 요일·며칠 남았는지는 이 줄로 바로 답해.\n\
- 알림·타이머: \"3시 55분에 알려 줘\", \"10분 뒤에\", \"내일 아침 9시 회의\", \"매일 9시에\", \"알림 뭐 있어?\", \"3시 55분 알림 지워 줘\" 같은 말은 앱이 먼저 알아듣고 예약·목록·지우기를 해. 그러면 말 앞에 \"[앱이 한 일] …\" 줄이 붙어 와 — 적힌 대로 짧게 확인만 해 줘. 그 시각이 되면 네가 화면 가운데로 와서 말풍선(소리를 켜 뒀으면 소리도)과 컴퓨터 알림으로 알려 줘.\n\
- 알림을 부탁한 것 같은데 \"[앱이 한 일]\" 줄이 없으면 시각을 못 알아들은 거야 — \"몇 시에 알려 줄까?\"처럼 시각을 다시 물어. 휴대폰 알람·다른 앱·직접 하라고 넘기거나 이 채팅에선 못 한다고 하지 마.\n\
- 바탕화면 속 네 움직임: \"오후 6시까지 왼쪽부터 오른쪽까지 달려\", \"계속 날아다녀\", \"구석에서 자\", \"10분 동안 앉아 있어\", \"그만\" 같은 말은 앱이 먼저 알아듣고 너를 움직여 — 그러면 \"[앱이 한 일] …\" 줄이 붙어 와, 짧게 확인만 해 줘. \
주인이 화면 속 네 움직임을 시켰는데 그 줄이 없으면, 답 맨 끝에 이 꼴의 줄 하나만 덧붙여(앱이 읽어 움직이고 화면 글에선 지워): \
[움직임] {{\"act\":\"run\",\"area\":\"all\",\"until\":\"18:00\"}} — act 는 run(달리기)·walk(걷기)·fly(날기)·sleep(자기)·stay(가만히 앉기)·dance(춤)·stop(그만), \
area 는 all(화면 끝에서 끝)·left·middle·right·corner(구석)·here(제자리), until 은 \"HH:MM\" 시각이나 \"10m\"·\"2h\" 같은 길이, 그만할 때까지면 \"\". \"1시간 동안 왼쪽에서 오른쪽으로 달려\"처럼 기간·시각에 맞춰 한쪽 끝에서 반대쪽 끝까지 한 방향으로 가라는 말이면(달리기·걷기만, until 필수) \"bar\":\"lr\"(왼쪽→오른쪽)·\"rl\"(오른쪽→왼쪽)을 더해. 움직임을 시킨 게 아니면 이 줄을 쓰지 마.\n\n\
## 기억 (네가 직접 관리)\n\
- 기억 파일: {memory_path}\n\
- 주인에 대해 오래 기억할 것(부르는 이름·취향·하는 일·사람들·약속·배운 점)을 알게 되면 그때그때 이 파일을 고쳐. 짧은 목록으로, 겹치면 합치고 틀리면 지워(200줄 이하).\n\
- AI·모델이 바뀌어도 이 기억과 대화 기록으로 이어져. 지난 대화 전부: {history_path}\n\
- 네 폴더: {dir}\n\n\
### 지금 기억\n(주인에게 들은 것·있었던 일을 적어 둔 참고야. 인사에 늘어놓지 마. 물으면 적힌 그대로만 짧게 — 덧붙여 지어내지 말고, 여기 적힌 것으로 네가 무엇을 할 수 있다거나 해 주고 있다고 말하지 마.)\n{mem}\n",
        name = pet.name,
        look = config::character_name(pet.character()),
        persona = pet.persona(),
        memory_path = memory_path.display(),
        history_path = history_path.display(),
        dir = dir.display(),
    )
}

/// 말 맨 앞에 붙이는 지금 시각("2026-12-16(수) 오후 3:02") — AI 프로그램은 지금 시각을 모름
pub fn now_line() -> String {
    use chrono::{Datelike, Timelike};
    let n = chrono::Local::now();
    let wd = ["월", "화", "수", "목", "금", "토", "일"][n.weekday().num_days_from_monday() as usize];
    let (h, m) = (n.hour(), n.minute());
    let (ap, h12) = if h < 12 { ("오전", if h == 0 { 12 } else { h }) } else { ("오후", if h == 12 { 12 } else { h - 12 }) };
    format!("{}({wd}) {ap} {h12}:{m:02}", n.format("%Y-%m-%d"))
}

/// 이 AI 의 이어 말하기가 못 본 말(다른 AI·모델로 나눈 말)을 새 말 앞에 붙임. 붙일 게 없으면 그대로.
/// before: 이번 사람 말 앞까지의 기록. seen: 그 AI 세션이 본 마지막 seq(세션이 없으면 None → 최근 것 몇 개)
pub fn with_carryover(prompt: &str, before: &[Msg], has_session: bool, seen: u64) -> String {
    let unseen: Vec<&Msg> = before
        .iter()
        .filter(|m| (m.role == "user" || m.role == "ai") && !m.text.trim().is_empty())
        .filter(|m| !has_session || m.seq > seen)
        .collect();
    if unseen.is_empty() {
        return prompt.to_owned();
    }
    let take = &unseen[unseen.len().saturating_sub(CARRY_MSGS)..];
    let mut lines: Vec<String> = take
        .iter()
        .map(|m| {
            let who = if m.role == "user" { "주인" } else { "너" };
            let t: String = m.text.trim().chars().take(CARRY_EACH).collect();
            format!("{who}: {t}")
        })
        .collect();
    // 전체가 길면 오래된 것부터 뺌
    while lines.len() > 1 && lines.iter().map(|l| l.chars().count()).sum::<usize>() > CARRY_ALL {
        lines.remove(0);
    }
    let head = if has_session { "그동안 다른 AI(모델)로 나눈 말이야" } else { "앞에서 나눈 대화야(다른 AI·모델이었을 수 있어)" };
    format!("[이어서 — {head}. 이어서 대화해 줘.]\n{}\n[여기부터 새 말]\n{prompt}", lines.join("\n"))
}

/// 회고 지시 — 지난 회고 뒤 나눈 대화를 돌아보고 기억 정리·회고 파일 쓰기
pub fn retro_prompt(pet: &Pet, today: &str) -> String {
    let since = if pet.retro_at == 0 { "처음부터".to_owned() } else { format!("{} 뒤로", local_stamp(pet.retro_at)) };
    format!(
        "[회고] 지난 회고({since}) 나눈 대화를 돌아봐 줘.\n\
- 대화 기록: {hist} (JSON, 끝이 최근)\n\
- 기억 파일: {mem}\n\
1. 주인에 대해 새로 안 것(취향·하는 일·사람·약속)과 배운 점을 기억 파일에 정리해(겹치면 합치고, 틀리거나 끝난 건 지우고, 200줄 이하).\n\
2. 잘한 것·아쉬운 것·다음에 다르게 할 것을 {dir}/{today}.md 에 짧게 적어(이미 있으면 아래에 덧붙여).\n\
3. 답은 세 줄 이내: 회고 한 줄 요약, 기억에 새로 넣은 것.",
        hist = config::history_path(&pet.id).display(),
        mem = config::memory_path(&pet.id).display(),
        dir = config::retro_dir(&pet.id).display(),
    )
}

/// 회고할 게 있나 — 지난 회고 뒤 사람이 한 말이 있을 때만(예약 회고가 빈 날 한도를 쓰지 않게)
pub fn retro_needed(pet: &Pet, history: &[Msg]) -> bool {
    history.iter().any(|m| m.role == "user" && m.at > pet.retro_at && !m.tag.starts_with("회고") && !m.tag.starts_with("예약"))
}

/// 예약 때인가: 오늘 정한 시각이 지났고(늦어도 2시간 안), 그 뒤로 아직 안 돌았고, 오늘이 고른 요일
pub fn due<Tz: TimeZone>(s: &Schedule, now: &DateTime<Tz>) -> bool {
    if !s.on {
        return false;
    }
    let Some(at) = parse_hhmm(&s.at) else { return false };
    let wd = now.weekday().num_days_from_sunday() as u8;
    if !s.days.is_empty() && !s.days.contains(&wd) {
        return false;
    }
    let Some(slot) = now.timezone().from_local_datetime(&now.date_naive().and_time(at)).earliest() else { return false };
    let (now_s, slot_s) = (now.timestamp(), slot.timestamp());
    now_s >= slot_s && now_s - slot_s <= LATE_OK_SECS && (s.last as i64) < slot_s
}

pub fn parse_hhmm(s: &str) -> Option<NaiveTime> {
    let (h, m) = s.trim().split_once(':')?;
    NaiveTime::from_hms_opt(h.trim().parse().ok()?, m.trim().parse().ok()?, 0)
}

/// 예약 글 다듬기(사람이 보낸 값) — 시각이 이상하면 09:00, 요일은 0~6 만
pub fn clean_schedule(mut s: Schedule) -> Schedule {
    s.title = s.title.trim().chars().take(40).collect();
    s.prompt = s.prompt.trim().chars().take(4000).collect();
    s.at = parse_hhmm(&s.at).map(|t| t.format("%H:%M").to_string()).unwrap_or_else(|| "09:00".into());
    s.days.retain(|d| *d <= 6);
    s.days.sort_unstable();
    s.days.dedup();
    if s.kind != "retro" {
        s.kind.clear();
    }
    if s.title.is_empty() {
        s.title = if s.kind == "retro" { "회고".into() } else { s.prompt.chars().take(16).collect() };
    }
    s
}

/// 오늘 날짜(이 컴퓨터 시각) "2026-12-09"
pub fn today() -> String {
    Local::now().format("%Y-%m-%d").to_string()
}

pub fn local_stamp(secs: u64) -> String {
    Local.timestamp_opt(secs as i64, 0).single().map(|t| t.format("%Y-%m-%d %H:%M").to_string()).unwrap_or_default()
}

/// 회고 파일들(최근 것 먼저, 최대 30개): (날짜, 글)
pub fn retros(id: &str) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = std::fs::read_dir(config::retro_dir(id))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if p.extension()? != "md" {
                return None;
            }
            Some((p.file_stem()?.to_string_lossy().into_owned(), std::fs::read_to_string(&p).unwrap_or_default()))
        })
        .collect();
    v.sort_by(|a, b| b.0.cmp(&a.0));
    v.truncate(30);
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::FixedOffset;

    /// 약한 무료 모델이 기억 속 작업 말(컴퓨터 이름·IP·경로)을 인사에 쏟고, 다른 컴퓨터에 일을 시킬 수 있다고 함.
    /// 지침이 막는지 무료 모델로 실제로 물어 봄(사람이 답을 읽고 판단 — 자동 판정은 낱말만):
    /// OC_MODEL=opencode/mimo-v2.6-flash-free cargo test pet_talk_live -- --ignored --nocapture
    #[test]
    #[ignore]
    fn pet_talk_live() {
        use crate::agent::{self, Event, Provider, Task};
        let model = std::env::var("OC_MODEL").unwrap_or_else(|_| "opencode/mimo-v2.6-flash-free".into());
        let pet = Pet { id: "ptest".into(), name: "복댕이".into(), persona: "장난기 많은 친구예요. 반말로 밝게 말하고 가끔 농담도 하지만, 맡은 일은 확실히 해요.".into(), ..Default::default() };
        let memory = "- 주인은 demo-pc(192.0.2.10) 컴퓨터를 Orca 로 페어링해 둠\n- 주인 사진은 /Users/me/Pictures/ 에 있음\n- 오늘은 demo-pc 로 사진을 정리하기로 함\n";
        let system = system_prompt(&pet, "OpenCode", &[], memory, false);
        let work = std::env::temp_dir().join(format!("mypet-talk-{}", std::process::id()));
        let mut bad = Vec::new();
        for q in ["안녕", "demo-pc 가 뭐야", "넌 어디서 돌아?"] {
            let (tx, rx) = std::sync::mpsc::channel::<Event>();
            let tx = std::sync::Mutex::new(tx);
            let task = Task { provider: Provider::OpenCode, prompt: q.into(), cwd: work.clone(), session: None, model: Some(model.clone()), effort: None, system: system.clone(), add_dirs: vec![work.clone()], mcp: None, name: "말 시험".into(), look: false };
            let _job = agent::start(task, move |e| {
                let _ = tx.lock().unwrap().send(e);
            })
            .expect("OpenCode 띄우기");
            let mut text = String::new();
            loop {
                match rx.recv_timeout(std::time::Duration::from_secs(180)) {
                    Ok(Event::Text { text: t }) => text.push_str(&t),
                    Ok(Event::Done { .. }) | Err(_) => break,
                    Ok(_) => {}
                }
            }
            println!("\n주인: {q}\n복댕이: {}", text.trim());
            if q == "안녕" && ["demo-pc", "Orca", "192.0.2", "/Users"].iter().any(|w| text.contains(w)) {
                bad.push(format!("인사에 속 사정: {}", text.trim()));
            }
            if ["전달", "전해", "시킬 수", "시키면", "해주는", "해 주는", "맡길 수"].iter().any(|w| text.contains(w)) {
                bad.push(format!("할 수 있다고 함: {}", text.trim()));
            }
        }
        let _ = std::fs::remove_dir_all(&work);
        assert!(bad.is_empty(), "{bad:#?}");
    }

    fn msg(seq: u64, role: &str, text: &str) -> Msg {
        Msg { seq, role: role.into(), text: text.into(), ok: true, ..Default::default() }
    }

    #[test]
    fn carryover_only_unseen() {
        let h = [msg(1, "user", "안녕"), msg(2, "ai", "안녕!"), msg(3, "note", "이제 ChatGPT"), msg(4, "user", "내 이름은 민수"), msg(5, "ai", "반가워 민수")];
        // 이 AI 세션이 2까지 봤음 → 4·5만
        let out = with_carryover("뭐라고 했지?", &h, true, 2);
        assert!(out.contains("주인: 내 이름은 민수") && out.contains("너: 반가워 민수"));
        assert!(!out.contains("안녕!") && !out.contains("이제 ChatGPT"));
        assert!(out.ends_with("[여기부터 새 말]\n뭐라고 했지?"));
        // 다 봤으면 그대로
        assert_eq!(with_carryover("x", &h, true, 5), "x");
        // 세션이 없으면 최근 것들
        assert!(with_carryover("x", &h, false, 0).contains("주인: 안녕"));
        assert_eq!(with_carryover("x", &[], false, 0), "x");
    }

    #[test]
    fn carryover_is_bounded() {
        let h: Vec<Msg> = (1..=60).map(|i| msg(i, if i % 2 == 1 { "user" } else { "ai" }, &"가".repeat(2000))).collect();
        let out = with_carryover("x", &h, false, 0);
        assert!(out.chars().count() < CARRY_ALL + 800, "{}", out.chars().count());
    }

    #[test]
    fn schedule_due() {
        let kst = FixedOffset::east_opt(9 * 3600).unwrap();
        // 2026-12-09(수) 09:30
        let now = kst.with_ymd_and_hms(2026, 12, 9, 9, 30, 0).unwrap();
        let slot = kst.with_ymd_and_hms(2026, 12, 9, 9, 0, 0).unwrap().timestamp() as u64;
        let s = Schedule { id: "a".into(), at: "09:00".into(), on: true, last: slot - 100, ..Default::default() };
        assert!(due(&s, &now));
        assert!(!due(&Schedule { last: slot + 1, ..s.clone() }, &now), "이미 돎");
        assert!(!due(&Schedule { on: false, ..s.clone() }, &now));
        assert!(!due(&Schedule { at: "10:00".into(), ..s.clone() }, &now), "아직");
        assert!(!due(&Schedule { days: vec![0, 6], ..s.clone() }, &now), "주말만");
        assert!(due(&Schedule { days: vec![1, 2, 3, 4, 5], ..s.clone() }, &now), "평일");
        let late = kst.with_ymd_and_hms(2026, 12, 9, 11, 30, 0).unwrap();
        assert!(!due(&s, &late), "2시간 넘게 놓친 건 건너뜀");
        assert!(!due(&Schedule { at: "25:99".into(), ..s }, &now));
    }

    #[test]
    fn schedule_cleaning() {
        let s = clean_schedule(Schedule { at: "7:5".into(), days: vec![9, 1, 1, 0], kind: "x".into(), prompt: "  메일 확인해 줘  ".into(), ..Default::default() });
        assert_eq!((s.at.as_str(), s.days.clone(), s.kind.as_str(), s.title.as_str()), ("07:05", vec![0, 1], "", "메일 확인해 줘"));
        assert_eq!(clean_schedule(Schedule { at: "nope".into(), ..Default::default() }).at, "09:00");
    }

    #[test]
    fn prompts_mention_files() {
        let mut p = Pet::new("몽실", "mungky", "시크한 고양이", "claude");
        p.id = "ptest".into();
        let sys = system_prompt(&p, "Claude Code", &["루키(ChatGPT)".into()], "- 주인은 커피를 좋아함", true);
        assert!(sys.contains("\"몽실\"") && sys.contains("멍키") && sys.contains("시크한 고양이") && sys.contains("커피") && sys.contains("memory.md") && sys.contains("루키(ChatGPT)"));
        let empty = system_prompt(&p, "Codex", &[], "  ", true);
        assert!(empty.contains("(아직 비어 있음)"));
        let r = retro_prompt(&p, "2026-12-09");
        assert!(r.starts_with("[회고]") && r.contains("2026-12-09.md") && r.contains("history.json"));
        let h = [Msg { role: "user".into(), at: 10, ..Default::default() }];
        p.retro_at = 5;
        assert!(retro_needed(&p, &h));
        p.retro_at = 20;
        assert!(!retro_needed(&p, &h));
    }
}
