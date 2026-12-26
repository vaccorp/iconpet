//! 펫끼리 말 주고받기("냥키야 멍키 불러 줘" 하면 멍키가 대답하거나 그 아이콘이 열림).
//!
//! - 앱: 이 컴퓨터 안(127.0.0.1)의 빈 포트 하나를 열어 둠. 포트·열쇠는 데이터 폴더 bridge.json(이 사용자만 읽게).
//!   펫 AI 가 부르는 것을 받아 이벤트 루프로 넘기고, 답(사람이 읽는 글)을 돌려줌.
//! - 펫 AI(Claude Code·Codex)에는 이 앱 실행 파일을 MCP 도구 서버로 덧붙임(`--pets-mcp <펫> <데이터 폴더>`, 표준 입출력 JSON-RPC).
//!   그 사람이 붙여 둔 다른 MCP·도구는 그대로(덧붙이기만). 도구 둘:
//!   · pets — 다른 펫 목록(이름·종류·지금 하는 일)
//!   · call_pet(이름, 할 말) — AI 펫이면 그 펫(따로 된 AI 세션)이 대답하고 그 대답을 돌려받음, 아이콘 펫이면 맡은 것을 엶,
//!     할 말이 없으면 그 펫을 화면에서 불러 사람 말을 듣게 함.
//! - 도구 서버는 그 AI 의 한 번(한 턴) 동안만 떠 있음(AI 가 끝나면 같이 끝남). 다른 펫이 없으면 붙이지 않음.

use crate::config::log;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

pub const MCP_ARG: &str = "--pets-mcp";
/// AI 쪽에 보이는 도구 서버 이름(도구는 mcp__iconpet__call_pet 처럼 보임)
pub const SERVER: &str = "iconpet";
/// 다른 펫의 대답을 기다리는 끝 — 그 펫이 길게 일하면 대답은 그 펫 말풍선·대화창에 남음
pub const WAIT: Duration = Duration::from_secs(600);
/// AI 쪽 도구 시간 한도(기다리는 끝보다 넉넉히)
pub const TOOL_TIMEOUT_SECS: u64 = 660;
/// 한 줄 부탁 크기 한도
const MAX_LINE: u64 = 64 * 1024;

/// 펫 AI 가 보낸 부탁 하나 — reply 로 답(사람이 읽는 글, 실패면 Err)을 돌려줌
#[derive(Debug)]
pub struct Req {
    pub from: String,
    pub op: Op,
    pub reply: mpsc::Sender<Result<String, String>>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    List,
    Call { to: String, message: String },
}

fn file(dir: &Path) -> PathBuf {
    dir.join("bridge.json")
}

// ================================================================ 앱 쪽

/// 듣기 시작(앱이 켜질 때 한 번). 못 열면 펫끼리 부르기만 안 됨(로그에 남김)
pub fn start(dir: &Path, send: impl Fn(Req) + Send + Sync + 'static) {
    let l = match TcpListener::bind(("127.0.0.1", 0)) {
        Ok(l) => l,
        Err(e) => return log(format!("펫끼리 부르기: 자리를 못 열었어요 — {e}")),
    };
    let Ok(port) = l.local_addr().map(|a| a.port()) else { return };
    let key = token();
    let body = json!({ "port": port, "token": key, "pid": std::process::id() }).to_string();
    if !write_private(&file(dir), body.as_bytes()) {
        return log("펫끼리 부르기: bridge.json 을 못 씀");
    }
    log(format!("펫끼리 부르기 듣는 중(127.0.0.1:{port})"));
    let send = Arc::new(send);
    std::thread::spawn(move || {
        for s in l.incoming() {
            let Ok(s) = s else { continue };
            let (send, key) = (send.clone(), key.clone());
            std::thread::spawn(move || serve(s, &key, &*send));
        }
    });
}

fn serve(mut s: TcpStream, key: &str, send: &(impl Fn(Req) + ?Sized)) {
    let _ = s.set_read_timeout(Some(Duration::from_secs(10)));
    let mut line = String::new();
    if BufReader::new((&s).take(MAX_LINE)).read_line(&mut line).is_err() {
        return;
    }
    let v: Value = serde_json::from_str(line.trim()).unwrap_or(Value::Null);
    let str_of = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
    let out = if key.is_empty() || str_of("token") != key {
        json!({ "error": "열쇠가 맞지 않아요" })
    } else {
        let op = match str_of("op").as_str() {
            "list" => Some(Op::List),
            "call" => Some(Op::Call { to: str_of("to"), message: str_of("message") }),
            _ => None,
        };
        match op {
            None => json!({ "error": "모르는 부탁이에요" }),
            Some(op) => {
                let (tx, rx) = mpsc::channel();
                send(Req { from: str_of("pet"), op, reply: tx });
                match rx.recv_timeout(WAIT + Duration::from_secs(20)) {
                    Ok(Ok(t)) => json!({ "text": t }),
                    Ok(Err(e)) => json!({ "error": e }),
                    Err(_) => json!({ "error": "앱이 답하지 않았어요" }),
                }
            }
        }
    };
    let _ = s.write_all(format!("{out}\n").as_bytes());
}

/// 이 컴퓨터 안에서만 쓰는 열쇠(웹 페이지가 이 포트를 두드려도 못 쓰게) — 운영체제가 고른 무작위 씨앗에서
fn token() -> String {
    use std::hash::{BuildHasher, Hasher};
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    (0..4u64)
        .map(|i| {
            let mut h = std::collections::hash_map::RandomState::new().build_hasher();
            h.write_u64(i);
            h.write_u128(nanos);
            h.write_u32(std::process::id());
            format!("{:016x}", h.finish())
        })
        .collect()
}

/// 이 사용자만 읽게 써서 바꿔 넣음
fn write_private(path: &Path, bytes: &[u8]) -> bool {
    let tmp = path.with_extension("tmp");
    let _ = std::fs::remove_file(&tmp);
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    let Ok(mut f) = o.open(&tmp) else { return false };
    let ok = f.write_all(bytes).is_ok();
    drop(f);
    ok && std::fs::rename(&tmp, path).is_ok()
}

// ================================================================ 도구 서버 쪽(펫 AI 가 띄움)

/// 실행 인자 — 앱 실행 파일 + 이것
pub fn mcp_args(pet: &str, data: &Path) -> Vec<String> {
    vec![MCP_ARG.into(), pet.into(), data.to_string_lossy().into_owned()]
}

/// 앱에 부탁 한 줄 → 답
fn ask_app(data: &Path, pet: &str, op: &str, to: &str, message: &str) -> Result<String, String> {
    let off = || "아이콘펫 앱이 꺼져 있어요(앱이 켜져 있어야 다른 펫을 부를 수 있어요)".to_owned();
    let v: Value = std::fs::read(file(data)).ok().and_then(|b| serde_json::from_slice(&b).ok()).ok_or_else(off)?;
    let port = v.get("port").and_then(Value::as_u64).filter(|p| (1..=65535).contains(p)).ok_or_else(off)? as u16;
    let key = v.get("token").and_then(Value::as_str).unwrap_or("");
    let mut s = TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], port)), Duration::from_secs(3)).map_err(|_| off())?;
    let _ = s.set_read_timeout(Some(WAIT + Duration::from_secs(40)));
    let line = json!({ "token": key, "pet": pet, "op": op, "to": to, "message": message }).to_string();
    s.write_all(format!("{line}\n").as_bytes()).map_err(|_| off())?;
    let mut out = String::new();
    BufReader::new(&s).read_line(&mut out).map_err(|_| "앱의 답을 기다리다 끊겼어요".to_owned())?;
    let r: Value = serde_json::from_str(out.trim()).map_err(|_| "앱의 답을 읽지 못했어요".to_owned())?;
    match (r.get("text").and_then(Value::as_str), r.get("error").and_then(Value::as_str)) {
        (Some(t), _) => Ok(t.to_owned()),
        (_, Some(e)) => Err(e.to_owned()),
        _ => Err("앱의 답이 비었어요".into()),
    }
}

fn tools() -> Value {
    json!([
        {
            "name": "pets",
            "description": "주인 컴퓨터 바탕화면에 사는 다른 펫 목록(이름·종류·지금 하는 일). 다른 펫 이름을 확인할 때 써.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "call_pet",
            "description": "다른 펫을 부르거나 말을 전해. \
AI 펫이면 그 펫(따로 된 AI 세션 — 자기 기억·연결이 있음)에게 message 를 보내고 그 펫의 대답을 돌려받아(그 펫이 생각하는 동안 기다림, 길면 몇 분). \
아이콘 펫이면 그 펫이 맡은 프로그램·폴더·주소를 열어(message 는 안 씀). \
message 를 비우면 그 펫을 화면에서 불러 주인 말을 듣게 해(주인이 '멍키 불러 줘'처럼 부르기만 할 때). \
주인이 다른 펫을 부르라거나, 다른 펫에게 묻거나 전하라고 할 때 써.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "name": { "type": "string", "description": "부를 펫 이름(예: 멍키)" },
                    "message": { "type": "string", "description": "그 펫에게 할 말. 부르기만 하려면 비워 둬" }
                },
                "required": ["name"]
            }
        }
    ])
}

/// 도구 하나 부름 → (글, 실패인가)
fn call_tool(data: &Path, pet: &str, name: &str, args: &Value) -> (String, bool) {
    let a = |k: &str| args.get(k).and_then(Value::as_str).unwrap_or("").trim().to_owned();
    let r = match name {
        "pets" => ask_app(data, pet, "list", "", ""),
        "call_pet" => {
            let to = a("name");
            if to.is_empty() { Err("부를 펫 이름(name)이 비었어요".into()) } else { ask_app(data, pet, "call", &to, &a("message")) }
        }
        _ => Err(format!("모르는 도구예요: {name}")),
    };
    match r {
        Ok(t) => (t, false),
        Err(e) => (e, true),
    }
}

/// JSON-RPC 한 줄 → 답 줄(알림이면 None)
fn reply_to(v: &Value, data: &Path, pet: &str) -> Option<Value> {
    let id = v.get("id").cloned()?;
    let method = v.get("method").and_then(Value::as_str).unwrap_or("");
    let p = v.get("params").cloned().unwrap_or(Value::Null);
    let result = match method {
        "initialize" => json!({
            "protocolVersion": p.get("protocolVersion").and_then(Value::as_str).unwrap_or("2025-06-18"),
            "capabilities": { "tools": { "listChanged": false } },
            "serverInfo": { "name": SERVER, "title": "아이콘펫", "version": env!("CARGO_PKG_VERSION") },
            "instructions": "주인 바탕화면의 다른 펫을 부르거나 말을 전하는 도구야. 다른 펫 이름이 나오면 call_pet 을 써."
        }),
        "ping" => json!({}),
        "tools/list" => json!({ "tools": tools() }),
        "tools/call" => {
            let name = p.get("name").and_then(Value::as_str).unwrap_or("");
            let (text, bad) = call_tool(data, pet, name, p.get("arguments").unwrap_or(&Value::Null));
            json!({ "content": [{ "type": "text", "text": text }], "isError": bad })
        }
        "resources/list" => json!({ "resources": [] }),
        "prompts/list" => json!({ "prompts": [] }),
        _ => return Some(json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32601, "message": format!("모르는 부탁: {method}") } })),
    };
    Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

/// `실행 파일 --pets-mcp <펫> <데이터 폴더>` — 창 없이 표준 입출력으로만. 입력이 닫히면 끝
pub fn mcp_main() -> ! {
    let args: Vec<String> = std::env::args().collect();
    let pet = args.get(2).cloned().unwrap_or_default();
    let data = args.get(3).map(PathBuf::from).unwrap_or_else(crate::config::data_dir);
    let out = Arc::new(Mutex::new(std::io::stdout()));
    let write = |o: &Mutex<std::io::Stdout>, v: Value| {
        if let Ok(mut w) = o.lock() {
            let _ = w.write_all(format!("{v}\n").as_bytes());
            let _ = w.flush();
        }
    };
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        let Ok(v) = serde_json::from_str::<Value>(line.trim()) else { continue };
        if v.get("method").and_then(Value::as_str) == Some("tools/call") {
            // 다른 펫의 대답을 기다리는 동안에도 다른 줄(ping 등)에 답하게 따로 실에서
            let (o, data, pet) = (out.clone(), data.clone(), pet.clone());
            std::thread::spawn(move || {
                if let Some(r) = reply_to(&v, &data, &pet) {
                    write(&o, r);
                }
            });
        } else if let Some(r) = reply_to(&v, &data, &pet) {
            write(&out, r);
        }
    }
    std::process::exit(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_lines() {
        let d = std::env::temp_dir().join("mypet-bridge-none");
        let init = reply_to(&json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-03-26" } }), &d, "a").unwrap();
        assert_eq!(init["result"]["protocolVersion"], "2025-03-26");
        assert_eq!(init["result"]["serverInfo"]["name"], SERVER);
        assert!(reply_to(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }), &d, "a").is_none(), "알림엔 답 안 함");
        let list = reply_to(&json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }), &d, "a").unwrap();
        let names: Vec<&str> = list["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["pets", "call_pet"]);
        let bad = reply_to(&json!({ "jsonrpc": "2.0", "id": 3, "method": "nope" }), &d, "a").unwrap();
        assert_eq!(bad["error"]["code"], -32601);
        // 앱이 없으면 까닭을 글로(실패 표시)
        let call = reply_to(&json!({ "jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": { "name": "call_pet", "arguments": { "name": "멍키" } } }), &d, "a").unwrap();
        assert_eq!(call["result"]["isError"], true);
        assert!(call["result"]["content"][0]["text"].as_str().unwrap().contains("꺼져"));
    }

    #[test]
    fn round_trip_through_app() {
        let d = std::env::temp_dir().join(format!("mypet-bridge-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&d);
        start(&d, |r: Req| {
            let t = match r.op {
                Op::List => format!("{} 의 목록", r.from),
                Op::Call { to, message } => format!("{to}: {message}"),
            };
            let _ = r.reply.send(Ok(t));
        });
        assert_eq!(ask_app(&d, "냥키", "call", "멍키", "안녕").unwrap(), "멍키: 안녕");
        assert_eq!(ask_app(&d, "냥키", "list", "", "").unwrap(), "냥키 의 목록");
        // 열쇠가 틀리면 거절
        let v: Value = serde_json::from_slice(&std::fs::read(file(&d)).unwrap()).unwrap();
        let mut s = TcpStream::connect(("127.0.0.1", v["port"].as_u64().unwrap() as u16)).unwrap();
        s.write_all(b"{\"token\":\"x\",\"op\":\"list\"}\n").unwrap();
        let mut out = String::new();
        BufReader::new(&s).read_line(&mut out).unwrap();
        assert!(out.contains("열쇠"));
        let _ = std::fs::remove_dir_all(&d);
    }
}
