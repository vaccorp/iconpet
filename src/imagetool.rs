//! 앱이 쓰는 법을 미리 알지 못하는 그림 도구 서버(MCP)로 그림 한 장 — 힉스필드는 connector.rs.
//!
//! 서버마다 도구 이름도 참고 그림을 받는 법도 달라서, 그림 글을 주기 전에 AI 에게 도구 목록만 보여 주고 고르게 한다.
//! 1. 고르기: 만드는 도구 · 끝날 때까지 보는 도구 · 참고 그림을 넣는 길(이 서버의 도구가 보이기만 하고 불리지는 않음)
//! 2. 참고 그림을 먼저 올려야 하는 서버면 올리는 도구만 열어 올릴 자리를 받고, 파일은 앱이 올림
//! 3. 고른 도구만 열고 그림 글을 주어 만들게 함
//! 4. 앱이 결과를 가져옴 — 도구가 남긴 파일 · 도구가 답한 주소 · 답에 실려 온 그림

use crate::agent::{self, Provider};
use crate::config::log;
use crate::connector::{self, strings, Ask, Desk, Fail, Next, Server, Talk, NO_TOOL, WAITS};
use crate::{make, media};
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};

/// 고른 도구들 — 서버 이름을 뗀 이름
#[derive(Debug, Clone, PartialEq)]
struct Kit {
    make: String,
    also: Vec<String>,
    refs: Refs,
}

/// 참고 그림을 넣는 길
#[derive(Debug, Clone, PartialEq)]
enum Refs {
    /// 만드는 도구가 이 컴퓨터의 파일 자리를 받음
    Path,
    /// 이 도구로 먼저 올림
    Upload(String),
    No,
}

const TAIL: &str = "Make exactly one output — no variations, no upscaling, nothing else — to keep the cost low. Leave out settings the tool does not have. Do not ask questions. If the tool starts a job, wait until it has finished (check as many times as needed). Do not download or copy anything: the app that runs you picks up the result. Then reply with only the full file path or URL of the finished picture, exactly as the tool gave it. If you have no such tool at all, reply exactly NO_IMAGE_TOOL. If the service says the credits or the limit ran out, reply LIMIT: followed by its message.";

pub(crate) fn draw_with(p: Provider, bin: &Path, work: &Path, server: &Server, ask: &Ask, stop: &AtomicBool) -> Result<(), Fail> {
    let kit = choose(p, bin, server, ask, stop)?;
    let r = draw_kit(p, bin, work, server, &kit, ask, stop);
    // 잘못 고른 것일 수 있으니, 다음에는 다시 고르게
    if r.as_ref().is_err_and(|e| !(make::why_quota(&e.why) || make::why_stopped(&e.why) || make::why_login(&e.why) || make::why_fetch(&e.why))) {
        kits().lock().unwrap_or_else(|e| e.into_inner()).remove(&key(bin, server, ask));
    }
    r
}

/// 만들기를 시키기 전에 안 된 것 — 다음 도구로 넘어가도 됨(사람이 멈춘 것은 아님)
fn early(why: String) -> Fail {
    Fail { next: if make::why_stopped(&why) { Next::No } else { Next::Yes }, why }
}

fn draw_kit(p: Provider, bin: &Path, work: &Path, server: &Server, kit: &Kit, ask: &Ask, stop: &AtomicBool) -> Result<(), Fail> {
    let values = match &kit.refs {
        _ if ask.refs.is_empty() => Vec::new(),
        Refs::Path => Vec::new(),
        Refs::Upload(tool) => send_refs(p, bin, work, server, tool, ask, stop)?,
        Refs::No => return Err(early(crate::lang::tf(make::NO_REFS, &[("tool", &server.label)]))),
    };
    let tools: Vec<&str> = std::iter::once(&kit.make).chain(&kit.also).map(String::as_str).collect();
    let mut again = true;
    loop {
        let desk = Desk::new("draw");
        let mine: Vec<Vec<u8>> = ask.refs.iter().filter_map(|r| std::fs::read(work.join(r)).ok()).collect();
        let values = if values.is_empty() { lay(work, &desk, ask.refs)? } else { values.clone() };
        let given = if values.is_empty() { String::new() } else { format!("\n\nGive the reference pictures to the tool as these values, in this order:{}", values.iter().map(|(n, v)| format!("\n{n} = {v}")).collect::<String>()) };
        let since = SystemTime::now();
        let only = agent::only_args(p, &desk.0, &server.id, &tools)?;
        let t = connector::talk_at(p, bin, &desk, &server.id, only, &connector::brief(ask, &kit.make, &given, TAIL), ask.model, ask.secs, stop)?;
        // 늦게 붙는 서버는 첫 부르기에 도구가 안 보일 때가 있음
        if again && t.calls.is_empty() && t.said.contains(NO_TOOL) {
            again = false;
            continue;
        }
        let aside: Vec<&str> = kit.also.iter().map(String::as_str).filter(|n| words(n).iter().any(|w| ["upload", "import", "confirm"].contains(&w.as_str()))).collect();
        let mut urls = connector::results(&t, &kit.make, &aside);
        if urls.iter().any(|u| !u.starts_with("https://")) && !agent::server_near(p, bin, &server.id) {
            urls.retain(|u| u.starts_with("https://"));
        }
        return pick_up(p, work, &desk, &t, &urls, since, &mine, ask, stop);
    }
}

const OWN_TAIL: &str = "Call it exactly once and set nothing but the prompt and the reference pictures. The tool works in the background: after starting it, end your reply and wait to be told the result. Do not ask questions. When you are told that the picture is saved, reply with only its full file path. If you are told that it failed, reply with the reason you were given. If you have no such tool at all, reply exactly NO_IMAGE_TOOL. If the service says the credits or the limit ran out, reply LIMIT: followed by its message.";

/// OpenCode 가 본디 가진 그림 도구로 한 장 — 쓰는 법을 앱이 알고 있어 고르기가 없음. 그림은 OpenCode 가 제 임시 폴더에 남김
pub(crate) fn draw_own(bin: &Path, work: &Path, ask: &Ask, stop: &AtomicBool) -> Result<(), Fail> {
    let p = Provider::OpenCode;
    let desk = Desk::new("draw");
    let mine: Vec<Vec<u8>> = ask.refs.iter().filter_map(|r| std::fs::read(work.join(r)).ok()).collect();
    lay(work, &desk, ask.refs)?;
    let given = if ask.refs.is_empty() { String::new() } else { format!("\n\nThe reference pictures are files in the current folder. Give them to the tool by these names, in this order: {}", ask.refs.join(", ")) };
    let since = SystemTime::now();
    let only = agent::own_draw_args(&desk.0, ask.refs)?;
    let t = connector::talk_at(p, bin, &desk, "", only, &connector::brief(ask, agent::OPENCODE_DRAW, &given, OWN_TAIL), None, ask.secs, stop)?;
    pick_up(p, work, &desk, &t, &connector::results(&t, agent::OPENCODE_DRAW, &[]).into_iter().filter(|u| u.starts_with("https://")).collect::<Vec<_>>(), since, &mine, ask, stop)
}

// ---------------------------------------------------------------- 고르기

type Kits = Mutex<HashMap<(PathBuf, String, bool), (Instant, Kit)>>;

fn kits() -> &'static Kits {
    static KITS: OnceLock<Kits> = OnceLock::new();
    KITS.get_or_init(Default::default)
}

fn key(bin: &Path, server: &Server, ask: &Ask) -> (PathBuf, String, bool) {
    (bin.to_path_buf(), server.id.clone(), !ask.refs.is_empty())
}

/// 어느 도구를 쓸지 — 한 번 고른 것은 한 시간 그대로(펫 하나에 그림이 여러 장)
fn choose(p: Provider, bin: &Path, server: &Server, ask: &Ask, stop: &AtomicBool) -> Result<Kit, Fail> {
    let key = key(bin, server, ask);
    if let Some((t, k)) = kits().lock().unwrap_or_else(|e| e.into_inner()).get(&key) {
        if t.elapsed() < Duration::from_secs(3600) {
            return Ok(k.clone());
        }
    }
    let with = if ask.refs.is_empty() { String::new() } else { format!(", guided by {} reference picture(s) that are files on this computer", ask.refs.len()) };
    let say = format!(
        "Look at the tools of the connected tool server and their parameters. You cannot call them now, so do not try. An app wants to make ONE new picture from a text prompt{with}. Choose the tools for that and reply with exactly one line of JSON and nothing else:\n\
{{\"make\":\"tool that makes the picture\",\"also\":[\"tools needed afterwards\"],\"refs\":\"path\",\"upload\":\"\"}}\n\
- Write tool names exactly as you see them. If several tools can make a picture, choose the one that {}. A tool that runs code, scripts or commands does not count, even if it could draw with them.\n\
- also: only the tools needed to confirm uploaded pictures, to wait for the job, or to get the finished picture. Leave it empty if the make tool returns the finished picture by itself or gives its address: the app downloads it. Never list a tool that uploads, deletes, sends, publishes, or runs commands or scripts.\n\
- refs: \"path\" if the make tool takes local file paths (or file:// addresses) as reference or input pictures. \"upload\" if the pictures must first go through another tool of this server, one that takes a local file path or answers with an address to send a file to — put its name in upload. \"none\" if neither is possible, for example if it takes only web addresses or no pictures at all.\n\
- If no tool here can make a picture, reply exactly NO_IMAGE_TOOL.",
        if ask.refs.is_empty() { "needs only a text prompt" } else { "takes reference pictures" }
    );
    let others: Vec<String> = agent::tool_servers(p, bin).iter().map(|s| agent::server_id(p, &s.name)).collect();
    let mut why = String::new();
    for _ in 0..2 {
        let desk = Desk::new("which");
        let only = agent::peek_args(p, &desk.0, Some(&server.id)).map_err(early)?;
        let t = connector::talk_at(p, bin, &desk, &server.id, only, &say, Some("sonnet"), 300, stop).map_err(early)?;
        if let Some(k) = read_kit(p, &server.id, &others, &t) {
            log(format!("그림 도구 {}: {} {:?} {:?}", server.label, k.make, k.also, k.refs));
            // 참고 그림을 넣을 길이 없다는 답은 적어 두지 않음 — 도구를 바꾸고 다시 하면 바로 되게
            if ask.refs.is_empty() || k.refs != Refs::No {
                kits().lock().unwrap_or_else(|e| e.into_inner()).insert(key, (Instant::now(), k.clone()));
            }
            return Ok(k);
        }
        why = make::tool_why(p.label(), if t.said.trim().is_empty() || t.said.contains('{') { NO_TOOL } else { &t.said }, ask.hint);
        // 다시 물어도 같을 까닭
        if make::why_login(&why) || make::why_quota(&why) {
            break;
        }
    }
    Err(Fail { why, next: Next::Yes })
}

/// 고른 답 읽기 — 그 서버에 있는 도구만(Claude 는 보인 이름을 알려 줌), 그림과 상관없는 일을 하는 도구는 받지 않음.
/// others = 붙어 있는 서버들. art 와 art_files 처럼 이름 앞이 겹치면 긴 쪽의 도구도 art_ 로 시작하므로 가려냄
fn read_kit(p: Provider, id: &str, others: &[String], t: &Talk) -> Option<Kit> {
    let v = connector::json_parts(&t.said).into_iter().find(|v| v["make"].is_string())?;
    let prefix = agent::tool_prefix(p, id);
    let tool = |v: &Value| {
        let n = v.as_str()?.trim();
        let n = n.strip_prefix(&prefix).unwrap_or(n);
        let full = format!("{prefix}{n}");
        let mine = !others.iter().any(|o| o.len() > id.len() && full.starts_with(&agent::tool_prefix(p, o)));
        let ok = mine && !n.is_empty() && n.len() <= 128 && n.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'));
        (ok && !off_topic(n) && (t.shown.is_empty() || t.shown.iter().any(|s| s == n))).then(|| n.to_owned())
    };
    let make = tool(&v["make"])?;
    let up = tool(&v["upload"]);
    let mut also: Vec<String> = Vec::new();
    for n in v["also"].as_array().into_iter().flatten().filter_map(tool).filter(|n| !hands_over(n)).take(6) {
        if n != make && Some(&n) != up.as_ref() && !also.contains(&n) {
            also.push(n);
        }
    }
    let refs = match v["refs"].as_str() {
        Some("path") => Refs::Path,
        Some("upload") => up.map_or(Refs::No, Refs::Upload),
        _ => Refs::No,
    };
    Some(Kit { make, also, refs })
}

/// 이름으로 보아 명령·코드를 돌리거나 지우는 도구
fn off_topic(name: &str) -> bool {
    const RUNS: [&str; 23] = [
        "cmd", "command", "commands", "exec", "eval", "code", "scripts", "js", "jsx", "javascript", "typescript", "bash", "sh", "zsh", "pwsh", "ssh", "terminal", "console", "repl", "sandbox", "sql", "delete", "remove",
    ];
    let words = words(name);
    // 이름이 통째로 "실행"인 것은 넣어 준 것을 돌리는 도구
    words == ["execute"] || words.iter().any(|w| RUNS.contains(&w.as_str()) || ["script", "shell", "python"].iter().any(|k| w.ends_with(k)))
}

/// 이름으로 보아 파일을 올리거나 밖으로 보내는 도구 — 올리기는 앞 단계의 일이라 그릴 때는 쓰지 않음. 올린 것을 확인하는 도구는 아님
fn hands_over(name: &str) -> bool {
    let words = words(name);
    let has = |l: &[&str]| words.iter().any(|w| l.contains(&w.as_str()));
    has(&["upload", "import", "send", "publish", "share", "post", "email", "mail", "write", "install"]) && !has(&["confirm", "complete", "finish", "finalize", "commit", "check", "status", "wait"])
}

/// 도구 이름을 낱말로 — runScript → run, script
fn words(name: &str) -> Vec<String> {
    let mut words = String::new();
    let mut low = false;
    for c in name.chars() {
        if c.is_ascii_uppercase() && low {
            words.push(' ');
        }
        low = c.is_ascii_lowercase();
        words.push(if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { ' ' });
    }
    words.split_whitespace().map(str::to_owned).collect()
}

// ---------------------------------------------------------------- 참고 그림

/// 참고 그림을 AI 가 일하는 폴더로 베껴 둠 → (이름, 파일 자리)
fn lay(work: &Path, desk: &Desk, refs: &[String]) -> Result<Vec<(String, String)>, String> {
    let one = |r: &String| {
        let to = desk.0.join(r);
        std::fs::copy(work.join(r), &to).map_err(|e| moved(&e))?;
        Ok((r.clone(), to.to_string_lossy().into_owned()))
    };
    refs.iter().map(one).collect()
}

fn moved(e: &dyn std::fmt::Display) -> String {
    crate::lang::tf("참고 그림을 옮기지 못했어요: {e}", &[("e", &e)])
}

/// 파일을 보낼 자리
#[derive(Debug, PartialEq)]
struct Send {
    url: String,
    post: bool,
    heads: Vec<(String, String)>,
    /// 양식(form)으로 보낼 때 함께 적는 칸
    fields: Vec<(String, String)>,
    /// 양식으로 보낼 때 파일이 들어가는 칸 이름. 없고 fields 도 비면 파일만 그대로 보냄
    file: Option<String>,
}

/// 올리는 도구만 열어 참고 그림을 먼저 올림 → (이름, 만드는 도구에 줄 값)
fn send_refs(p: Provider, bin: &Path, work: &Path, server: &Server, tool: &str, ask: &Ask, stop: &AtomicBool) -> Result<Vec<(String, String)>, Fail> {
    let mut got: HashMap<String, String> = HashMap::new();
    let mut why = String::new();
    for _ in 0..2 {
        let left: Vec<String> = ask.refs.iter().filter(|r| !got.contains_key(*r)).cloned().collect();
        if left.is_empty() {
            break;
        }
        let desk = Desk::new("draw");
        let files = lay(work, &desk, &left)?;
        let say = format!(
            "Call the {tool} tool once for each of these picture files:{}\nIf the tool takes a local file path, pass the full path. If it takes a file name, pass only the name, and image/png or the matching type if it asks for one. Do not call any other tool and do not send the files yourself: if the tool answers with an address to send a file to, the app that runs you sends it. Then reply with only JSON, one entry for each file:\n\
{{\"files\":[{{\"name\":\"file name\",\"send\":{{\"url\":\"address to send the file to\",\"method\":\"PUT\",\"headers\":{{}},\"fields\":{{}},\"file\":\"\"}},\"use\":\"value that stands for the picture later\"}}]}}\n\
- send: copy the address, method (PUT or POST), headers and form fields exactly as the tool gave them. file: if the address takes a multipart form, the name of the form field that holds the file, otherwise empty. Leave send out if the tool has already taken the file itself.\n\
- use: the address, id or path from the tool's answer that a picture tool of this server takes as its input picture.\n\
If you have no such tool, reply exactly NO_IMAGE_TOOL.",
            files.iter().map(|(_, at)| format!("\n{at}")).collect::<String>()
        );
        let only = agent::only_args(p, &desk.0, &server.id, &[tool]).map_err(early)?;
        let t = connector::talk_at(p, bin, &desk, &server.id, only, &say, Some("sonnet"), 300, stop).map_err(early)?;
        for (name, send, value) in read_sends(&t, &left) {
            if let Some(s) = &send {
                if !s.url.starts_with("https://") && !agent::server_near(p, bin, &server.id) {
                    continue;
                }
                let go = || put(work, &name, s, stop);
                // 한 번은 다시. 사람이 멈춘 것은 그 말 그대로
                go().or_else(|e| if make::why_stopped(&e) { Err(e) } else { go() }).map_err(|e| early(if make::why_stopped(&e) { e } else { moved(&e) }))?;
            }
            got.insert(name, value);
        }
        let said = t.calls.iter().rev().find(|c| c.failed).map_or(t.said.as_str(), |c| c.answer.as_str());
        why = make::tool_why(p.label(), said, ask.hint);
    }
    if got.len() < ask.refs.len() {
        return Err(Fail { why, next: Next::Yes });
    }
    Ok(ask.refs.iter().map(|r| (r.clone(), got[r].clone())).collect())
}

/// 올리는 도구를 부른 답에서 파일마다 (이름, 보낼 자리, 나중에 줄 값) — 주소와 값은 도구가 답한 것만
fn read_sends(t: &Talk, names: &[String]) -> Vec<(String, Option<Send>, String)> {
    let mut told: Vec<String> = Vec::new();
    for c in t.calls.iter().filter(|c| !c.failed) {
        told.push(c.answer.clone());
        connector::json_parts(&c.answer).iter().for_each(|v| strings(v, &mut told));
    }
    let gave = |s: &str| told.iter().any(|t| t.contains(s));
    let line = |v: &Value| match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    };
    let word = |k: &str| !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || "-_.$".contains(c));
    let pairs = |v: &Value| -> Vec<(String, String)> {
        v.as_object().into_iter().flatten().filter_map(|(k, v)| Some((k.clone(), line(v)?))).filter(|(k, v)| word(k) && !v.contains(['\r', '\n'])).collect()
    };
    let mut out = Vec::new();
    for v in connector::json_parts(&t.said).iter().flat_map(|v| v["files"].as_array().into_iter().flatten()) {
        let said = v["name"].as_str().unwrap_or("");
        let Some(name) = names.iter().find(|n| said.rsplit(['/', '\\']).next() == Some(n.as_str())) else { continue };
        let Some(value) = line(&v["use"]).filter(|s| !s.trim().is_empty() && !s.contains(['\r', '\n']) && gave(s)) else { continue };
        let send = match v["send"]["url"].as_str().filter(|u| !u.is_empty()) {
            Some(u) if connector::web(u) && gave(u) => {
                let s = &v["send"];
                Some(Send { url: u.to_owned(), post: s["method"].as_str().is_some_and(|m| m.eq_ignore_ascii_case("post")), heads: pairs(&s["headers"]), fields: pairs(&s["fields"]), file: s["file"].as_str().filter(|f| word(f)).map(str::to_owned) })
            }
            Some(_) => continue,
            None => None,
        };
        out.push((name.clone(), send, value));
    }
    out
}

fn put(work: &Path, name: &str, s: &Send, stop: &AtomicBool) -> Result<(), String> {
    let head = std::fs::read(work.join(name)).map_err(|e| e.to_string())?;
    let kind = media::sniff(&head).map_or("application/octet-stream", |(_, k)| k);
    let mut a: Vec<String> = Vec::new();
    let form = s.file.is_some() || !s.fields.is_empty();
    // 파일은 이름만(일하는 폴더에서) — 폴더 이름의 한글이 명령줄에서 깨지지 않게
    if !form {
        a.extend(["-X".into(), if s.post { "POST" } else { "PUT" }.into()]);
        if !s.heads.iter().any(|(k, _)| k.eq_ignore_ascii_case("content-type")) {
            a.extend(["-H".into(), format!("Content-Type: {kind}")]);
        }
        a.extend(["--data-binary".into(), format!("@{name}")]);
    } else {
        for (k, v) in &s.fields {
            a.extend(["--form-string".into(), format!("{k}={v}")]);
        }
        a.extend(["-F".into(), format!("{}=@{name};type={kind}", s.file.as_deref().unwrap_or("file"))]);
    }
    // 양식의 꼴 이름은 curl 이 나눔 표시와 함께 적음
    for (k, v) in s.heads.iter().filter(|(k, _)| !form || !k.eq_ignore_ascii_case("content-type")) {
        a.extend(["-H".into(), format!("{k}: {v}")]);
    }
    a.push(s.url.clone());
    connector::curl(work, &a.iter().map(String::as_str).collect::<Vec<_>>(), stop)
}

// ---------------------------------------------------------------- 결과

/// 만든 그림을 작업 폴더의 out.<꼴> 로 — 도구가 남긴 파일, 답한 주소, 답에 실린 그림 차례(답에 실린 것은 줄인 그림일 수 있음)
#[allow(clippy::too_many_arguments)]
fn pick_up(p: Provider, work: &Path, desk: &Desk, t: &Talk, urls: &[String], since: SystemTime, mine: &[Vec<u8>], ask: &Ask, stop: &AtomicBool) -> Result<(), Fail> {
    let keep = |b: Vec<u8>, ext: &str| std::fs::write(work.join(format!("out.{ext}")), b).map_err(|e| Fail::from(e.to_string()));
    let mut places = files_in(&t.said);
    for c in t.calls.iter().rev().filter(|c| !c.failed) {
        let mut all = vec![c.answer.clone()];
        connector::json_parts(&c.answer).iter().for_each(|v| strings(v, &mut all));
        places.extend(all.iter().flat_map(|s| files_in(s)));
        places.extend(c.saves.iter().flat_map(|at| ["", ".png", ".jpg", ".webp"].map(|ext| format!("{at}{ext}"))).filter_map(|f| local(&f)));
    }
    places.extend(make::newest_image(&desk.0, since, &desk.0));
    if let Some((b, ext)) = places.iter().find_map(|f| made(f, since, mine)) {
        return keep(b, ext);
    }
    let pics: Vec<(Vec<u8>, &str)> = t.calls.iter().rev().filter(|c| !c.failed).flat_map(|c| c.pics.iter().rev()).filter_map(|b| still(make::b64_decode(b)?, mine)).collect();
    let bad = (urls.is_empty() || !pics.is_empty() || t.said.contains("LIMIT:") || t.said.contains(NO_TOOL)).then(|| Fail::from(make::tool_why(p.label(), &t.said, ask.hint)));
    match connector::receive(work, urls, ask, &WAITS, bad, stop) {
        Err(e) if !make::why_stopped(&e.why) => match pics.into_iter().next() {
            Some((b, ext)) => keep(b, ext),
            None => Err(e),
        },
        r => r,
    }
}

/// 그때 이후 생긴 그림 파일이면 그 내용 — 전부터 있던 파일이나 참고 그림은 결과가 아님
fn made(f: &Path, since: SystemTime, mine: &[Vec<u8>]) -> Option<(Vec<u8>, &'static str)> {
    let m = std::fs::metadata(f).ok().filter(|m| m.is_file())?;
    // 파일 시각이 초 단위인 디스크도 있음
    if m.modified().ok()? + Duration::from_secs(2) < since {
        return None;
    }
    still(std::fs::read(f).ok()?, mine)
}

fn still(b: Vec<u8>, mine: &[Vec<u8>]) -> Option<(Vec<u8>, &'static str)> {
    let (ext, _) = media::sniff(&b).filter(|(e, _)| matches!(*e, "png" | "jpg" | "webp"))?;
    (!mine.contains(&b)).then_some((b, ext))
}

/// 이 컴퓨터의 자리로 읽기 — 다른 컴퓨터의 공유 폴더(//컴퓨터/폴더)는 아님
fn local(raw: &str) -> Option<PathBuf> {
    let sep = ['/', '\\'];
    let f = match raw.strip_prefix("~/") {
        Some(rest) if rest.starts_with(sep) => return None,
        Some(rest) => crate::config::home()?.join(rest),
        None if raw.starts_with(sep) && raw[1..].starts_with(sep) => return None,
        None => PathBuf::from(raw),
    };
    f.is_absolute().then_some(f)
}

/// 글에 적힌 그림 파일 자리들 — 자리에 띄어쓰기가 있을 수 있어, 자리가 시작될 만한 곳마다 정말 있는 파일인지 봄
fn files_in(text: &str) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    // 아주 긴 줄은 그림이 글자로 실린 것
    for line in text.lines().filter(|l| l.len() < 4000) {
        let low = line.to_ascii_lowercase();
        let b = line.as_bytes();
        let drive = |i: usize| b[i].is_ascii_alphabetic() && (i == 0 || !b[i - 1].is_ascii_alphanumeric()) && b.get(i + 1) == Some(&b':') && matches!(b.get(i + 2), Some(b'\\' | b'/'));
        let starts: Vec<usize> = (0..b.len()).filter(|&i| b[i] == b'/' || (b[i] == b'~' && b.get(i + 1) == Some(&b'/')) || drive(i)).collect();
        for ext in [".png", ".jpg", ".jpeg", ".webp"] {
            for (i, _) in low.match_indices(ext) {
                let end = i + ext.len();
                if b.get(end).is_some_and(u8::is_ascii_alphanumeric) {
                    continue;
                }
                let found = starts.iter().take_while(|s| **s < i).find_map(|&s| {
                    let raw = &line[s..end];
                    [raw.to_owned(), unescape(raw)].into_iter().filter_map(|r| local(&r)).find(|f| f.is_file())
                });
                out.extend(found.filter(|f| !out.contains(f)));
            }
        }
    }
    out
}

/// file:// 주소에 적힌 %20 같은 것을 글자로
fn unescape(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| s.get(i + 1..i + 3)).flatten().and_then(|h| u8::from_str_radix(h, 16).ok());
        out.push(hex.unwrap_or(b[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connector::Call;
    #[cfg(unix)]
    use crate::connector::tests::{ask, fake, lines, store, PNG, TEXT};
    use serde_json::json;

    fn talk(said: &str, answers: &[&str], shown: &[&str]) -> Talk {
        Talk { calls: answers.iter().map(|a| Call { tool: "t".into(), answer: (*a).into(), ..Call::default() }).collect(), said: said.into(), shown: shown.iter().map(|s| s.to_string()).collect() }
    }

    /// 뒤죽박죽 글에도 멈추지 않음
    #[test]
    fn odd_text() {
        crate::oddtext::each(|s| {
            for said in [s.to_owned(), json!({ "make": s, "also": [s], "refs": "upload", "upload": s }).to_string(), json!({ "files": [{ "name": s, "use": s, "send": { "url": s, "headers": { s: s }, "fields": s } }] }).to_string()] {
                let t = talk(&said, &[s, &said], &[]);
                read_kit(Provider::Claude, s, &[], &t);
                read_kit(Provider::OpenCode, "x", &[s.to_owned(), format!("x_{s}")], &t);
                read_sends(&t, &[s.to_owned()]);
            }
            off_topic(s);
            unescape(s);
            unescape(&format!("%{s}%"));
            for f in [s.to_owned(), format!("/{s}.png"), format!("file://{s}/a.JPG{s}"), format!("~/{s}.webp C:\\{s}.png")] {
                files_in(&f);
            }
        });
    }

    #[test]
    fn choosing() {
        let kit = |said: &str, shown: &[&str]| read_kit(Provider::Claude, "comfyui", &["notes".into(), "comfyui".into(), "comfyui__files".into()], &talk(said, &[], shown));
        let k = kit(r#"Here: {"make":"mcp__comfyui__create_image","also":["get_image","get_image","create_image","delete_output","run_workflow_script"],"refs":"path","upload":""}"#, &[]).unwrap();
        assert_eq!(k, Kit { make: "create_image".into(), also: vec!["get_image".into()], refs: Refs::Path });
        let k = kit(r#"{"make":"run","refs":"upload","upload":"mcp__comfyui__put_file"}"#, &["run", "put_file"]).unwrap();
        assert_eq!((k.make.as_str(), k.refs), ("run", Refs::Upload("put_file".into())));
        // 그 서버에 없는 이름, 그림과 상관없는 일을 하는 도구, 이상한 이름
        assert_eq!(kit(r#"{"make":"create_image","refs":"path"}"#, &["other"]), None);
        assert_eq!(kit(r#"{"make":"runShell"}"#, &[]), None);
        assert_eq!(kit(r#"{"make":"mcp__notes__create image"}"#, &[]), None);
        assert_eq!(kit("NO_IMAGE_TOOL", &[]), None);
        // 이름 앞이 겹치는 다른 서버의 도구
        assert_eq!(kit(r#"{"make":"mcp__comfyui__files__draw"}"#, &[]), None);
        let near = read_kit(Provider::OpenCode, "art", &["art".into(), "art_files".into()], &talk(r#"{"make":"art_draw","also":["art_files_read","files_read","art_status"],"refs":"path"}"#, &[], &[])).unwrap();
        assert_eq!((near.make.as_str(), near.also), ("draw", vec!["status".to_owned()]));
        assert_eq!(kit(r#"{"make":"run","refs":"upload","upload":"mcp__notes__send,x"}"#, &[]).unwrap().refs, Refs::No);
        assert_eq!(kit(r#"{"make":"run","refs":"none"}"#, &[]).unwrap().refs, Refs::No);
        for (n, off) in [("execute_workflow", false), ("text-to-image", false), ("get_description", false), ("describe_command", true), ("ExecSQL", true), ("removeBackground", true), ("run_python", true), ("execute_blender_code", true), ("execute", true), ("runJsx", true), ("run_extendscript", true)] {
            assert_eq!(off_topic(n), off, "{n}");
        }
        // 그릴 때 함께 여는 것 — 올리기는 앞 단계의 일, 올린 것을 확인하는 도구는 됨
        let k = kit(r#"{"make":"run","also":["put_file","upload_file","confirm_upload","send_image","get_result"],"refs":"upload","upload":"put_file"}"#, &[]).unwrap();
        assert_eq!((k.also, k.refs), (vec!["confirm_upload".to_owned(), "get_result".to_owned()], Refs::Upload("put_file".into())));
        assert!(kit(r#"{"make":"run","also":["put_file"],"refs":"path","upload":"put_file"}"#, &[]).unwrap().also.is_empty());
    }

    /// 올릴 자리와 나중에 줄 값은 도구가 답한 것만
    #[test]
    fn sending() {
        let names = ["photo.png".to_owned(), "guide.png".to_owned()];
        let answer = r#"{"upload_url":"https:\/\/u.example\/1?a=b&c=d","file_url":"https://c.example/1.png","id":77}"#;
        let one = |v: Value| read_sends(&talk(&json!({ "files": [v] }).to_string(), &[answer], &[]), &names);
        let got = one(json!({ "name": "/tmp/x/photo.png", "send": { "url": "https://u.example/1?a=b&c=d", "method": "post", "headers": { "X-A": "1", "bad key": "x", "Y": "a\nb" }, "fields": { "key": "k", "n": 3 } }, "use": "https://c.example/1.png" }));
        let send = Send { url: "https://u.example/1?a=b&c=d".into(), post: true, heads: vec![("X-A".into(), "1".into())], fields: vec![("key".into(), "k".into()), ("n".into(), "3".into())], file: None };
        assert_eq!(got, [("photo.png".to_owned(), Some(send), "https://c.example/1.png".to_owned())]);
        let part = |v: Value| one(json!({ "name": "photo.png", "send": { "url": "https://u.example/1?a=b&c=d", "file": v }, "use": 77 })).remove(0).1.unwrap().file;
        assert_eq!((part(json!("image")), part(json!("")), part(json!("a=@b"))), (Some("image".into()), None, None));
        assert_eq!(one(json!({ "name": "guide.png", "use": 77 })), [("guide.png".to_owned(), None, "77".to_owned())]);
        for v in [
            json!({ "name": "other.png", "use": "77" }),
            json!({ "name": "photo.png", "use": "https://made.up/1.png" }),
            json!({ "name": "photo.png", "send": { "url": "https://made.up/1" }, "use": "77" }),
            json!({ "name": "photo.png", "send": { "url": "http://u.example/1" }, "use": "77" }),
            json!({ "name": "photo.png" }),
        ] {
            assert!(one(v.clone()).is_empty(), "{v}");
        }
    }

    /// 양식으로 받는 자리에는 도구가 말한 칸 이름으로
    #[test]
    #[cfg(unix)]
    fn sends_a_form() {
        let dir = std::env::temp_dir().join(format!("mypet-form-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("photo.png"), PNG).unwrap();
        let (base, got) = store();
        let send = |file: Option<&str>, fields: &[(&str, &str)]| {
            let s = Send { url: format!("{base}/form"), post: true, heads: vec![("Content-Type".into(), "multipart/form-data".into())], fields: fields.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(), file: file.map(str::to_owned) };
            put(&dir, "photo.png", &s, &AtomicBool::new(false)).unwrap();
            String::from_utf8_lossy(&got.lock().unwrap().last().unwrap().1).into_owned()
        };
        let b = send(Some("image"), &[]);
        assert!(b.contains(r#"name="image"; filename="photo.png""#) && b.contains("Content-Type: image/png") && b.contains("pretend"), "{b}");
        let b = send(None, &[("key", "@photo.png")]);
        assert!(b.contains(r#"name="file"; filename="photo.png""#) && b.contains("\r\n@photo.png\r\n"), "{b}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn finds_the_file() {
        let dir = std::env::temp_dir().join(format!("mypet 그림 자리-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let png = |tail: &str| [b"\x89PNG\r\n\x1a\n", tail.as_bytes()].concat();
        let (new, note) = (dir.join("새 그림 1.png"), dir.join("note.png"));
        std::fs::write(&new, png("new")).unwrap();
        std::fs::write(&note, "글").unwrap();
        let at = new.to_string_lossy().into_owned();
        for s in [format!("Image saved to: {at}"), format!("- a b/c {at}, done"), format!("![x](file://{})", at.replace(' ', "%20")), format!("https://a.example/x.png {at}")] {
            assert_eq!(files_in(&s), [new.clone()], "{s}");
        }
        assert!(files_in(&format!("{at}x /없는/자리.png a.png")).is_empty());
        // 다른 컴퓨터의 자리나 주소의 뒷부분은 보지 않음
        for s in ["//pc/share/a.png", "/\\pc/a.png", "~//pc/a.png", "~///pc/share/a.png", "a.png"] {
            assert_eq!(local(s), None, "{s}");
        }
        assert_eq!(local(&at), Some(new.clone()));
        assert_eq!(files_in(&format!("file://{at}")), [new.clone()]);
        assert!(files_in(&format!("/{at}")).contains(&new));
        let now = SystemTime::now();
        assert_eq!(made(&new, now, &[]).unwrap().1, "png");
        assert!(made(&new, now + Duration::from_secs(60), &[]).is_none(), "전부터 있던 파일");
        assert!(made(&new, now, &[png("new")]).is_none(), "참고 그림");
        assert!(made(&note, now, &[]).is_none() && made(&dir, now, &[]).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 서버마다 다른 네 가지 꼴로 끝까지 — 고르기·올리기에는 그림 글을 주지 않고, 부를 때마다 정한 도구만 엶
    #[test]
    #[cfg(unix)]
    fn draws_with_the_chosen_tools() {
        use base64_of as b64;
        let stop = AtomicBool::new(false);
        let refs = ["photo.png".to_owned(), "guide.png".to_owned()];
        let kit = |make: &str, also: &[&str], refs: &str, up: &str| json!({ "make": make, "also": also, "refs": refs, "upload": up }).to_string();
        for p in [Provider::Claude, Provider::OpenCode] {
            for flow in ["path", "upload", "link", "inline"] {
                let id = "comfyui";
                let (base, got) = store();
                let done = |said: &str| lines(p, id, &[], said);
                let say = |calls: &[(&str, Value, Value)], said: &str| lines(p, id, calls, said);
                let (says, act, tools): (Vec<String>, Option<&str>, &[&[&str]]) = match flow {
                    "path" => (
                        vec![done(&kit("create_image", &[], "path", "")), say(&[("create_image", json!({ "prompt": TEXT }), json!("Image saved to: @DESK@/made here/img 1.png"))], "done")],
                        Some("mkdir 'made here'; printf '\\211PNG\\r\\n\\032\\npretend' > 'made here/img 1.png'"),
                        &[&["create_image"]],
                    ),
                    "upload" => {
                        let place = |n: &str| ("upload_file", json!({ "file_name": n }), json!({ "upload_url": format!("{base}/up/{n}"), "file_url": format!("{base}/files/{n}") }));
                        let entry = |n: &str| json!({ "name": n, "send": { "url": format!("{base}/up/{n}"), "method": "PUT" }, "use": format!("{base}/files/{n}") });
                        let done_job = json!({ "status": "done", "output": [format!("{base}/res/pic?a=1&b=2")] });
                        (
                            vec![
                                done(&kit("run_model", &["check_job"], "upload", "upload_file")),
                                say(&[place("photo.png"), place("guide.png")], &json!({ "files": [entry("photo.png"), entry("guide.png")] }).to_string()),
                                say(&[("run_model", json!({ "prompt": TEXT, "image_urls": [format!("{base}/files/photo.png")] }), json!({ "job": 7 })), ("check_job", json!({ "job": 7 }), done_job)], "done"),
                            ],
                            None,
                            &[&["upload_file"], &["run_model", "check_job"]],
                        )
                    }
                    "link" => (vec![done(&kit("create_image", &[], "path", "")), say(&[("create_image", Value::Null, json!(format!("Done! ![image]({base}/res/pic?a=1&b=2)")))], "done")], None, &[&["create_image"]]),
                    _ => {
                        let mut row: Vec<Value> = say(&[("create_image", Value::Null, json!("Here"))], "done").lines().map(|l| serde_json::from_str(l).unwrap()).collect();
                        if p == Provider::Claude {
                            row[1]["message"]["content"][0]["content"].as_array_mut().unwrap().push(json!({ "type": "image", "source": { "type": "base64", "media_type": "image/png", "data": b64(PNG) } }));
                        } else {
                            row[0]["part"]["state"]["attachments"] = json!([{ "type": "file", "mime": "image/png", "url": format!("data:image/png;base64,{}", b64(PNG)) }]);
                        }
                        (vec![done(&kit("create_image", &[], "path", "")), row.iter().map(|v| format!("{v}\n")).collect()], None, &[&["create_image"]])
                    }
                };
                let last = says.len() - 1;
                let (dir, bin) = fake(&format!("any-{}-{flow}", p.id()), "comfyui: uvx x - ✔ Connected\nnotes: node n.js - ✔ Connected\n", &says);
                if let Some(a) = act {
                    std::fs::write(dir.join(format!("act-{last}")), a).unwrap();
                }
                let work = dir.join("일 1");
                let r = connector::draw(p, &bin, &work, &ask(&refs), &stop);
                assert_eq!(r, Ok(()), "{} {flow}", p.label());
                assert_eq!(std::fs::read(work.join("out.png")).unwrap(), PNG, "{} {flow}", p.label());
                assert_eq!(std::fs::read_dir(&work).unwrap().count(), 3, "그림 폴더에는 남는 것이 없음");
                let read = |f: &str, n: usize| std::fs::read_to_string(dir.join(format!("{f}-{n}"))).unwrap();
                assert!(!dir.join(format!("say-{}", last + 1)).exists());
                for n in 0..=last {
                    assert_eq!(read("say", n).contains(TEXT), n == last, "{flow} {n}");
                }
                assert!(read("say", last).starts_with("Make ONE picture with the"));
                for (n, want) in tools.iter().enumerate() {
                    if p == Provider::Claude {
                        assert!(read("env", n + 1).lines().any(|l| l == "CLAUDE_CODE_DISABLE_CLAUDE_MDS=1"));
                        let all = want.iter().map(|t| format!("mcp__comfyui__{t}")).collect::<Vec<_>>().join(",");
                        assert!(read("args", n + 1).lines().any(|l| l == all) && !read("args", 0).contains("--allowedTools"), "{flow} {n}");
                    } else {
                        let v: Value = serde_json::from_str(&read("conf", n + 1)).unwrap();
                        let mut rules: HashMap<String, Value> = serde_json::from_value(v["permission"].clone()).unwrap();
                        assert_eq!(rules.remove("*"), Some(json!("deny")));
                        assert_eq!(rules, want.iter().map(|t| (format!("comfyui_{t}"), json!("allow"))).collect());
                    }
                }
                if flow == "upload" {
                    let puts: Vec<(String, Vec<u8>)> = got.lock().unwrap().iter().filter(|(w, _)| w.starts_with("PUT")).cloned().collect();
                    assert_eq!(puts.last().unwrap(), &("PUT /up/guide.png".to_owned(), "뼈대".as_bytes().to_vec()));
                    assert!(read("say", last).contains(&format!("photo.png = {base}/files/photo.png\nguide.png = {base}/files/guide.png")));
                } else {
                    let desk = read("at", last);
                    assert!(read("say", last).contains(&format!("photo.png = {}/photo.png", desk.trim().trim_start_matches("/private"))) || read("say", last).contains(&format!("photo.png = {}/photo.png", desk.trim())), "{desk}");
                    assert!(!Path::new(desk.trim()).exists(), "일하던 폴더는 지움");
                }
                let _ = std::fs::remove_dir_all(&dir);
            }
        }
    }

    /// OpenCode 가 본디 가진 그림 도구 — 붙인 그림 도구가 없을 때와, 붙인 것이 이 일을 못 할 때. 파일은 OpenCode 가 확장자를 나중에 붙여 남김
    #[test]
    #[cfg(unix)]
    fn draws_with_the_own_tool() {
        let stop = AtomicBool::new(false);
        let p = Provider::OpenCode;
        let said = |s: &str| lines(p, "", &[], s);
        let drawn = |dir: &str| {
            let state = json!({ "status": "completed", "input": { "prompt": TEXT }, "output": "Image job started", "metadata": { "metadata": { "path": format!("{dir}/image_1") } } });
            format!("{}\n{}\n", json!({ "type": "tool_use", "part": { "tool": "generate_image", "state": state } }), json!({ "type": "text", "part": { "text": "saved" } }))
        };
        let save = |dir: &Path| format!("printf '\\211PNG\\r\\n\\032\\npretend' > '{}/image_1.png'", dir.display());
        let read = |dir: &Path, f: &str| std::fs::read_to_string(dir.join(f)).unwrap();
        let refs = ["photo.png".to_owned(), "guide.png".to_owned()];
        let (dir, bin) = fake("own", "✓ notes    connected\n", &[said("TOOL: generate_image")]);
        std::fs::write(dir.join("out-1"), drawn(&dir.to_string_lossy())).unwrap();
        std::fs::write(dir.join("act-1"), save(&dir)).unwrap();
        assert_eq!(connector::draw(p, &bin, &dir.join("일 1"), &ask(&refs), &stop), Ok(()));
        assert_eq!(std::fs::read(dir.join("일 1/out.png")).unwrap(), PNG);
        assert!(!read(&dir, "say-0").contains(TEXT) && read(&dir, "say-0").contains("TOOL: generate_image"));
        assert!(read(&dir, "say-1").contains(TEXT) && read(&dir, "say-1").contains("in this order: photo.png, guide.png"));
        let v: Value = serde_json::from_str(&read(&dir, "conf-1")).unwrap();
        assert_eq!(v["permission"], json!({ "*": "deny", "generate_image": "allow", "read": { "*": "deny", "photo.png": "allow", "guide.png": "allow" } }));
        assert_eq!(v["agent"]["iconpet-only"]["permission"], v["permission"]);
        let _ = std::fs::remove_dir_all(&dir);
        // 붙인 것이 참고 그림을 못 받으면 이것으로. 이것도 안 되면 까닭은 붙인 도구의 것
        let kit = said(r#"{"make":"text_to_image","also":[],"refs":"none"}"#);
        for ok in [true, false] {
            let (dir, bin) = fake(&format!("own-{ok}"), "✓ flux    connected\n", &[kit.clone(), said("The image provider needs a login.")]);
            if ok {
                std::fs::write(dir.join("out-1"), drawn(&dir.to_string_lossy())).unwrap();
                std::fs::write(dir.join("act-1"), save(&dir)).unwrap();
            }
            let r = connector::draw(p, &bin, &dir.join("일 1"), &ask(&refs), &stop);
            assert!(if ok { r.is_ok() } else { r.as_ref().is_err_and(|e| e.starts_with("flux 에는")) }, "{r:?}");
            assert!(read(&dir, "say-1").contains(TEXT) && !dir.join("say-2").exists());
            // 힉스필드의 모델을 정한 일은 이것으로 하지 않음
            let r = connector::draw(p, &bin, &dir.join("일 1"), &Ask { fixed: true, ..ask(&refs) }, &stop);
            assert!(r.is_err() && !read(&dir, "say-2").contains(TEXT) && !dir.join("say-3").exists(), "{r:?}");
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[cfg(unix)]
    fn base64_of(b: &[u8]) -> String {
        crate::voice::base64(b)
    }

    /// 올린 것을 확인한 답의 주소나 참고 그림 그대로인 것은 결과가 아님. 못 그렸으면 다음에는 도구를 다시 고름
    #[test]
    #[cfg(unix)]
    fn uploaded_picture_is_not_the_result() {
        let stop = AtomicBool::new(false);
        let p = Provider::Claude;
        let (base, _got) = store();
        let place = json!({ "upload_url": format!("{base}/up/photo.png"), "file_url": format!("{base}/res/pic?a=1&b=2") });
        let up = || lines(p, "flux", &[("upload_file", json!({ "file_name": "photo.png" }), place.clone())], &json!({ "files": [{ "name": "photo.png", "send": { "url": format!("{base}/up/photo.png") }, "use": format!("{base}/res/pic?a=1&b=2") }] }).to_string());
        let kit = lines(p, "flux", &[], r#"{"make":"generate","also":["confirm_upload"],"refs":"upload","upload":"upload_file"}"#);
        let shown = json!({ "url": format!("{base}/res/pic?a=1&b=2") });
        let short = lines(p, "flux", &[("confirm_upload", json!({ "id": 7 }), shown.clone())], "LIMIT: out of credits");
        let same = lines(p, "flux", &[("generate", json!({ "id": 7 }), shown)], "done");
        let (dir, bin) = fake("aside", "flux: npx flux-mcp - ✔ Connected\n", &[kit.clone(), up(), short, up(), same, kit, up()]);
        let refs = ["photo.png".to_owned()];
        let work = dir.join("일 1");
        let go = || connector::draw(p, &bin, &work, &ask(&refs), &stop);
        assert!(go().is_err_and(|e| make::why_quota(&e)));
        std::fs::write(work.join("photo.png"), PNG).unwrap();
        let r = go();
        assert!(r.as_ref().is_err_and(|e| make::why_fetch(e)), "넣은 그림 그대로 {r:?}");
        assert!(!work.join("out.png").exists());
        // 도구가 못 그린 것이면 고른 것을 잊음
        std::fs::write(dir.join("out-5"), up()).unwrap();
        std::fs::write(dir.join("out-6"), lines(p, "flux", &[], "The tool said: bad input")).unwrap();
        assert!(go().is_err());
        let asked = |n: u32| std::fs::read_to_string(dir.join(format!("say-{n}"))).unwrap().contains("Choose the tools");
        assert!(!asked(5));
        let _ = go();
        assert!(asked(7));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// http 주소는 그 도구 서버도 가까이에서 돌 때만 씀. 이름으로 못 알아본 OpenCode 의 도구가 못 그리면 본디 가진 도구로
    #[test]
    #[cfg(unix)]
    fn near_addresses_for_near_servers() {
        let stop = AtomicBool::new(false);
        let refs = ["photo.png".to_owned()];
        for (p, list, config, near) in [
            (Provider::Claude, "flux: npx x - ✔ Connected\n", "", true),
            (Provider::Claude, "flux: https://f.example/mcp - ✔ Connected\n", "", false),
            (Provider::OpenCode, "✓ flux    connected\n", r#"[{"info":{"mcp":{"servers":{"flux":{"type":"local","command":["npx"]}}}}}]"#, true),
            (Provider::OpenCode, "✓ flux    connected\n", r#"[{"info":{"mcp":{"servers":{"flux":{"type":"remote","url":"https://f.example"}}}}}]"#, false),
            (Provider::OpenCode, "✓ flux    connected\n", "", false),
        ] {
            let (base, got) = store();
            let place = json!({ "upload_url": format!("{base}/up/photo.png"), "file_url": "f-1" });
            let up = lines(p, "flux", &[("upload_file", json!({ "file_name": "photo.png" }), place)], &json!({ "files": [{ "name": "photo.png", "send": { "url": format!("{base}/up/photo.png") }, "use": "f-1" }] }).to_string());
            let kit = |refs: &str| lines(p, "flux", &[], &json!({ "make": "generate", "refs": refs, "upload": "upload_file" }).to_string());
            let drawn = lines(p, "flux", &[("generate", Value::Null, json!({ "url": format!("{base}/res/pic?a=1&b=2") }))], "done");
            let (dir, bin) = fake(&format!("near-{}-{near}-{}", p.id(), config.len()), list, &[kit("path"), drawn.clone(), kit("upload"), up, drawn]);
            std::fs::write(dir.join("config"), config).unwrap();
            let work = dir.join("일 1");
            let only = Ask { fixed: false, ..ask(&refs) };
            let r = connector::draw(p, &bin, &work, &only, &stop);
            assert_eq!(r.is_ok(), near, "{list} {config} {r:?}");
            assert_eq!(!got.lock().unwrap().is_empty(), near);
            kits().lock().unwrap().retain(|k, _| k.0 != bin);
            if near {
                let r = connector::draw(p, &bin, &work, &only, &stop);
                assert!(r.is_ok() && got.lock().unwrap().iter().any(|(w, _)| w.starts_with("PUT")), "{r:?}");
            }
            let _ = std::fs::remove_dir_all(&dir);
        }
        let p = Provider::OpenCode;
        let says = [lines(p, "", &[], "TOOL: pictures_text_to_image"), lines(p, "pictures", &[], r#"{"make":"text_to_image","refs":"none"}"#)];
        let (dir, bin) = fake("which-own", "✓ pictures    connected\n", &says);
        assert!(connector::draw(p, &bin, &dir.join("일 1"), &ask(&refs), &stop).is_err_and(|e| e.starts_with("pictures 에는")));
        assert!(std::fs::read_to_string(dir.join("say-2")).unwrap().contains("in this order: photo.png"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 참고 그림을 넣을 길이 없는 도구 — 그림 글을 주지 않고 까닭을 말함. 참고 그림이 없는 일은 됨
    #[test]
    #[cfg(unix)]
    fn no_way_for_references() {
        let stop = AtomicBool::new(false);
        let p = Provider::Claude;
        let said = |s: &str| lines(p, "flux", &[], s);
        let (base, _got) = store();
        let list = "flux: npx flux-mcp - ✔ Connected\n";
        let kit = said(r#"{"make":"text_to_image","also":[],"refs":"none"}"#);
        let drawn = lines(p, "flux", &[("text_to_image", Value::Null, json!(format!("{base}/res/pic?a=1&b=2")))], "done");
        let (dir, bin) = fake("noref", list, &[kit.clone(), kit, drawn]);
        let again = said(r#"{"make":"text_to_image","also":[],"refs":"path"}"#);
        let r = connector::draw(p, &bin, &dir.join("일 1"), &ask(&["photo.png".to_owned()]), &stop);
        assert_eq!(r.unwrap_err(), "flux 에는 참고 그림을 넣을 길이 없어요 — 그림 파일을 받는 도구를 붙이면 돼요");
        assert!(!dir.join("say-1").exists());
        assert_eq!(connector::draw(p, &bin, &dir.join("일 1"), &ask(&[]), &stop), Ok(()));
        // 한 번 고른 것은 다시 묻지 않음
        let told = |n: u32| std::fs::read_to_string(dir.join(format!("say-{n}"))).unwrap().contains(TEXT);
        std::fs::copy(dir.join("out-2"), dir.join("out-3")).unwrap();
        assert_eq!(connector::draw(p, &bin, &dir.join("일 1"), &ask(&[]), &stop), Ok(()));
        assert!(told(3) && !dir.join("say-4").exists());
        // 못 넣는다던 도구는 다시 물음 — 그 사이 도구를 바꿨으면 바로 됨
        std::fs::write(dir.join("out-4"), again).unwrap();
        std::fs::copy(dir.join("out-2"), dir.join("out-5")).unwrap();
        assert_eq!(connector::draw(p, &bin, &dir.join("일 1"), &ask(&["photo.png".to_owned()]), &stop), Ok(()));
        assert!(!told(4) && told(5));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
