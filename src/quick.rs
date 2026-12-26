//! 바로 열기.
//! 대화창 아래 칸에서 바탕화면 아이콘·바로가기를 눌러 엶. AI 연결과 상관없이 늘 씀.
//! 목록 = 바탕화면에 보이는 것(윈도우: 셸 바탕화면 = 사용자·공용 바탕화면의 파일·폴더·바로가기 + 화면에 보이는 내 PC·휴지통 같은 항목,
//! 맥: ~/Desktop). 그림 = 운영체제 아이콘 그대로. 읽기는 따로 된 실에서(대화창이 안 멈춤).
//! 자주 연 차례는 이 컴퓨터의 quick.json 에만 남김(바깥으로 보내지 않음). 앱이 읽어 둔 목록에 있는 것만 엶(대화창이 보낸 아무 경로나 열지 않음).

use serde_json::{Map, Value, json};
use std::collections::HashMap;

/// 바탕화면 항목 하나(운영체제가 읽은 그대로)
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    /// 여는 열쇠 — 파일·폴더는 경로, 윈도우 가상 항목(내 PC·휴지통)은 "::{…}"
    pub id: String,
    /// 바탕화면에 보이는 이름
    pub name: String,
    /// 아이콘 PNG(못 뽑으면 없음 — 대화창이 첫 글자 칸으로)
    pub icon: Option<Vec<u8>>,
}

/// 자주 연 기록: 열쇠 → (연 횟수, 마지막으로 연 때 — 초)
pub type Counts = HashMap<String, (u64, u64)>;

fn file() -> std::path::PathBuf {
    crate::config::data_dir().join("quick.json")
}

/// quick.json → 기록. 없거나 깨졌으면 빈 기록
pub fn load() -> Counts {
    std::fs::read(file()).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).map(|v| parse(&v)).unwrap_or_default()
}

/// {"열쇠": [횟수, 때]} 꼴만 받음
pub fn parse(v: &Value) -> Counts {
    let mut c = Counts::new();
    if let Some(o) = v.as_object() {
        for (k, x) in o {
            let n = x.get(0).and_then(Value::as_u64).unwrap_or(0);
            let at = x.get(1).and_then(Value::as_u64).unwrap_or(0);
            if !k.is_empty() && n > 0 {
                c.insert(k.clone(), (n, at));
            }
        }
    }
    c
}

pub fn to_json(c: &Counts) -> Value {
    let mut o = Map::new();
    for (k, (n, at)) in c {
        o.insert(k.clone(), json!([n, at]));
    }
    Value::Object(o)
}

pub fn save(c: &Counts) {
    crate::config::write_atomic(&file(), to_json(c).to_string().as_bytes());
}

/// 하나 엶 → 횟수 +1, 마지막 때 = now
pub fn bump(c: &mut Counts, id: &str, now: u64) {
    let e = c.entry(id.to_owned()).or_insert((0, 0));
    e.0 += 1;
    e.1 = now;
}

/// 차례: 많이 연 것 → 최근에 연 것 → 이름(대소문자 가리지 않음)
pub fn order(items: &mut [Item], c: &Counts) {
    let of = |i: &Item| c.get(&i.id).copied().unwrap_or((0, 0));
    items.sort_by(|a, b| {
        let (x, y) = (of(a), of(b));
        y.0.cmp(&x.0).then(y.1.cmp(&x.1)).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
}

/// 바탕화면에서 없어진 항목의 기록을 지움(기록이 끝없이 늘지 않게). 목록이 비었으면(못 읽음일 수 있음) 그대로. 바뀌었으면 true
pub fn prune(c: &mut Counts, items: &[Item]) -> bool {
    if items.is_empty() {
        return false;
    }
    let n = c.len();
    c.retain(|k, _| items.iter().any(|i| &i.id == k));
    c.len() != n
}

/// 바탕화면 셸 항목 중 넣을 것 고르기(윈도우 quick_win.rs). 항목 = (보이는 이름, 열쇠, 바탕화면 폴더 바로 아래 파일인지)
/// - 바탕화면 폴더(사용자·공용)의 파일·폴더·바로가기는 늘 넣음
/// - 가상 항목(열쇠가 '::{…}' — 내 PC·휴지통·네트워크 …)은 지금 바탕화면에 보이는 이름이 남아 있을 때만(아이콘 설정에서 끈 것은 안 띄움).
///   보이는 이름은 파일 항목이 먼저 가져가서, '네트워크'라는 바로가기가 있어도 꺼 둔 네트워크 아이콘이 따라 들어오지 않음
/// - 그 밖(사용자 폴더·OneDrive 같은 바탕화면 밖 경로)은 이름이 같아도 넣지 않음
#[cfg_attr(not(windows), allow(dead_code))]
pub fn pick(found: &[(String, String, bool)], shown: &[String]) -> Vec<bool> {
    let mut left: Vec<&str> = shown.iter().map(|s| s.trim()).collect();
    let mut take = |n: &str| match left.iter().position(|s| *s == n.trim()) {
        Some(i) => {
            left.swap_remove(i);
            true
        }
        None => false,
    };
    for (n, _, file) in found {
        if *file {
            take(n);
        }
    }
    found.iter().map(|(n, id, file)| *file || (id.starts_with("::") && take(n))).collect()
}

/// 지금 목록에 있는 열쇠면 그 항목(대화창이 보낸 열쇠를 그대로 믿지 않음)
pub fn known<'a>(items: &'a [Item], id: &str) -> Option<&'a Item> {
    if id.is_empty() {
        return None;
    }
    items.iter().find(|i| i.id == id)
}

/// 대화창에 보낼 목록(차례대로, 그림은 data 주소, n = 연 횟수)
pub fn to_view(items: &[Item], c: &Counts) -> Value {
    Value::Array(
        items
            .iter()
            .map(|i| {
                let icon = i.icon.as_ref().map(|b| format!("data:image/png;base64,{}", crate::voice::base64(b))).unwrap_or_default();
                json!({ "id": i.id, "name": i.name, "icon": icon, "n": c.get(&i.id).map_or(0, |x| x.0) })
            })
            .collect(),
    )
}

/// 바탕화면 항목을 읽음(따로 된 실에서 부를 것 — 그림 뽑기에 잠깐 걸림)
pub fn scan() -> Vec<Item> {
    #[cfg(windows)]
    {
        crate::platform::quick_items()
    }
    #[cfg(not(windows))]
    {
        mac_items()
    }
}

/// 엶 — 못 열면 까닭(대화창 알림)
pub fn open(id: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        crate::platform::quick_open(id)
    }
    #[cfg(not(windows))]
    {
        let p = std::path::Path::new(id);
        if !p.exists() {
            return Err(crate::lang::t("바탕화면에서 없어졌어요").to_owned());
        }
        crate::platform::open_path(p);
        Ok(())
    }
}

/// 맥: ~/Desktop 바로 아래(숨김 파일 빼고). 이름은 파인더처럼 .app 을 뗌
#[cfg(not(windows))]
fn mac_items() -> Vec<Item> {
    let Some(desk) = crate::config::home().map(|h| h.join("Desktop")) else { return Vec::new() };
    let Ok(rd) = std::fs::read_dir(&desk) else { return Vec::new() };
    let mut out = Vec::new();
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || name.ends_with(".localized") {
            continue;
        }
        let path = e.path();
        let shown = name.strip_suffix(".app").unwrap_or(&name).to_owned();
        #[cfg(target_os = "macos")]
        let icon = objc2::rc::autoreleasepool(|_| crate::platform::file_icon_png(&path, 64));
        #[cfg(not(target_os = "macos"))]
        let icon = None;
        out.push(Item { id: path.to_string_lossy().into_owned(), name: shown, icon });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn it(id: &str, name: &str) -> Item {
        Item { id: id.into(), name: name.into(), icon: None }
    }

    #[test]
    fn often_first_then_recent_then_name() {
        let mut l = vec![it("c", "크롬"), it("a", "메모장"), it("b", "계산기"), it("d", "Zoom"), it("e", "alpha")];
        let mut c = Counts::new();
        bump(&mut c, "a", 100);
        bump(&mut c, "a", 200);
        bump(&mut c, "b", 300); // 한 번이지만 최근
        bump(&mut c, "d", 150);
        order(&mut l, &c);
        let ids: Vec<&str> = l.iter().map(|i| i.id.as_str()).collect();
        // 두 번 연 메모장 → 한 번씩 연 것 중 최근(계산기 300 > Zoom 150) → 안 연 것은 이름 차례(alpha < 크롬)
        assert_eq!(ids, ["a", "b", "d", "e", "c"]);
    }

    #[test]
    fn counts_round_trip_and_bad_input() {
        let mut c = Counts::new();
        bump(&mut c, r"C:\Users\me\Desktop\Chrome.lnk", 10);
        bump(&mut c, "::{645FF040-5081-101B-9F08-00AA002F954E}", 20);
        bump(&mut c, "::{645FF040-5081-101B-9F08-00AA002F954E}", 30);
        let back = parse(&to_json(&c));
        assert_eq!(back, c);
        // 깨진 값·빈 열쇠·0번은 버림
        let bad = parse(&json!({ "": [3, 1], "x": "?", "y": [0, 5], "z": [2] }));
        assert_eq!(bad.len(), 1);
        assert_eq!(bad.get("z"), Some(&(2, 0)));
        assert!(parse(&json!([1, 2])).is_empty());
    }

    #[test]
    fn opens_only_listed() {
        let l = vec![it(r"C:\Users\me\Desktop\메모.txt", "메모"), it("::{20D04FE0-3AEA-1069-A2D8-08002B30309D}", "내 PC")];
        assert!(known(&l, r"C:\Users\me\Desktop\메모.txt").is_some());
        assert!(known(&l, "::{20D04FE0-3AEA-1069-A2D8-08002B30309D}").is_some());
        assert!(known(&l, r"C:\Windows\System32\cmd.exe").is_none(), "목록에 없는 경로는 열지 않음");
        assert!(known(&l, "").is_none());
    }

    #[test]
    fn view_has_icon_and_count() {
        let mut l = vec![Item { id: "a".into(), name: "가".into(), icon: Some(vec![1, 2, 3]) }, it("b", "나")];
        let mut c = Counts::new();
        bump(&mut c, "b", 5);
        order(&mut l, &c);
        let v = to_view(&l, &c);
        assert_eq!(v[0]["id"], "b");
        assert_eq!(v[0]["n"], 1);
        assert_eq!(v[0]["icon"], "");
        assert!(v[1]["icon"].as_str().unwrap().starts_with("data:image/png;base64,"));
    }

    #[test]
    fn picks_desktop_files_and_shown_virtual_items() {
        let f = |n: &str, id: &str, file: bool| (n.to_owned(), id.to_owned(), file);
        let found = [
            f("메모", r"C:\Users\철수\Desktop\메모.txt", true),
            f("휴지통", "::{645FF040-5081-101B-9F08-00AA002F954E}", false),
            f("내 PC", "::{20D04FE0-3AEA-1069-A2D8-08002B30309D}", false),
            f("네트워크", "::{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}", false), // 아이콘 설정에서 끔
            f("네트워크", r"C:\Users\철수\Desktop\네트워크.lnk", true),       // 같은 이름 바로가기
            f("철수", r"C:\Users\철수", false),                              // 사용자 폴더(바탕화면 밖)
            f("철수", r"C:\Users\철수\Desktop\철수", true),
            f("공용 파일", r"C:\Users\Public\Desktop\공용 파일.lnk", true),
        ];
        let shown: Vec<String> = ["메모", "휴지통", "내 PC", "네트워크", "철수", "공용 파일"].iter().map(|s| s.to_string()).collect();
        // 파일 항목은 모두, 가상 항목은 보이는 이름이 남은 휴지통·내 PC 만 — 네트워크(바로가기가 이름을 가져감)·사용자 폴더는 빠짐
        assert_eq!(pick(&found, &shown), [true, true, true, false, true, false, true, true]);
        // 바탕화면 아이콘을 못 읽으면(빈 목록) 파일 항목만
        assert_eq!(pick(&found, &[]), [true, false, false, false, true, false, true, true]);
    }

    #[test]
    fn prune_drops_gone_items_only_with_a_list() {
        let mut c = Counts::new();
        bump(&mut c, "a", 1);
        bump(&mut c, "gone", 2);
        assert!(!prune(&mut c, &[]), "목록이 비면(못 읽음일 수 있음) 그대로");
        assert_eq!(c.len(), 2);
        assert!(prune(&mut c, &[it("a", "가"), it("b", "나")]));
        assert_eq!(c.keys().collect::<Vec<_>>(), ["a"]);
        assert!(!prune(&mut c, &[it("a", "가")]));
    }

    /// 맥: 바탕화면 읽기가 숨김 파일을 빼고 그림을 붙임(바탕화면이 비었으면 빈 목록만 확인)
    #[cfg(target_os = "macos")]
    #[test]
    fn mac_desktop_reads() {
        let l = scan();
        assert!(l.iter().all(|i| !i.name.starts_with('.')));
        eprintln!("바탕화면 {}개 · 그림 있는 것 {}개", l.len(), l.iter().filter(|i| i.icon.is_some()).count());
    }
}
