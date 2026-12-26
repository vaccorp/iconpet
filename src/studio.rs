//! 펫 만들기 창 → 앱 바로 넣기(내려받아 손으로 넣지 않아도 만들며 적용됨).
//!
//! 이 컴퓨터 안(127.0.0.1)의 정한 포트에서, 앱 안에서 연 펫 만들기 창(mypet://localhost · http://mypet.localhost)이 보낸 펫 묶음(zip)만 받아
//! pack::import_as 로 넣는다. 창이 지난번에 받은 번호(prev)를 주면 이름을 바꿔도 같은 캐릭터를 새 그림으로 바꿈.
//! 바깥 사이트는 받지 않는다.
//! 창 → 이 컴퓨터로 보낼 때 먼저 묻는 것(CORS·Private Network Access 사전 확인)에 답함.
//!
//! GET  /pet/hello            → {"app":"iconpet","version":…,"tidy":앱이 다듬는 판,"pets":[{id,name,tidy}]}
//! POST /pet/import?prev=u…   → 몸 = 펫 묶음 zip → {"ok":true,"id","name","count","note"} 또는 {"ok":false,"error"}

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use serde_json::json;

/// 펫 만들기 창이 차례로 찾아보는 포트(앞 것이 다른 프로그램에 잡혀 있으면 다음 것) — site/js/20-app.js 의 APP_PORTS 와 같게
pub const PORTS: [u16; 3] = [39741, 28741, 18741]; // 서로 멀리(윈도우가 한 묶음을 통째로 잡아 둘 때가 있어서)
const MAX_BODY: u64 = 200 * 1024 * 1024; // pack.rs MAX_ZIP 과 같게
const MAX_HEAD: usize = 16 * 1024;
const MAX_CONN: usize = 8;

/// 받는 곳: 앱 안에서 연 펫 만들기 창(맥 mypet://localhost · 윈도우 http://mypet.localhost)뿐. 개발 판에선 이 컴퓨터에서 띄운 창(8767)도
fn allowed(origin: &str) -> bool {
    matches!(origin, "mypet://localhost" | "http://mypet.localhost" | "https://mypet.localhost") || (cfg!(debug_assertions) && matches!(origin, "http://localhost:8767" | "http://127.0.0.1:8767" | "http://localhost:8765"))
}

/// 넣기: (묶음 파일, 지난번 번호, 동작을 더할 기본 펫) → (번호, 이름, 동작 수)
pub type Import = dyn Fn(&Path, Option<&str>, Option<&str>) -> Result<(String, String, usize), String> + Send + Sync;
/// 넣은 뒤 앱에 알림: (번호, 이름) → 창에 보일 한 줄(그 캐릭터를 쓰는 펫 등)
pub type Done = dyn Fn(&str, &str) -> String + Send + Sync;
/// 지우기: 번호 → 창에 보일 한 줄
pub type Remove = dyn Fn(&str) -> Result<String, String> + Send + Sync;

/// 앱이 하는 일(넣기·넣은 뒤 알림·지우기)
pub struct Hooks {
    pub import: Box<Import>,
    pub done: Box<Done>,
    pub remove: Box<Remove>,
}

/// 앞 포트부터 잡아 받기 시작 → 잡은 포트(셋 다 막혔으면 None — 창은 내려받기로)
pub fn start(tmp: PathBuf, version: &'static str, hooks: Arc<Hooks>) -> Option<u16> {
    start_on(&PORTS, tmp, version, hooks)
}

/// 정한 포트들 가운데 빈 곳에서 받기 — 시험 창(media.rs studio_serve)은 앱 첫 포트(39741)를 비워 둠(이 PC 의 진짜 앱·창과 섞이지 않게)
pub fn start_on(ports: &[u16], tmp: PathBuf, version: &'static str, hooks: Arc<Hooks>) -> Option<u16> {
    let (l, port) = ports.iter().find_map(|&p| TcpListener::bind(("127.0.0.1", p)).ok().map(|l| (l, p)))?;
    let _ = std::thread::Builder::new().name("pet-make".into()).spawn(move || serve(l, port, tmp, version, hooks));
    Some(port)
}

fn serve(l: TcpListener, port: u16, tmp: PathBuf, version: &'static str, hooks: Arc<Hooks>) {
    let live = Arc::new(AtomicUsize::new(0));
    for s in l.incoming().flatten() {
        if live.load(Ordering::Relaxed) >= MAX_CONN {
            continue; // 몰려오면 버림(닫힘)
        }
        let _ = s.set_read_timeout(Some(Duration::from_secs(30)));
        let _ = s.set_write_timeout(Some(Duration::from_secs(30)));
        let (tmp, hooks, live) = (tmp.clone(), hooks.clone(), live.clone());
        live.fetch_add(1, Ordering::Relaxed);
        let _ = std::thread::Builder::new().name("pet-make-in".into()).spawn(move || {
            handle(s, port, &tmp, version, &hooks);
            live.fetch_sub(1, Ordering::Relaxed);
        });
    }
}

fn handle(s: TcpStream, port: u16, tmp: &Path, version: &str, hooks: &Hooks) {
    let Ok(read) = s.try_clone() else { return };
    let mut r = BufReader::new(read);
    let mut w = s;
    let Some((method, target, h)) = head(&mut r) else { return };
    let origin = h.get("origin").cloned().unwrap_or_default();
    if !allowed(&origin) {
        reply(&mut w, "403 Forbidden", None, &json!({ "ok": false, "error": crate::lang::t("펫 만들기 창에서만 보낼 수 있어요") }).to_string());
        return;
    }
    // 이 컴퓨터 주소로 온 것만(다른 이름으로 돌려 들어오는 것 막음)
    let host = h.get("host").map(String::as_str).unwrap_or("");
    if host != format!("127.0.0.1:{port}") && host != format!("localhost:{port}") {
        reply(&mut w, "403 Forbidden", Some(&origin), &json!({ "ok": false, "error": crate::lang::t("주소가 달라요") }).to_string());
        return;
    }
    let (path, query) = target.split_once('?').unwrap_or((&target, ""));
    match (method.as_str(), path) {
        ("OPTIONS", _) => {
            let _ = write!(
                w,
                "HTTP/1.1 204 No Content\r\n{}Access-Control-Allow-Methods: GET, POST, DELETE, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type\r\nAccess-Control-Allow-Private-Network: true\r\nAccess-Control-Max-Age: 600\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                cors(&origin)
            );
        }
        // tidy: 앱이 넣을 때 다듬는 방식의 판, pets: 넣어 둔 펫과 그 판(over: 동작을 더한 기본 펫) — 창은 판이 낮은 펫을 다시 보낼 수 있음
        ("GET", "/pet/hello") => {
            let pets: Vec<_> = crate::pack::list().into_iter().map(|c| json!({ "id": c.id, "name": c.name, "tidy": c.tidy, "over": c.over })).collect();
            reply(&mut w, "200 OK", Some(&origin), &json!({ "app": "iconpet", "version": version, "ok": true, "tidy": crate::pack::TIDY, "extras": crate::pack::EXTRA_WHEN, "pets": pets }).to_string())
        }
        // ?prev=<번호>: 그 캐릭터를 새 그림으로 · ?base=rooki: 새 캐릭터를 만들지 않고 기본 펫에 동작을 더함
        ("POST", "/pet/import") => {
            let arg = |k: &str| query.split('&').find_map(|kv| kv.strip_prefix(k)).filter(|v| !v.is_empty());
            let (prev, base) = (arg("prev="), arg("base="));
            let out = match receive(&mut r, &h, tmp) {
                Err(e) => json!({ "ok": false, "error": e }),
                Ok(file) => {
                    let res = (hooks.import)(&file, prev, base);
                    let _ = std::fs::remove_file(&file);
                    match res {
                        Ok((id, name, count)) => {
                            let note = (hooks.done)(&id, &name);
                            json!({ "ok": true, "id": id, "name": name, "count": count, "note": note })
                        }
                        Err(e) => json!({ "ok": false, "error": e }),
                    }
                }
            };
            reply(&mut w, "200 OK", Some(&origin), &out.to_string());
        }
        // 넣은 펫 지우기(기본 펫에 더한 것이면 기본 그림으로 되돌림) — 그 캐릭터를 쓰던 펫은 기본 펫으로
        ("DELETE", p) if p.starts_with("/pet/") => {
            let out = match (hooks.remove)(&p["/pet/".len()..]) {
                Ok(note) => json!({ "ok": true, "note": note }),
                Err(e) => json!({ "ok": false, "error": e }),
            };
            reply(&mut w, "200 OK", Some(&origin), &out.to_string());
        }
        _ => reply(&mut w, "404 Not Found", Some(&origin), &json!({ "ok": false, "error": crate::lang::t("없는 곳이에요") }).to_string()),
    }
}

/// 첫 줄·머리(이름은 작은 글자로)
fn head(r: &mut impl BufRead) -> Option<(String, String, HashMap<String, String>)> {
    let mut r = r.take(MAX_HEAD as u64 + 1); // 줄이 끝나지 않는 글을 끝없이 읽어 쌓지 않게
    let mut first = String::new();
    r.read_line(&mut first).ok()?;
    let mut it = first.split_whitespace();
    let (method, target) = (it.next()?.to_owned(), it.next()?.to_owned());
    let mut h = HashMap::new();
    let mut size = first.len();
    loop {
        let mut line = String::new();
        let n = r.read_line(&mut line).ok()?;
        size += n;
        if n == 0 || size > MAX_HEAD {
            return None;
        }
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            h.insert(k.trim().to_ascii_lowercase(), v.trim().to_owned());
        }
    }
    Some((method, target, h))
}

/// 몸(zip)을 임시 파일로 — 크기를 알고 보낸 것만
fn receive(r: &mut impl Read, h: &HashMap<String, String>, tmp: &Path) -> Result<PathBuf, String> {
    if h.contains_key("transfer-encoding") {
        return Err(crate::lang::t("크기를 알 수 없는 묶음이에요").into());
    }
    let len: u64 = h.get("content-length").and_then(|v| v.parse().ok()).ok_or(crate::lang::t("묶음 크기가 없어요"))?;
    if len == 0 {
        return Err(crate::lang::t("빈 묶음이에요").into());
    }
    if len > MAX_BODY {
        return Err(crate::lang::t("묶음이 너무 커요(200MB 넘음)").into());
    }
    std::fs::create_dir_all(tmp).map_err(|e| crate::lang::tf("저장할 폴더를 못 만들었어요: {e}", &[("e", &e)]))?;
    static N: AtomicUsize = AtomicUsize::new(0);
    let file = tmp.join(format!(".studio-in-{}-{}.zip", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    let mut f = std::fs::File::create(&file).map_err(|e| crate::lang::tf("저장하지 못했어요: {e}", &[("e", &e)]))?;
    let got = std::io::copy(&mut r.take(len), &mut f).unwrap_or(0);
    drop(f);
    if got != len {
        let _ = std::fs::remove_file(&file);
        return Err(crate::lang::t("묶음을 다 받지 못했어요 — 다시 보내 주세요").into());
    }
    Ok(file)
}

fn cors(origin: &str) -> String {
    format!("Access-Control-Allow-Origin: {origin}\r\nVary: Origin\r\n")
}

fn reply(w: &mut impl Write, status: &str, origin: Option<&str>, body: &str) {
    let _ = write!(
        w,
        "HTTP/1.1 {status}\r\n{}Content-Type: application/json; charset=utf-8\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        origin.map(cors).unwrap_or_default(),
        body.len()
    );
    let _ = w.flush();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    fn ask(port: u16, req: &[u8]) -> String {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.write_all(req).unwrap();
        let _ = s.shutdown(std::net::Shutdown::Write); // 다 보냄
        let mut out = String::new();
        s.read_to_string(&mut out).unwrap();
        out
    }

    #[test]
    fn endless_line_is_dropped() {
        let mut long = std::io::Cursor::new(vec![b'a'; 4 << 20]);
        assert!(head(&mut long).is_none());
        assert!(long.position() <= MAX_HEAD as u64 + 1, "{} 까지 읽음", long.position());
        let mut long = std::io::Cursor::new([b"GET / HTTP/1.1\r\nX: ".to_vec(), vec![b'a'; 4 << 20]].concat());
        assert!(head(&mut long).is_none() && long.position() <= MAX_HEAD as u64 + 1);
        assert!(head(&mut std::io::Cursor::new(b"GET /pet/hello HTTP/1.1\r\nHost: x\r\n\r\n")).is_some());
    }

    #[test]
    fn studio_receive() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let tmp = std::env::temp_dir().join(format!("mypet-make-{}", std::process::id()));
        let seen: Arc<Mutex<Vec<(Vec<u8>, Option<String>, Option<String>)>>> = Arc::default();
        let s2 = seen.clone();
        let hooks = Arc::new(Hooks {
            import: Box::new(move |f: &Path, prev: Option<&str>, base: Option<&str>| {
                s2.lock().unwrap().push((std::fs::read(f).unwrap(), prev.map(str::to_owned), base.map(str::to_owned)));
                Ok(("u00000000ab".to_owned(), "복댕이".to_owned(), 12))
            }),
            done: Box::new(|id: &str, name: &str| format!("{name}({id}) 바뀜")),
            remove: Box::new(|id: &str| if id == "u00000000ab" { Ok("지웠어요".to_owned()) } else { Err("없는 캐릭터예요".to_owned()) }),
        });
        let t = tmp.clone();
        std::thread::spawn(move || serve(l, port, t, "9.9.9", hooks));
        let o = "mypet://localhost";

        // 사전 확인: 사설망(PNA) 허락까지
        let pre = ask(port, format!("OPTIONS /pet/import HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: {o}\r\nAccess-Control-Request-Method: POST\r\nAccess-Control-Request-Private-Network: true\r\n\r\n").as_bytes());
        assert!(pre.starts_with("HTTP/1.1 204"), "{pre}");
        assert!(pre.contains(&format!("Access-Control-Allow-Origin: {o}")) && pre.contains("Access-Control-Allow-Private-Network: true"), "{pre}");

        let hi = ask(port, format!("GET /pet/hello HTTP/1.1\r\nHost: localhost:{port}\r\nOrigin: {o}\r\n\r\n").as_bytes());
        assert!(hi.starts_with("HTTP/1.1 200") && hi.contains("\"app\":\"iconpet\"") && hi.contains("9.9.9"), "{hi}");

        // 윈도우 앱 안 창 주소도 받음(받은 주소를 그대로 돌려줌)
        let f = "http://mypet.localhost";
        let pre2 = ask(port, format!("OPTIONS /pet/import HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: {f}\r\nAccess-Control-Request-Method: POST\r\n\r\n").as_bytes());
        assert!(pre2.starts_with("HTTP/1.1 204") && pre2.contains(&format!("Access-Control-Allow-Origin: {f}")), "{pre2}");
        let hi2 = ask(port, format!("GET /pet/hello HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: {f}\r\n\r\n").as_bytes());
        assert!(hi2.starts_with("HTTP/1.1 200") && hi2.contains(&format!("Access-Control-Allow-Origin: {f}")), "{hi2}");
        // 다른 사이트·주소는 안 받음
        for old in ["work", "files"].map(|h| format!("https://{h}.{}", "example.com")) {
            let r = ask(port, format!("GET /pet/hello HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: {old}\r\n\r\n").as_bytes());
            assert!(r.starts_with("HTTP/1.1 403"), "{r}");
        }
        let bad = ask(port, format!("GET /pet/hello HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: https://evil.example\r\n\r\n").as_bytes());
        assert!(bad.starts_with("HTTP/1.1 403") && !bad.contains("Allow-Origin"), "{bad}");
        let none = ask(port, format!("GET /pet/hello HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n").as_bytes());
        assert!(none.starts_with("HTTP/1.1 403"), "{none}");
        let rebind = ask(port, format!("GET /pet/hello HTTP/1.1\r\nHost: evil.example:{port}\r\nOrigin: {o}\r\n\r\n").as_bytes());
        assert!(rebind.starts_with("HTTP/1.1 403"), "{rebind}");

        // 묶음 보내기: 몸 그대로 넣기에 감 · 지난번 번호 · 임시 파일은 지움
        let body = b"PK\x03\x04fake-zip-bytes";
        let mut req = format!("POST /pet/import?prev=u00000000ab HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: {o}\r\nContent-Type: application/zip\r\nContent-Length: {}\r\n\r\n", body.len()).into_bytes();
        req.extend_from_slice(body);
        let res = ask(port, &req);
        assert!(res.contains("\"ok\":true") && res.contains("\"count\":12") && res.contains("복댕이(u00000000ab) 바뀜"), "{res}");
        assert_eq!(seen.lock().unwrap()[0], (body.to_vec(), Some("u00000000ab".to_owned()), None));
        // 기본 펫에 동작 더하기(?base=rooki)
        let mut req = format!("POST /pet/import?base=rooki HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: {o}\r\nContent-Length: {}\r\n\r\n", body.len()).into_bytes();
        req.extend_from_slice(body);
        assert!(ask(port, &req).contains("\"ok\":true"));
        assert_eq!(seen.lock().unwrap()[1], (body.to_vec(), None, Some("rooki".to_owned())));
        // 지우기(DELETE) — 사전 확인도 DELETE 를 허락
        let pre3 = ask(port, format!("OPTIONS /pet/u00000000ab HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: {f}\r\nAccess-Control-Request-Method: DELETE\r\n\r\n").as_bytes());
        assert!(pre3.contains("DELETE"), "{pre3}");
        let del = ask(port, format!("DELETE /pet/u00000000ab HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: {f}\r\n\r\n").as_bytes());
        assert!(del.contains("\"ok\":true") && del.contains("지웠어요"), "{del}");
        let del2 = ask(port, format!("DELETE /pet/u00000000zz HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: {f}\r\n\r\n").as_bytes());
        assert!(del2.contains("\"ok\":false"), "{del2}");
        assert!(std::fs::read_dir(&tmp).map(|d| d.count()).unwrap_or(0) == 0, "임시 파일이 남음");

        // 다 못 받은 몸·크기 없는 몸은 안 넣음
        let short = ask(port, format!("POST /pet/import HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: {o}\r\nContent-Length: 999\r\n\r\nPK").as_bytes());
        assert!(short.contains("\"ok\":false"), "{short}");
        let chunked = ask(port, format!("POST /pet/import HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: {o}\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\n").as_bytes());
        assert!(chunked.contains("\"ok\":false"), "{chunked}");
        assert_eq!(seen.lock().unwrap().len(), 2);
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
