//! 붙여 둔 그림 도구(커넥터·MCP 서버)로 그림·영상 한 번(Claude·OpenCode).
//!
//! AI 에게는 그 그림 도구만 열고, 파일을 올리고 받는 일은 앱이 한다. 힉스필드는 쓰는 법을 앱이 알고 있어 여기서,
//! 다른 그림 도구는 어느 도구를 쓸지 AI 에게 먼저 고르게 해서(imagetool.rs) 한다.
//! 1. 참고 그림이 있으면 올릴 자리를 받게 함 — 파일 이름만 주고 그림 글은 다음에
//! 2. 앱이 그 자리에 파일을 올림
//! 3. 그림 글을 주고 만들게 함
//! 4. 도구가 준 결과 주소에서 앱이 받아 out.<꼴> 로 둠

use crate::agent::{self, Provider};
use crate::{imagetool, make, media, platform, update};
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicBool;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

pub struct Ask<'a> {
    pub video: bool,
    /// 참고 그림 — 작업 폴더 안 파일 이름
    pub refs: &'a [String],
    /// 앱이 정한 부탁(모델·설정, 참고 그림을 어떻게 쓰는지) — {tool} 자리에 만드는 도구 이름이 들어감
    pub task: &'a str,
    /// 그림 글(사진·묶음·사람에게서 온 글)
    pub prompt: &'a str,
    /// 도구가 없을 때 할 말
    pub hint: &'a str,
    /// Claude 의 모델(없으면 그 사람 기본)
    pub model: Option<&'a str>,
    pub secs: u64,
    /// 힉스필드의 모델을 정한 일 — 힉스필드가 안 되면 다른 그림 도구로 넘어가지 않음
    pub fixed: bool,
}

/// 못 했을 때 다른 그림 도구로 넘어가도 되나 — 이미 만들기 시작했을 수 있으면 넘어가지 않음(크레딧이 두 번 듦)
#[derive(Debug, PartialEq)]
pub(crate) enum Next {
    No,
    /// 한도 때문이라는 답이 있었음 — 잔액을 따로 물어 맞으면
    IfBroke,
    /// 만들기를 시키기 전에 그 도구를 못 쓰는 것을 앎
    Yes,
}

#[derive(Debug)]
pub(crate) struct Fail {
    pub why: String,
    pub next: Next,
}

impl From<String> for Fail {
    fn from(why: String) -> Self {
        Fail { why, next: Next::No }
    }
}

/// 그림·영상 한 번 → 작업 폴더의 out.<꼴>
pub fn draw(p: Provider, bin: &Path, work: &Path, ask: &Ask, stop: &AtomicBool) -> Result<(), String> {
    let mut list = servers(p, bin, ask, stop)?;
    list.retain(|s| s.higgsfield || !ask.fixed);
    let mut why = make::tool_why(p.label(), NO_TOOL, ask.hint);
    for (i, s) in list.iter().enumerate() {
        let r = if s.own() {
            imagetool::draw_own(bin, work, ask, stop)
        } else if s.higgsfield {
            draw_with(p, bin, work, &s.id, ask, stop)
        } else {
            imagetool::draw_with(p, bin, work, s, ask, stop)
        };
        let _ = std::fs::remove_file(work.join(PART));
        let Err(e) = r else { return Ok(()) };
        // 앞 도구의 한도 때문에 온 것이면, 이 도구를 못 쓰는 까닭보다 그 한도를 알림.
        // 붙인 도구가 있는 사람에게 OpenCode 의 것은 덤이라, 안 되면 붙인 도구의 까닭 그대로
        let keep = (make::why_quota(&why) && e.next == Next::Yes) || (i > 0 && s.own() && !make::why_stopped(&e.why));
        if !keep {
            why = e.why;
        }
        if i + 1 == list.len() || e.next == Next::No || (e.next == Next::IfBroke && !broke(p, bin, &s.id, stop)) {
            break;
        }
    }
    Err(why)
}

// ---------------------------------------------------------------- 어느 도구로

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Server {
    /// 도구 이름에 쓰는 서버 이름
    pub id: String,
    /// 사람에게 보이는 이름
    pub label: String,
    pub higgsfield: bool,
}

impl Server {
    /// OpenCode 가 본디 가진 그림 도구(agent::OPENCODE_DRAW) — 도구 서버가 아니라 이름이 비어 있음
    fn opencode() -> Self {
        Server { id: String::new(), label: Provider::OpenCode.label().to_owned(), higgsfield: false }
    }

    fn own(&self) -> bool {
        self.id.is_empty()
    }
}

pub(crate) const NO_TOOL: &str = "NO_IMAGE_TOOL";
const WHICH: &str = "Look at the tools of the connected tool servers. You cannot call them now, so do not try. Reply with exactly one line:\n\
- If a Higgsfield tool server is connected: HIGGSFIELD: followed by the full name of its generate_image tool.\n\
- Otherwise, if a connected tool server has a tool that makes a new picture: TOOL: followed by the full name of that tool, exactly as you see it. A tool that runs code, scripts or commands does not count, even if it could draw with them.\n";
/// OpenCode 에만 더 묻는 줄
const WHICH_OWN: &str = "- Otherwise, if you have a tool named exactly generate_image: TOOL: generate_image\n";

/// 써 볼 그림 도구 서버들, 힉스필드 먼저
fn servers(p: Provider, bin: &Path, ask: &Ask, stop: &AtomicBool) -> Result<Vec<Server>, String> {
    let to = |s: &agent::ImageServer| Server { id: agent::server_id(p, &s.name), label: s.label().to_owned(), higgsfield: s.higgsfield };
    let all = agent::image_servers(p, bin);
    let mut list: Vec<Server> = all.iter().filter(|s| s.higgsfield).map(to).collect();
    if !ask.fixed || !list.is_empty() {
        list.extend(all.iter().filter(|s| !s.higgsfield).map(to));
    }
    // OpenCode 가 본디 가진 그림 도구는 맨 뒤에
    let more = |mut list: Vec<Server>| {
        if p == Provider::OpenCode && !ask.fixed && !list.iter().any(Server::own) {
            list.push(Server::opencode());
        }
        list
    };
    if !list.is_empty() {
        return Ok(more(list));
    }
    // 이름으로는 못 알아보는 도구도 있음 — 빈 폴더에서 앱이 정한 물음만으로 확인
    static SEEN: OnceLock<Mutex<HashMap<PathBuf, (Instant, Server)>>> = OnceLock::new();
    let seen = SEEN.get_or_init(Default::default);
    if let Some((t, s)) = seen.lock().unwrap_or_else(|e| e.into_inner()).get(bin).cloned() {
        if t.elapsed() < Duration::from_secs(600) {
            return Ok(more(vec![s]));
        }
    }
    let desk = Desk::new("which");
    let say = format!("{WHICH}{}- Otherwise: {NO_TOOL}", if p == Provider::OpenCode { WHICH_OWN } else { "" });
    let t = talk_at(p, bin, &desk, "", agent::peek_args(p, &desk.0, None)?, &say, Some("sonnet"), 300, stop)?;
    let ids: Vec<String> = agent::tool_servers(p, bin).iter().map(|s| agent::server_id(p, &s.name)).collect();
    // "없음"은 적어 두지 않음 — 사람이 방금 붙인 도구를 바로 알아보게
    match read_which(p, &t.said, &ids) {
        Some(s) => {
            seen.lock().unwrap_or_else(|e| e.into_inner()).insert(bin.to_path_buf(), (Instant::now(), s.clone()));
            Ok(more(vec![s]))
        }
        None => Err(make::tool_why(p.label(), if t.said.trim().is_empty() { NO_TOOL } else { &t.said }, ask.hint)),
    }
}

/// WHICH 에 대한 답 읽기 — 도구의 전체 이름에서 서버 이름을. ids = 붙어 있는 서버들
fn read_which(p: Provider, said: &str, ids: &[String]) -> Option<Server> {
    let (higgsfield, rest) = match said.split_once("HIGGSFIELD:") {
        Some((_, r)) => (true, r),
        None => (false, said.split_once("TOOL:").filter(|_| !said.contains(NO_TOOL))?.1),
    };
    let name = rest.trim_start().split(|c: char| c.is_whitespace() || c == ',').next()?.trim_matches(|c: char| !c.is_ascii_alphanumeric());
    if p == Provider::OpenCode && !higgsfield && name == agent::OPENCODE_DRAW {
        return Some(Server::opencode());
    }
    let known = ids.iter().filter(|id| !id.is_empty() && name.starts_with(&agent::tool_prefix(p, id))).max_by_key(|id| id.len());
    let id = match known {
        Some(id) => id.as_str(),
        None if p == Provider::Claude => name.strip_prefix("mcp__")?.split_once("__")?.0,
        // OpenCode 의 도구 이름에는 서버 이름이 어디까지인지 표시가 없음
        None if higgsfield => name.strip_suffix("generate_image")?.trim_end_matches(|c: char| !c.is_ascii_alphanumeric()),
        None => return None,
    };
    let ok = !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'));
    ok.then(|| Server { id: id.to_owned(), label: id.to_owned(), higgsfield })
}

// ---------------------------------------------------------------- 그리기

const TAIL: &str = "Make exactly one output — no variations, no upscaling, nothing else — to keep the cost low. Do not ask questions. Wait until the job has finished (jobs_wait, as many times as needed). Do not download anything: the app that runs you downloads the result. Then reply with only the full URL of the finished result. If you have no such tool at all, reply exactly NO_IMAGE_TOOL. If the service says the credits or the limit ran out, reply LIMIT: followed by its message.";

fn draw_with(p: Provider, bin: &Path, work: &Path, id: &str, ask: &Ask, stop: &AtomicBool) -> Result<(), Fail> {
    let who = p.label();
    let mut ups: HashMap<String, Upload> = HashMap::new();
    for last in [false, true] {
        let left: Vec<&str> = ask.refs.iter().filter(|r| !ups.contains_key(*r)).map(String::as_str).collect();
        if left.is_empty() {
            break;
        }
        let say = format!(
            "Call the media_upload tool once for each of these file names, passing only that one file name each time: {}. Do not confirm them and do not call any other tool — the app that runs you uploads the files. Then reply DONE. If you have no such tool, reply exactly NO_IMAGE_TOOL.",
            left.join(", ")
        );
        let t = talk(p, bin, id, &["media_upload"], &say, Some("sonnet"), 300, stop)?;
        ups.extend(uploads(&t, &left));
        if last && ask.refs.iter().any(|r| !ups.contains_key(r)) {
            let said = t.calls.iter().rev().find(|c| c.failed).map_or(t.said.as_str(), |c| c.answer.as_str());
            return Err(Fail { why: make::tool_why(who, said, ask.hint), next: if t.calls.is_empty() { Next::Yes } else { Next::No } });
        }
    }
    let mut media = String::new();
    for r in ask.refs {
        let up = &ups[r];
        // 한 번은 다시 올려 봄. 사람이 멈춘 것은 그 말 그대로
        let kept = |e: String| if make::why_stopped(&e) { e } else { crate::lang::tf("참고 그림을 옮기지 못했어요: {e}", &[("e", &e)]) };
        put(work, r, up, stop).or_else(|e| if make::why_stopped(&e) { Err(e) } else { put(work, r, up, stop) }).map_err(kept)?;
        media += &format!("\n{r} = media_id {}", up.id);
    }
    if !media.is_empty() {
        media = format!("\n\nThe reference pictures are already uploaded:{media}\nFirst call media_confirm for them (type \"image\"), then pass these media_ids as the medias values.");
    }
    let make_tool = if ask.video { "generate_video" } else { "generate_image" };
    let mut tools = vec![make_tool, "jobs_wait", "job_display", "show_generation_by_ids", "models_explore"];
    if !ask.refs.is_empty() {
        tools.push("media_confirm");
    }
    let say = brief(ask, make_tool, &media, TAIL);
    let go = || talk(p, bin, id, &tools, &say, ask.model, ask.secs, stop);
    let mut t = go()?;
    // 커넥터가 늦게 붙으면 첫 부르기에 도구가 안 보일 때가 있음
    if t.calls.is_empty() && t.said.contains(NO_TOOL) {
        t = go()?;
    }
    let mut urls = results(&t, make_tool, &["media_confirm", "models_explore"]);
    urls.retain(|u| https(u));
    // 결과가 없거나, 온 주소가 요금·안내 쪽이면 도구나 AI 가 말한 까닭으로
    let out = t.calls.iter().any(ran_out);
    let bad = (urls.is_empty() || out || t.said.contains("LIMIT:") || t.said.contains(NO_TOOL))
        .then(|| Fail { why: make::tool_why(who, &t.said, ask.hint), next: if out { Next::IfBroke } else { Next::No } });
    receive(work, &urls, ask, &WAITS, bad, stop)
}

/// 앱이 정한 부탁 + 그림 글
pub(crate) fn brief(ask: &Ask, tool: &str, refs: &str, tail: &str) -> String {
    format!("{}{refs}\n\nThe prompt is the text between the two marker lines at the end.\n\n{tail}\n\n=====PROMPT=====\n{}\n=====PROMPT=====", ask.task.replace("{tool}", tool), ask.prompt)
}

/// 온 주소들에서 결과 받기. 이미 만든 것(크레딧이 듦)이니 잠깐 끊긴 것이면 다시 만들지 않고 더 받아 봄.
/// bad = 처음 한 번에 못 받으면 더 해 보지 않고 낼 까닭
pub(crate) fn receive(work: &Path, urls: &[String], ask: &Ask, waits: &[u64], mut bad: Option<Fail>, stop: &AtomicBool) -> Result<(), Fail> {
    let mut why = String::new();
    for wait in waits {
        nap(*wait, stop)?;
        let mut cut = false;
        for u in urls {
            match fetch(work, u, ask, stop) {
                Ok(None) => return Ok(()),
                Ok(Some(e)) => why = e,
                Err(e) if make::why_stopped(&e) => return Err(e.into()),
                Err(e) => (why, cut) = (e, true),
            }
        }
        if let Some(f) = bad.take() {
            return Err(f);
        }
        if !cut {
            break;
        }
    }
    Err(crate::lang::tf("만든 결과를 받지 못했어요: {e}", &[("e", &why)]).into())
}

/// 결과를 다시 받아 보기 전에 쉬는 초
pub(crate) const WAITS: [u64; 5] = if cfg!(test) { [0; 5] } else { [0, 5, 15, 30, 60] };

fn nap(secs: u64, stop: &AtomicBool) -> Result<(), String> {
    let until = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < until {
        if stop.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(make::stopped());
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    Ok(())
}

// ---------------------------------------------------------------- AI 한 번

/// 도구를 부른 것 하나 — tool 은 서버 이름을 뗀 이름
#[derive(Default)]
pub(crate) struct Call {
    pub tool: String,
    pub input: Value,
    pub answer: String,
    /// 답에 통째로 실려 온 그림(base64)
    pub pics: Vec<String>,
    /// 그림을 남길 자리라고 알려 준 것(OpenCode 가 본디 가진 그림 도구) — 확장자는 다 그린 뒤에 붙음
    pub saves: Option<String>,
    pub failed: bool,
}

#[derive(Default)]
pub(crate) struct Talk {
    pub calls: Vec<Call>,
    pub said: String,
    /// AI 에게 보인 도구 이름(Claude 만 알려 줌)
    pub shown: Vec<String>,
}

/// AI 를 부를 빈 폴더 — 다 쓰면 지움. 부를 때마다 새로: OpenCode 의 뒤쪽 서비스는 폴더마다 처음 읽은 도구 설정을 계속 씀
pub(crate) struct Desk(pub PathBuf);

impl Desk {
    pub fn new(tag: &str) -> Self {
        Desk(media::scratch(tag))
    }
}

impl Drop for Desk {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// 빈 폴더에서 정한 도구만 열고 한 번
#[allow(clippy::too_many_arguments)]
fn talk(p: Provider, bin: &Path, id: &str, tools: &[&str], say: &str, model: Option<&str>, secs: u64, stop: &AtomicBool) -> Result<Talk, String> {
    let desk = Desk::new("draw");
    let only = agent::only_args(p, &desk.0, id, tools)?;
    talk_at(p, bin, &desk, id, only, say, model, secs, stop)
}

/// 그 폴더에서 한 번 — only = 도구를 여닫는 인자(agent::only_args·peek_args)
#[allow(clippy::too_many_arguments)]
pub(crate) fn talk_at(p: Provider, bin: &Path, desk: &Desk, id: &str, only: Vec<String>, say: &str, model: Option<&str>, secs: u64, stop: &AtomicBool) -> Result<Talk, String> {
    let c = talk_cmd(p, bin, &desk.0, only, model);
    make::run_child_in(c, say, stop, Duration::from_secs(secs)).map(|(_, out, err)| read_talk(p, id, &out, &err))
}

fn talk_cmd(p: Provider, bin: &Path, desk: &Path, only: Vec<String>, model: Option<&str>) -> Command {
    let mut c = make::child(bin);
    if p == Provider::Claude {
        c.args(["-p", "--output-format", "stream-json", "--verbose"]);
        if let Some(m) = model {
            c.args(["--model", m]);
        }
        // 도구 답이 길면 Claude 가 파일로 돌리고 주소를 안 보여 줌
        c.env("MAX_MCP_OUTPUT_TOKENS", "200000");
        // 그 사람이 다른 일에 쓰려고 적어 둔 지침 파일은 그림과 상관없으니 싣지 않음
        c.env("CLAUDE_CODE_DISABLE_CLAUDE_MDS", "1");
    } else {
        c.args(["run", "--format", "json"]);
    }
    c.args(only).current_dir(desk);
    c
}

/// 줄마다 JSON 인 출력 → 부른 도구와 그 답, AI 의 끝말
fn read_talk(p: Provider, id: &str, out: &str, err: &str) -> Talk {
    let prefix = agent::tool_prefix(p, id);
    let bare = |n: &Value| {
        let n = n.as_str().unwrap_or("");
        n.strip_prefix(&prefix).unwrap_or(n).to_owned()
    };
    let mut calls: Vec<(String, Call)> = Vec::new();
    let mut said: Vec<String> = Vec::new();
    let mut plain: Vec<&str> = Vec::new();
    let mut shown: Vec<String> = Vec::new();
    for line in out.lines() {
        let Ok(v) = serde_json::from_str::<Value>(line.trim()) else {
            plain.push(line);
            continue;
        };
        match v["type"].as_str().unwrap_or("") {
            "system" => shown.extend(v["tools"].as_array().into_iter().flatten().map(bare)),
            "assistant" => {
                for c in v["message"]["content"].as_array().into_iter().flatten().filter(|c| c["type"] == "tool_use") {
                    calls.push((c["id"].as_str().unwrap_or("").to_owned(), Call { tool: bare(&c["name"]), input: c["input"].clone(), failed: true, ..Call::default() }));
                }
            }
            "user" => {
                for c in v["message"]["content"].as_array().into_iter().flatten().filter(|c| c["type"] == "tool_result") {
                    let Some((_, call)) = calls.iter_mut().find(|(i, _)| c["tool_use_id"] == i.as_str()) else { continue };
                    call.failed = c["is_error"] == true;
                    call.answer = match &c["content"] {
                        Value::String(s) => s.clone(),
                        l => l.as_array().into_iter().flatten().filter_map(|x| x["text"].as_str()).collect::<Vec<_>>().join("\n"),
                    };
                    pictures(&c["content"], &mut call.pics);
                }
            }
            "result" => said = vec![v["result"].as_str().unwrap_or("").to_owned()],
            "tool_use" => {
                let s = &v["part"]["state"];
                let answer = s["output"].as_str().or(s["error"].as_str()).unwrap_or("").to_owned();
                let mut pics = Vec::new();
                s.as_object().into_iter().flatten().filter(|(k, _)| *k != "input").for_each(|(_, v)| pictures(v, &mut pics));
                let saves = s["metadata"]["metadata"]["path"].as_str().or(s["metadata"]["path"].as_str()).map(str::to_owned);
                calls.push((String::new(), Call { tool: bare(&v["part"]["tool"]), input: s["input"].clone(), answer, pics, saves, failed: s["status"] == "error" }));
            }
            "text" => said.extend(v["part"]["text"].as_str().map(str::to_owned)),
            "error" => said.push(v["error"].to_string()),
            _ => {}
        }
    }
    let mut said = said.join("\n");
    if said.trim().is_empty() {
        plain.push(err);
        said = agent::no_color(&plain.join("\n"));
    }
    Talk { calls: calls.into_iter().map(|(_, c)| c).collect(), said, shown }
}

/// 답 속 그림(base64) — 그림 칸(꼴 이름 옆의 data·blob)이나 data: 주소
fn pictures(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::String(s) => out.extend(s.split("data:image/").skip(1).filter_map(|x| x.split_once(";base64,")).map(|(_, b)| b.split(|c: char| !(c.is_ascii_alphanumeric() || "+/=-_".contains(c))).next().unwrap_or("").to_owned())),
        Value::Array(a) => a.iter().for_each(|v| pictures(v, out)),
        Value::Object(o) => {
            let kind = ["media_type", "mimeType", "mime"].iter().find_map(|k| o.get(*k)?.as_str()).unwrap_or("");
            match ["data", "blob"].iter().find_map(|k| o.get(*k)?.as_str()) {
                Some(b) if kind.starts_with("image/") => out.push(b.to_owned()),
                _ => o.values().for_each(|v| pictures(v, out)),
            }
        }
        _ => {}
    }
}

/// 도구 답 속 JSON 들 — 답이 여러 덩어리면 덩어리마다, 앞뒤에 말이 붙어 있으면 그 안의 것
pub(crate) fn json_parts(answer: &str) -> Vec<Value> {
    let read = |s: &str| serde_json::from_str::<Value>(s.trim()).ok().filter(|v| v.is_object() || v.is_array());
    if let Some(v) = read(answer) {
        return vec![v];
    }
    // 여러 줄에 걸친 하나를 먼저 — 줄마다 보면 그 속의 한 줄만 읽힐 수 있음
    let whole = match (answer.find('{'), answer.rfind('}')) {
        (Some(a), Some(b)) if a < b => read(&answer[a..=b]),
        _ => None,
    };
    whole.map_or_else(|| answer.lines().filter_map(read).collect(), |v| vec![v])
}

/// 도구 답이 서비스의 한도·크레딧 말인가(일을 시작하지 못함)
fn ran_out(c: &Call) -> bool {
    let low = c.answer.to_lowercase();
    c.tool.starts_with("generate_") && !low.contains("job_id") && ["credit", "limit", "quota"].iter().any(|k| low.contains(k))
}

/// 정말 크레딧이 바닥인가 — 도구에 넣은 값이 틀려도 한도처럼 보이는 답이 올 수 있으니 잔액을 따로 봄
fn broke(p: Provider, bin: &Path, id: &str, stop: &AtomicBool) -> bool {
    // 그림 한 장도 못 만들 만큼
    const LOW: f64 = 5.0;
    let say = "Call the balance tool once and nothing else. Then reply DONE.";
    let Ok(t) = talk(p, bin, id, &["balance"], say, Some("sonnet"), 300, stop) else { return false };
    t.calls.iter().filter(|c| c.tool == "balance" && !c.failed).flat_map(|c| json_parts(&c.answer)).filter_map(|v| v["credits"].as_f64()).any(|n| n < LOW)
}

// ---------------------------------------------------------------- 올리기

#[derive(Debug, Clone, PartialEq)]
struct Upload {
    id: String,
    url: String,
    kind: String,
}

/// media_upload 의 답에서 파일마다 올릴 자리 — 답이나 부른 값에 적힌 파일 이름으로 짝지음
fn uploads(t: &Talk, names: &[&str]) -> HashMap<String, Upload> {
    let mut got = HashMap::new();
    for c in t.calls.iter().filter(|c| c.tool == "media_upload" && !c.failed) {
        for v in json_parts(&c.answer) {
            let one = std::slice::from_ref(&v);
            for (i, u) in v["uploads"].as_array().map_or(one, Vec::as_slice).iter().enumerate() {
                let (Some(id), Some(url)) = (u["media_id"].as_str(), u["upload_url"].as_str()) else { continue };
                if !https(url) || id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
                    continue;
                }
                let said = u.to_string();
                let asked = c.input["filename"].as_str().or(c.input["files"][i]["filename"].as_str()).unwrap_or("");
                let name = names.iter().find(|n| u["filename"] == **n || said.contains(&format!("@{n}"))).or_else(|| names.iter().find(|n| asked.rsplit(['/', '\\']).next() == Some(**n)));
                let Some(name) = name else { continue };
                let kind = u["content_type"].as_str().filter(|k| k.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '.' | '+' | '-'))).unwrap_or("application/octet-stream");
                got.insert((*name).to_owned(), Upload { id: id.to_owned(), url: url.to_owned(), kind: kind.to_owned() });
            }
        }
    }
    got
}

fn put(work: &Path, name: &str, up: &Upload, stop: &AtomicBool) -> Result<(), String> {
    // 파일은 이름만(일하는 폴더에서) — 폴더 이름의 한글이 명령줄에서 깨지지 않게
    curl(work, &["-X", "PUT", "-H", &format!("Content-Type: {}", up.kind), "--data-binary", &format!("@{name}"), &up.url], stop)
}

// ---------------------------------------------------------------- 받기

/// 받는 중 이름
const PART: &str = "out.part";

/// 앱이 바깥과 주고받는 주소는 https 만(시험은 이 컴퓨터 안에서만)
fn https(url: &str) -> bool {
    url.starts_with("https://") || (cfg!(test) && url.starts_with("http://127.0.0.1"))
}

/// 주소로 볼 것 — https 와, 이 컴퓨터나 같은 공유기 안을 가리키는 http(번호로 적힌 것).
/// 뒤엣것은 그 도구 서버도 가까이에서 돌 때만 씀(agent::server_near)
pub(crate) fn web(url: &str) -> bool {
    url.starts_with("https://") || (url.starts_with("http://") && near_url(url))
}

/// 이 컴퓨터나 같은 공유기 안을 가리키는 주소인가
pub(crate) fn near_url(url: &str) -> bool {
    url.split_once("://").is_some_and(|(_, r)| near(r.split(['/', '?', '#']).next().unwrap_or("")))
}

fn near(host: &str) -> bool {
    let name = host.rsplit_once(':').filter(|(_, port)| port.chars().all(|c| c.is_ascii_digit())).map_or(host, |(h, _)| h);
    name == "localhost" || name.parse::<std::net::Ipv4Addr>().is_ok_and(|ip| ip.is_loopback() || ip.is_private())
}

/// 도구 답에 온 결과 주소들, 먼저 받아 볼 것부터 — AI 가 끝말에 적은 것 → 결과 칸 → 나중 답.
/// 도구가 답한 것만 — AI 가 말로만 한 주소, 만드는 도구(make)에 넣은 주소, 도구가 답하기 전에 적어 보낸 주소는 결과가 아님.
/// aside = 결과를 답하지 않는 도구
pub(crate) fn results(t: &Talk, make: &str, aside: &[&str]) -> Vec<String> {
    let mut found: Vec<(bool, u8, usize, String)> = Vec::new();
    let told: Vec<&Call> = t.calls.iter().filter(|c| !aside.contains(&c.tool.as_str())).collect();
    for (n, c) in told.iter().rev().enumerate() {
        if c.failed {
            continue;
        }
        let mut here = Vec::new();
        json_parts(&c.answer).iter().for_each(|v| links(v, "", &mut here));
        if here.is_empty() {
            here.extend(c.answer.split(|c: char| c.is_whitespace() || "\"'<>()[]`".contains(c)).filter(|w| web(w)).map(|w| (2, w.trim_end_matches(['.', ',']).to_owned())));
        }
        found.extend(here.into_iter().map(|(rank, u)| (!t.said.contains(&u), rank, n, u)));
    }
    let sent: Vec<(&str, Vec<String>)> = told
        .iter()
        .rev()
        .map(|c| {
            let mut all = Vec::new();
            strings(&c.input, &mut all);
            (c.tool.as_str(), all)
        })
        .collect();
    // 그 주소를 처음 답한 부르기(n 은 뒤에서부터 센 차례)
    let mut first: HashMap<String, usize> = HashMap::new();
    for (_, _, n, u) in &found {
        first.entry(u.clone()).and_modify(|f| *f = (*f).max(*n)).or_insert(*n);
    }
    found.retain(|(.., u)| !sent.iter().enumerate().any(|(n, (tool, s))| (*tool == make || n >= first[u]) && s.iter().any(|s| s.contains(u.as_str()))));
    found.sort();
    let mut urls: Vec<String> = Vec::new();
    for (.., u) in found {
        if !urls.contains(&u) {
            urls.push(u);
        }
    }
    urls
}

/// JSON 속 글 모두
pub(crate) fn strings(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::String(s) => out.push(s.clone()),
        Value::Array(a) => a.iter().for_each(|v| strings(v, out)),
        Value::Object(o) => o.values().for_each(|v| strings(v, out)),
        _ => {}
    }
}

/// JSON 안에서 값이 통째로 주소인 것 — 보낸 값을 되돌려 적은 칸과 작은 그림은 빼고
fn links(v: &Value, key: &str, out: &mut Vec<(u8, String)>) {
    let k = key.to_ascii_lowercase();
    if matches!(k.as_str(), "params" | "medias" | "prompt" | "input" | "upload_url") || ["min", "thumb", "preview", "poster"].iter().any(|x| k.starts_with(x)) {
        return;
    }
    match v {
        Value::Object(o) => o.iter().for_each(|(k, v)| links(v, k, out)),
        Value::Array(a) => a.iter().for_each(|v| links(v, key, out)),
        Value::String(s) if web(s) && !s.contains(char::is_whitespace) => {
            let rank = match k.as_str() {
                "result_url" | "rawurl" | "raw_url" => 0,
                "url" => 1,
                _ => 2,
            };
            out.push((rank, s.clone()));
        }
        _ => {}
    }
}

/// 결과를 받아 그림·영상이 맞으면 out.<꼴> 로. Some = 받기는 했으나 그림·영상이 아님, Err = 못 받음
fn fetch(work: &Path, url: &str, ask: &Ask, stop: &AtomicBool) -> Result<Option<String>, String> {
    let video = ask.video;
    let part = work.join(PART);
    let _ = std::fs::remove_file(&part);
    curl(work, &["-L", "--retry", "2", "-o", PART, url], stop)?;
    let mut head = Vec::new();
    std::fs::File::open(&part).and_then(|f| std::io::Read::read_to_end(&mut std::io::Read::take(f, 32), &mut head)).map_err(|e| e.to_string())?;
    let ext = match media::sniff(&head) {
        Some(("mp4", _)) if video && !["avif", "heic", "mif1"].iter().any(|b| head.get(8..12) == Some(b.as_bytes())) => "mp4",
        None if video && head.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]) => "webm",
        Some((e @ ("png" | "jpg" | "webp"), _)) if !video => e,
        _ if video => return Ok(Some(crate::lang::t("영상 파일이 아니에요").into())),
        _ => return Ok(Some(crate::lang::t("그림 파일이 아니에요").into())),
    };
    // 넣은 참고 그림이 그대로 돌아온 것은 결과가 아님
    let same = |r: &String| std::fs::read(work.join(r)).is_ok_and(|b| std::fs::read(&part).is_ok_and(|p| p == b));
    if ask.refs.iter().any(same) {
        return Ok(Some(crate::lang::t("AI 가 그림 파일을 남기지 않았어요").into()));
    }
    std::fs::rename(&part, work.join(format!("out.{ext}"))).map(|()| None).map_err(|e| e.to_string())
}

/// 마지막 값이 주소
pub(crate) fn curl(work: &Path, args: &[&str], stop: &AtomicBool) -> Result<(), String> {
    let proto = if args.last().is_some_and(|u| u.starts_with("http://")) { "=http,https" } else { "=https" };
    let mut c = Command::new(update::curl());
    platform::prepare_child(&mut c);
    c.args(["-fsS", "--globoff", "--proto", proto, "--proto-redir", "=https", "--connect-timeout", "30", "--speed-limit", "1024", "--speed-time", "120"]).args(args).current_dir(work);
    let (ok, _, err) = make::run_child(c, stop, Duration::from_secs(20 * 60))?;
    if ok { Ok(()) } else { Err(err.trim().chars().take(200).collect()) }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[cfg(unix)]
    pub(crate) const PNG: &[u8] = b"\x89PNG\r\n\x1a\npretend";
    /// 그림 글 — 어느 부르기에 갔는지 알아보게 표시를 넣음
    #[cfg(unix)]
    pub(crate) const TEXT: &str = "a cat on a mat, PICTURE-TEXT";

    fn call(tool: &str, input: Value, answer: &str) -> Call {
        Call { tool: tool.into(), input, answer: answer.into(), ..Call::default() }
    }

    /// 뒤죽박죽 글에도 멈추지 않음
    #[test]
    fn odd_text() {
        crate::oddtext::each(|s| {
            for p in [Provider::Claude, Provider::OpenCode] {
                read_talk(p, s, s, s);
                for said in [s.to_owned(), format!("HIGGSFIELD:{s}"), format!("HIGGSFIELD: mcp__{s}generate_image"), format!("TOOL: mcp__{s}__x")] {
                    read_which(p, &said, &[s.to_owned()]);
                }
            }
            for a in [s.to_owned(), format!("{{{s}}}"), format!("https://{s}"), serde_json::json!({ "uploads": [{ "upload_url": s, "media_id": s, "content_type": s }], "url": s }).to_string()] {
                let t = Talk { calls: vec![call("media_upload", serde_json::json!({ "filename": s }), &a), call("jobs_wait", Value::Null, &a)], said: s.into(), ..Talk::default() };
                uploads(&t, &[s]);
                results(&t, s, &[]);
                ran_out(&t.calls[0]);
                web(&a);
                web(&format!("http://{s}"));
                pictures(&serde_json::json!({ "x": s, "mime": "image/png", "data": s, "y": [format!("data:image/{s};base64,{s}")] }), &mut Vec::new());
            }
        });
    }

    /// 여러 줄에 걸친 하나는 그 속의 한 줄로 읽히지 않음
    #[test]
    fn json_in_words() {
        let n = |s: &str| json_parts(s).iter().map(|v| v.to_string()).collect::<Vec<_>>();
        assert_eq!(n("```json\n{\"files\":[\n{\"name\":\"a\"},\n{\"name\":\"b\"}\n]}\n```"), [r#"{"files":[{"name":"a"},{"name":"b"}]}"#]);
        assert_eq!(n("Here:\n{\"a\":1}\n{\"b\":2}"), [r#"{"a":1}"#, r#"{"b":2}"#]);
        assert_eq!(n("ok {\"a\":1}. done"), [r#"{"a":1}"#]);
        assert!(n("no {json} here").is_empty());
    }

    #[test]
    fn which_answer() {
        let ids: Vec<String> = ["my", "my_art_studio", "notes"].iter().map(|s| s.to_string()).collect();
        let got = |p: Provider, said: &str| read_which(p, said, &ids).map(|s| (s.id, s.higgsfield));
        let is = |id: &str, hf: bool| Some((id.to_owned(), hf));
        assert_eq!(got(Provider::Claude, "HIGGSFIELD: mcp__claude_ai_Higgsfield__generate_image"), is("claude_ai_Higgsfield", true));
        assert_eq!(got(Provider::Claude, "Sure.\nHIGGSFIELD: `mcp__hf-2__generate_image`."), is("hf-2", true));
        assert_eq!(got(Provider::OpenCode, "HIGGSFIELD: my_hf_generate_image"), is("my", true), "붙어 있는 이름이 먼저");
        assert_eq!(got(Provider::OpenCode, "HIGGSFIELD: hf_generate_image"), is("hf", true));
        assert_eq!(got(Provider::OpenCode, "HIGGSFIELD: higgsfield.generate_image"), is("higgsfield", true));
        assert_eq!(got(Provider::Claude, "TOOL: mcp__pictures__make_one"), is("pictures", false));
        assert_eq!(got(Provider::Claude, "TOOL: `mcp__my_art_studio__text_to_image`"), is("my_art_studio", false));
        assert_eq!(got(Provider::OpenCode, "TOOL: my_art_studio_text_to_image"), is("my_art_studio", false));
        // 서버를 알 수 없는 이름·못 알아들은 답
        assert_eq!(got(Provider::OpenCode, "TOOL: `generate_image`"), is("", false), "OpenCode 가 본디 가진 것");
        assert_eq!(got(Provider::OpenCode, "TOOL: make_image"), None);
        assert_eq!(got(Provider::Claude, "TOOL: generate_image"), None);
        for s in ["NO_IMAGE_TOOL", "TOOL: NO_IMAGE_TOOL", "TOOL: comfyui", "", "HIGGSFIELD:", "HIGGSFIELD: generate_image", "HIGGSFIELD: mcp__a b__generate_image"] {
            assert_eq!(got(Provider::Claude, s), None, "{s}");
        }
    }

    /// 결과·올릴 자리로 여는 주소 — https, 또는 이 컴퓨터·같은 공유기 안
    #[test]
    fn places_we_open() {
        for u in ["https://a.example/x.png", "http://127.0.0.1:8188/view?filename=a.png", "http://localhost:8188/view", "http://10.0.2.2/x.png", "http://10.0.2.2:80"] {
            assert!(web(u), "{u}");
        }
        for u in ["http://a.example/x.png", "http://8.8.8.8/x", "http://localhost.example/x", "http://127.0.0.1@a.example/x", "http://", "file:///etc/hosts", "ftp://10.0.2.2/x"] {
            assert!(!web(u), "{u}");
        }
    }

    /// 파일 이름으로 짝지음 — 답의 차례가 바뀌어도, 이름이 부른 값에만 있어도
    #[test]
    fn upload_places() {
        let up = |n: u32, more: &str| format!(r#"{{"media_id":"id-{n}","upload_url":"https://u.example/{n}?s=a%2Fb","content_type":"image/png"{more}}}"#);
        let t = Talk {
            calls: vec![
                call("media_upload", serde_json::json!({ "files": [{ "filename": "b.png" }, { "filename": "a.png" }] }), &format!(r#"{{"uploads":[{},{}]}}"#, up(1, ""), up(2, r#","instructions":"curl --data-binary @a.png 'x'""#))),
                call("media_upload", serde_json::json!({ "filename": "c.jpg" }), &up(3, "")),
                call("media_upload", serde_json::json!({ "filename": "d.png" }), r#"{"media_id":"id 4","upload_url":"https://u.example/4"}"#),
                call("media_upload", serde_json::json!({ "filename": "e.png" }), r#"{"media_id":"id-5","upload_url":"file:///etc/x"}"#),
            ],
            said: "DONE".into(),
            ..Talk::default()
        };
        let got = uploads(&t, &["a.png", "b.png", "c.jpg", "d.png", "e.png"]);
        let ids: Vec<(&str, &str)> = ["a.png", "b.png", "c.jpg"].iter().map(|n| (*n, got[*n].id.as_str())).collect();
        assert_eq!(ids, [("a.png", "id-2"), ("b.png", "id-1"), ("c.jpg", "id-3")]);
        assert_eq!(got.len(), 3, "번호·주소가 이상한 것은 뺌");
    }

    /// 도구가 준 결과 주소만 — 참고 그림·작은 그림·AI 가 적어 보낸 주소·AI 가 말로만 한 주소는 빼고
    #[test]
    fn result_places() {
        let t = Talk {
            calls: vec![
                call("media_confirm", Value::Null, r#"{"url":"https://c.example/ref.png"}"#),
                call("generate_image", serde_json::json!({ "params": { "prompt": "see https://bad.example/a.png" } }), "Submitted. https://bad.example/a.png\nhttps://h.example/job/1."),
                call("jobs_wait", Value::Null, r#"Done: {"jobs":[{"result_url":"https://c.example/out.png?v=1&k=2","min_url":"https://c.example/min.webp","page":"https://h.example/p","params":{"medias":[{"url":"https://c.example/ref.png"}]}}]}"#),
                Call { failed: true, ..call("jobs_wait", Value::Null, r#"{"result_url":"https://c.example/no.png"}"#) },
            ],
            said: "https://other.example/x.png".into(),
            ..Talk::default()
        };
        let results = |t: &Talk| results(t, "generate_image", &["media_confirm"]);
        assert_eq!(results(&t), ["https://c.example/out.png?v=1&k=2", "https://h.example/p", "https://h.example/job/1"]);
        // 둘을 만들었으면 AI 가 고른 것부터
        let two = call("jobs_wait", Value::Null, r#"{"jobs":[{"result_url":"https://c.example/1.png"},{"result_url":"https://c.example/2.png"}]}"#);
        assert_eq!(results(&Talk { calls: vec![two], said: "https://c.example/2.png".into(), ..Talk::default() })[0], "https://c.example/2.png");
        // 도구가 답한 주소를 다음 도구에 넣어 확인한 것은 결과 그대로, 만드는 도구에 넣은 주소는 결과가 아님
        let out = r#"{"url":"https:\/\/c.example\/out.png"}"#;
        let look = serde_json::json!({ "url": "https://c.example/out.png" });
        assert_eq!(results(&Talk { calls: vec![call("media_generate", Value::Null, out), call("get_image", look.clone(), "ready")], ..Talk::default() }), ["https://c.example/out.png"]);
        assert!(results(&Talk { calls: vec![call("get_image", Value::Null, out), call("generate_image", look.clone(), out)], ..Talk::default() }).is_empty());
        assert!(results(&Talk { calls: vec![call("get_image", look, out)], ..Talk::default() }).is_empty());
        // 넣은 글을 되돌려 답하는 도구 — JSON 에서 다르게 적히는 글자가 있어도 넣은 주소로 알아봄
        let odd = r"https://c.example/a\b.png";
        assert!(results(&Talk { calls: vec![call("generate_image", serde_json::json!({ "prompt": format!("a cat {odd} end") }), &format!("Prompt was: a cat {odd} end"))], ..Talk::default() }).is_empty());
    }

    /// 이 컴퓨터 안 가짜 저장소 — PUT 은 받은 것을 적고(처음 한 번은 거절), POST /form 은 그대로 받고, GET /res/pic 은 그림, /res/late 는 세 번째부터 그림. 받은 요청을 돌려줌
    #[cfg(unix)]
    #[allow(clippy::type_complexity)]
    pub(crate) fn store() -> (String, std::sync::Arc<Mutex<Vec<(String, Vec<u8>)>>>) {
        use std::io::{BufRead, BufReader, Read, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        let got = std::sync::Arc::new(Mutex::new(Vec::new()));
        let log = got.clone();
        std::thread::spawn(move || {
            for s in l.incoming().flatten() {
                let mut r = BufReader::new(s);
                let mut head = String::new();
                while !head.ends_with("\r\n\r\n") && r.read_line(&mut head).unwrap_or(0) > 0 {}
                let len = head.lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:")?.trim().parse().ok()).unwrap_or(0);
                let mut body = vec![0u8; len];
                let _ = r.read_exact(&mut body);
                let what = head.split(" HTTP/").next().unwrap_or("").to_owned();
                let first = log.lock().unwrap().is_empty();
                let late = log.lock().unwrap().len() >= 2;
                let (code, send): (&str, &[u8]) = match what.as_str() {
                    w if w.starts_with("PUT /up/") => (if first { "503 Busy" } else { "200 OK" }, b""),
                    "GET /res/pic?a=1&b=2" => ("200 OK", PNG),
                    "POST /form" => ("200 OK", b""),
                    "GET /res/late" if late => ("200 OK", PNG),
                    _ => ("404 No", b""),
                };
                log.lock().unwrap().push((what, body));
                let _ = write!(r.get_mut(), "HTTP/1.1 {code}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", send.len()).and_then(|()| r.get_mut().write_all(send));
            }
        });
        (base, got)
    }

    /// 가짜 AI — 붙은 도구 목록(list)과, 부를 때마다 차례로 할 출력(says, @DESK@ 는 일하는 폴더). act-<번> 이 있으면 먼저 돌림.
    /// 받은 글은 say-<번>, 인자는 args-<번>, 도구 설정은 conf-<번> 으로 남김
    #[cfg(unix)]
    pub(crate) fn fake(tag: &str, list: &str, says: &[String]) -> (PathBuf, PathBuf) {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("mypet-hf-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let work = dir.join("일 1");
        std::fs::create_dir_all(&work).unwrap();
        let d = dir.display();
        std::fs::write(dir.join("list"), list).unwrap();
        for (i, s) in says.iter().enumerate() {
            std::fs::write(dir.join(format!("out-{i}")), s).unwrap();
        }
        let bin = dir.join("ai");
        std::fs::write(&bin, format!("#!/bin/sh\nif [ \"$1 $2\" = 'mcp list' ]; then cat '{d}/list'; exit 0; fi\nif [ \"$1 $2\" = 'debug config' ]; then cat '{d}/config'; exit 0; fi\nn=$(ls '{d}' | grep -c '^say-')\ncat > '{d}/say-'$n\nprintf '%s\\n' \"$@\" > '{d}/args-'$n\ncp opencode.json '{d}/conf-'$n 2>/dev/null\npwd > '{d}/at-'$n\nenv > '{d}/env-'$n\n[ -f '{d}/act-'$n ] && . '{d}/act-'$n\nsed \"s|@DESK@|$(pwd)|g\" '{d}/out-'$n 2>/dev/null\n")).unwrap();
        std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
        for (n, b) in [("photo.png", "사진"), ("guide.png", "뼈대")] {
            std::fs::write(work.join(n), b).unwrap();
        }
        (dir, bin)
    }

    /// 두 프로그램의 출력 꼴로 — 도구를 차례로 부르고 끝말
    #[cfg(unix)]
    pub(crate) fn lines(p: Provider, id: &str, calls: &[(&str, Value, Value)], said: &str) -> String {
        let mut out = String::new();
        for (i, (t, input, answer)) in calls.iter().enumerate() {
            let a = answer.as_str().map_or_else(|| answer.to_string(), str::to_owned);
            if p == Provider::Claude {
                out += &serde_json::json!({ "type": "assistant", "message": { "content": [{ "type": "text", "text": "…" }, { "type": "tool_use", "id": i.to_string(), "name": format!("mcp__{id}__{t}"), "input": input }] } }).to_string();
                out += "\n";
                out += &serde_json::json!({ "type": "user", "message": { "content": [{ "type": "tool_result", "tool_use_id": i.to_string(), "content": [{ "type": "text", "text": a }] }] } }).to_string();
            } else {
                out += &serde_json::json!({ "type": "tool_use", "part": { "tool": format!("{id}_{t}"), "state": { "status": "completed", "input": input, "output": a } } }).to_string();
            }
            out += "\n";
        }
        out + &if p == Provider::Claude { serde_json::json!({ "type": "result", "result": said }) } else { serde_json::json!({ "type": "text", "part": { "text": said } }) }.to_string() + "\n"
    }

    #[cfg(unix)]
    pub(crate) fn ask(refs: &[String]) -> Ask<'_> {
        Ask { video: false, refs, task: "Make ONE picture with the {tool} tool.", prompt: TEXT, hint: "", model: None, secs: 60, fixed: false }
    }

    /// 올리기 → 그리기 → 받기: 올리기를 맡은 AI 는 그림 글을 못 보고, 파일은 앱이 올리고 받음
    #[test]
    #[cfg(unix)]
    fn app_moves_the_files() {
        let stop = AtomicBool::new(false);
        let refs = ["photo.png".to_owned(), "guide.png".to_owned()];
        for (p, list, id) in [(Provider::Claude, "claude.ai Higgsfield: https://mcp.higgsfield.ai/mcp - ✔ Connected\n", "claude_ai_Higgsfield"), (Provider::OpenCode, "✓ my hf    connected\n    https://mcp.higgsfield.ai/mcp\n", "my_hf")] {
            let (base, got) = store();
            let place = |n: u32, f: &str| ("media_upload", serde_json::json!({ "filename": f }), serde_json::json!({ "uploads": [{ "media_id": format!("m-{n}"), "upload_url": format!("{base}/up/{n}?s=a%2Fb&x=[1]"), "content_type": "image/png" }] }));
            let done = serde_json::json!({ "all_terminal": true, "jobs": [{ "job_id": "j", "status": "completed", "result_url": format!("{base}/res/pic?a=1&b=2") }] });
            let says = [
                // 첫 부르기는 하나만 올릴 자리를 받음 — 남은 하나를 다시 부탁
                lines(p, id, &[place(1, "photo.png")], "DONE"),
                lines(p, id, &[place(2, "guide.png")], "DONE"),
                lines(p, id, &[("media_confirm", serde_json::json!({ "media_ids": ["m-1", "m-2"] }), serde_json::json!({ "ok": true })), ("generate_image", serde_json::json!({ "params": { "prompt": TEXT } }), serde_json::json!({ "job_id": "j" })), ("jobs_wait", Value::Null, done)], &format!("{base}/evil")),
            ];
            let (dir, bin) = fake(p.id(), list, &says);
            let work = dir.join("일 1");
            assert_eq!(draw(p, &bin, &work, &ask(&refs), &stop), Ok(()), "{}", p.label());
            assert_eq!(std::fs::read(work.join("out.png")).unwrap(), PNG);
            let say = |n: u32| std::fs::read_to_string(dir.join(format!("say-{n}"))).unwrap();
            assert!(!say(0).contains(TEXT) && say(0).contains("photo.png, guide.png"));
            assert!(!say(1).contains(TEXT) && say(1).contains(": guide.png."));
            assert!(say(2).contains(TEXT) && say(2).starts_with("Make ONE picture with the generate_image tool.") && say(2).contains("photo.png = media_id m-1") && say(2).contains("guide.png = media_id m-2"));
            assert!(!dir.join("say-3").exists());
            let log = got.lock().unwrap().clone();
            let whats: Vec<&str> = log.iter().map(|(w, _)| w.as_str()).collect();
            assert_eq!(whats, ["PUT /up/1?s=a%2Fb&x=[1]", "PUT /up/1?s=a%2Fb&x=[1]", "PUT /up/2?s=a%2Fb&x=[1]", "GET /res/pic?a=1&b=2"], "AI 가 말한 주소는 안 엶");
            assert_eq!((log[1].1.as_slice(), log[2].1.as_slice()), ("사진".as_bytes(), "뼈대".as_bytes()));
            if p == Provider::OpenCode {
                let conf = |n: u32| std::fs::read_to_string(dir.join(format!("conf-{n}"))).unwrap();
                assert!(conf(0).contains(r#""my_hf_media_upload":"allow""#) && !conf(0).contains("generate_image"));
                assert!(conf(2).contains(r#""my_hf_generate_image":"allow""#) && !conf(2).contains("media_upload"));
            }
            // 폴더는 부를 때마다 다르고, 그림 폴더에는 남는 것이 없음
            let at = |n: u32| std::fs::read_to_string(dir.join(format!("at-{n}"))).unwrap();
            assert!(at(0) != at(1) && at(1) != at(2) && at(0) != at(2));
            assert_eq!(std::fs::read_dir(&work).unwrap().count(), 3);
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    /// 다 만든 뒤 받기가 끊기면 다시 만들지 않고 같은 주소에서 더 받아 봄. 끝내 안 되면 받기 실패로
    #[test]
    #[cfg(unix)]
    fn fetches_again() {
        let stop = AtomicBool::new(false);
        let p = Provider::Claude;
        let hf = "claude.ai Higgsfield: https://mcp.higgsfield.ai/mcp - ✔ Connected\n";
        for (tag, path, tries) in [("late", "/res/late", 3), ("never", "/res/none", WAITS.len())] {
            let (base, got) = store();
            let done = serde_json::json!({ "jobs": [{ "status": "completed", "result_url": format!("{base}{path}") }] });
            let (dir, bin) = fake(tag, hf, &[lines(p, "claude_ai_Higgsfield", &[("jobs_wait", Value::Null, done)], "done")]);
            let r = draw(p, &bin, &dir.join("일 1"), &ask(&[]), &stop);
            assert_eq!(got.lock().unwrap().len(), tries, "{tag}");
            assert!(!dir.join("say-1").exists(), "AI 는 한 번만");
            match r {
                Ok(()) => assert_eq!(tag, "late"),
                Err(e) => assert!(tag == "never" && make::why_fetch(&e), "{e}"),
            }
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    /// 올리는 중에 멈추면 '실패'가 아니라 '멈췄어요' — 부른 쪽이 다른 AI 로 다시 그리지 않게
    #[test]
    #[cfg(unix)]
    fn stop_while_uploading() {
        // 받기만 하고 답하지 않는 저장소
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/up", l.local_addr().unwrap());
        let stop = std::sync::Arc::new(AtomicBool::new(false));
        let s = stop.clone();
        let hold = std::thread::spawn(move || {
            let c = l.accept();
            s.store(true, std::sync::atomic::Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(1500));
            drop(c);
            l.set_nonblocking(true).unwrap();
            l.accept().is_err()
        });
        let place = serde_json::json!({ "media_id": "m-1", "upload_url": url });
        let (dir, bin) = fake("stop", "higgsfield: https://mcp.higgsfield.ai/mcp - ✔ Connected\n", &[lines(Provider::Claude, "higgsfield", &[("media_upload", serde_json::json!({ "filename": "photo.png" }), place)], "DONE")]);
        let r = draw(Provider::Claude, &bin, &dir.join("일 1"), &ask(&["photo.png".to_owned()]), &stop);
        assert!(matches!(&r, Err(e) if make::why_stopped(e)), "{r:?}");
        assert!(hold.join().unwrap(), "멈춘 뒤 다시 올리지 않음");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 그림 글은 그릴 도구가 정해진 뒤에만 줌 · 다른 그림 도구로는 크레딧이 두 번 들지 않을 때만 넘어감
    #[test]
    #[cfg(unix)]
    fn next_tool() {
        let stop = AtomicBool::new(false);
        let p = Provider::Claude;
        let said = |s: &str| lines(p, "", &[], s);
        // 돌려줌: 결과, 부르기마다 그림 글을 줬는지, 첫 부르기가 일한 폴더
        let run = |tag: &str, list: &str, says: &[String], refs: &[String], fixed: bool| {
            let (dir, bin) = fake(tag, list, says);
            let r = draw(p, &bin, &dir.join("일 1"), &Ask { fixed, ..ask(refs) }, &stop);
            let told: Vec<bool> = (0..9).map_while(|n| std::fs::read_to_string(dir.join(format!("say-{n}"))).ok()).map(|s| s.contains(TEXT)).collect();
            let at = std::fs::read_to_string(dir.join("at-0")).unwrap_or_default();
            let _ = std::fs::remove_dir_all(&dir);
            (r, told, at)
        };
        let went = |tag: &str, list: &str, says: &[String], refs: &[String]| run(tag, list, says, refs, false);
        let why = |r: &Result<(), String>| r.clone().unwrap_err();
        // 목록이 비었으면 정한 물음 하나만, 작업 폴더 밖에서
        let (r, told, at) = went("none", "No MCP servers configured\n", &[said("NO_IMAGE_TOOL")], &[]);
        assert!(why(&r).contains("그림 도구가 없어요") && told == [false] && !at.contains("일 1"), "{r:?} {told:?} {at}");
        let (r, told, _) = went("login", "", &[said("Not logged in · Please run /login")], &[]);
        assert!(make::why_login(&why(&r)) && told == [false], "{r:?}");
        // 목록에서 못 알아본 도구는 물어서 찾고, 그 서버의 도구로 그림
        let (base, _got) = store();
        let kit = said(r#"{"make":"mcp__pictures__make_one","also":[],"refs":"none"}"#);
        let done = |id: &str| lines(p, id, &[("make_one", serde_json::json!({ "prompt": TEXT }), serde_json::json!(format!("Done {base}/res/pic?a=1&b=2")))], "done");
        let (r, told, _) = went("asked", "pictures: node p.js - ✔ Connected\n", &[said("TOOL: mcp__pictures__make_one"), kit.clone(), done("pictures")], &[]);
        assert!(r.is_ok() && told == [false, false, true], "{r:?} {told:?}");
        let refs = ["photo.png".to_owned()];
        let place = lines(p, "claude_ai_Higgsfield", &[("media_upload", serde_json::json!({ "filename": "photo.png" }), serde_json::json!({ "media_id": "m-1", "upload_url": format!("{base}/up/1") }))], "DONE");
        // 힉스필드의 한도가 잔액으로 확인되면 다른 도구로 — 말이나 다른 부르기의 답만으로는 넘어가지 않음
        let both = "claude.ai Higgsfield: https://mcp.higgsfield.ai/mcp - ✔ Connected\nflux: npx flux-mcp - ✔ Connected\n";
        let hf = "claude_ai_Higgsfield";
        let out = |answer: &str, said: &str| lines(p, hf, &[("generate_image", Value::Null, serde_json::json!(answer))], said);
        let purse = |n: f64| lines(p, hf, &[("balance", Value::Null, serde_json::json!({ "credits": n, "subscription_plan_type": "ultra" }))], "DONE");
        let kit = said(r#"{"make":"make_one","also":[],"refs":"path"}"#);
        let (r, told, _) = went("limit", both, &[out("Not enough credits", "LIMIT: Not enough credits"), purse(0.4), kit.clone(), done("flux")], &[]);
        assert!(r.is_ok() && told == [true, false, false, true], "{r:?} {told:?}");
        let (r, told, _) = went("odd", both, &[out("unknown model 'limit'", "NO_IMAGE_TOOL"), purse(100.0)], &[]);
        assert!(r.is_err() && told == [true, false], "{r:?} {told:?}");
        let (r, told, _) = went("mute", both, &[out("Not enough credits", "LIMIT: x"), said("credits: 0")], &[]);
        assert!(r.is_err() && told == [true, false], "잔액을 못 읽으면 넘어가지 않음");
        // 넘어간 도구가 이 일을 못 하는 것이면 까닭은 앞 도구의 한도로
        let (r, told, _) = went("both-out", both, &[place.clone(), out("Not enough credits", "LIMIT: Not enough credits"), purse(0.0), said(r#"{"make":"make_one","also":[],"refs":"none"}"#)], &refs);
        assert!(make::why_quota(&why(&r)) && told == [false, true, false, false], "{r:?} {told:?}");
        // 다른 도구가 없으면 잔액을 묻지 않고, 답에 요금 안내 주소가 있어도 까닭은 한도로
        let only = "claude.ai Higgsfield: https://mcp.higgsfield.ai/mcp - ✔ Connected\n";
        let (r, told, _) = went("price", only, &[out("Not enough credits. Top up at http://127.0.0.1:1/pricing", "LIMIT: Not enough credits")], &[]);
        assert!(make::why_quota(&why(&r)) && told == [true], "{r:?} {told:?}");
        // 힉스필드의 모델을 정한 일은 다른 도구로 하지 않음
        let (r, told, _) = run("fixed", both, &[out("Not enough credits", "LIMIT: Not enough credits"), purse(0.0)], &[], true);
        assert!(make::why_quota(&why(&r)) && told == [true], "{r:?} {told:?}");
        let (r, told, _) = run("fixed-none", "flux: npx flux-mcp - ✔ Connected\n", &[said("TOOL: mcp__flux__make_one")], &[], true);
        assert!(why(&r).contains("그림 도구가 없어요") && told == [false], "{r:?} {told:?}");
        let (r, told, _) = went("words", both, &[said("NO_IMAGE_TOOL"), said("NO_IMAGE_TOOL")], &[]);
        assert!(r.is_err() && told == [true, true]);
        // 올리기에서 도구가 안 보이면 그 커넥터는 못 쓰는 것
        let (r, told, _) = went("gone", both, &[said("NO_IMAGE_TOOL"), said("NO_IMAGE_TOOL"), kit, done("flux")], &["photo.png".to_owned()]);
        assert!(r.is_ok() && told == [false, false, false, true], "{r:?} {told:?}");
    }

    /// 진짜 프로그램과 붙여 둔 커넥터로 한 장(크레딧이 듦, HF_NO_REF=1 이면 참고 그림 없이, HF_BIN 은 부를 프로그램). HF_AI=claude|opencode cargo test live_draw -- --ignored --nocapture
    #[test]
    #[ignore]
    fn live_draw() {
        let p = std::env::var("HF_AI").ok().and_then(|s| Provider::from_id(&s)).expect("HF_AI");
        let bin = std::env::var_os("HF_BIN").map(PathBuf::from).or_else(|| agent::find(p)).expect("프로그램을 못 찾음");
        let work = std::env::temp_dir().join(format!("mypet-hflive-{}-{}", p.id(), std::process::id()));
        std::fs::create_dir_all(&work).unwrap();
        image::RgbaImage::from_fn(256, 256, |x, y| image::Rgba([x as u8, y as u8, 90, 255])).save(work.join("photo.png")).unwrap();
        let refs = if std::env::var_os("HF_NO_REF").is_some() { vec![] } else { vec!["photo.png".to_owned()] };
        let ask = Ask { video: false, refs: &refs, task: "Make ONE picture with the {tool} tool, using the reference picture if there is one, 1:1, 1k.", prompt: "A small red apple on a white table.", hint: "", model: Some("sonnet"), secs: 600, fixed: false };
        let r = draw(p, &bin, &work, &ask, &AtomicBool::new(false));
        let mut left: Vec<String> = std::fs::read_dir(&work).unwrap().flatten().map(|e| format!("{} {}", e.file_name().to_string_lossy(), e.metadata().map_or(0, |m| m.len()))).collect();
        left.sort();
        eprintln!("{} {r:?} {left:?}", bin.display());
        let _ = std::fs::remove_dir_all(&work);
        assert_eq!(r, Ok(()));
        assert!(left.len() == 2 && left[0].starts_with("out."), "{left:?}");
    }
}
