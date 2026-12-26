//! 바탕화면 아이콘을 휴지통으로(게임 모드에서 아이콘을 계속 때리면 부서지고, 지울지 물음).
//! 펫 화면(게임 모드)에서 아이콘을 부수고 사람이 [휴지통으로]를 누르면 `{"cmd":"icon_trash","id":..}` 가 옴.
//! 윈도우는 trash_win.rs 가 따로 된 실에서 보내고, 맥은 아직 안 함.
//! 여기는 운영체제와 상관없는 것만: 알리는 말, 아이콘 이름 ↔ 바탕화면 항목 맞추기, 항목이 어느 바탕화면의 파일인지.
//! 영구 삭제는 절대 하지 않는다 — 휴지통으로 못 가는 것이면 지우지 않고 까닭을 돌려준다.
#![cfg_attr(not(windows), allow(dead_code))]

// 펫 화면에 그대로 보일 말
pub const TRASH_OK: &str = "휴지통으로 보냈어요 — 휴지통에서 되살릴 수 있어요";
pub const TRASH_GONE: &str = "아이콘 목록이 바뀌었어요 — 다시 해 보세요";
pub const TRASH_NOT_FOUND: &str = "바탕화면에서 이 아이콘을 찾지 못해 지우지 않았어요";
pub const TRASH_SAME_NAME: &str = "같은 이름의 아이콘이 둘 이상이라 지우지 않았어요";
pub const TRASH_VIRTUAL: &str = "이 아이콘은 지울 수 없어요(파일이 아닌 바탕화면 항목)";
pub const TRASH_SHARED: &str = "다른 사용자도 쓰는 아이콘이라 지울 수 없어요";
pub const TRASH_NO_RIGHT: &str = "지울 권한이 없어요";
pub const TRASH_IN_USE: &str = "다른 프로그램이 쓰는 중이라 지우지 않았어요";
pub const TRASH_NO_BIN: &str = "휴지통으로 보낼 수 없어 지우지 않았어요(휴지통이 없는 드라이브이거나 너무 커서 영구 삭제가 될 수 있어요)";
pub const TRASH_NUKED: &str = "휴지통에 남지 않았어요 — 영구 삭제됐을 수 있어요";
pub const TRASH_FAIL: &str = "휴지통으로 보내지 못했어요";
#[cfg_attr(windows, allow(dead_code))]
pub const TRASH_MAC: &str = "맥은 아직 안 돼요";

/// 펫 화면에 보일 말 — 위 한국어 말(뒤에 " (코드)" 가 붙어도)을 앱 언어로. 비교·시험은 한국어 상수로 하고 내보낼 때만 부름
pub fn shown(msg: &str) -> String {
    let all: [(&str, &str); 12] = [
        (TRASH_OK, crate::lang::t("휴지통으로 보냈어요 — 휴지통에서 되살릴 수 있어요")),
        (TRASH_GONE, crate::lang::t("아이콘 목록이 바뀌었어요 — 다시 해 보세요")),
        (TRASH_NOT_FOUND, crate::lang::t("바탕화면에서 이 아이콘을 찾지 못해 지우지 않았어요")),
        (TRASH_SAME_NAME, crate::lang::t("같은 이름의 아이콘이 둘 이상이라 지우지 않았어요")),
        (TRASH_VIRTUAL, crate::lang::t("이 아이콘은 지울 수 없어요(파일이 아닌 바탕화면 항목)")),
        (TRASH_SHARED, crate::lang::t("다른 사용자도 쓰는 아이콘이라 지울 수 없어요")),
        (TRASH_NO_RIGHT, crate::lang::t("지울 권한이 없어요")),
        (TRASH_IN_USE, crate::lang::t("다른 프로그램이 쓰는 중이라 지우지 않았어요")),
        (TRASH_NO_BIN, crate::lang::t("휴지통으로 보낼 수 없어 지우지 않았어요(휴지통이 없는 드라이브이거나 너무 커서 영구 삭제가 될 수 있어요)")),
        (TRASH_NUKED, crate::lang::t("휴지통에 남지 않았어요 — 영구 삭제됐을 수 있어요")),
        (TRASH_FAIL, crate::lang::t("휴지통으로 보내지 못했어요")),
        (TRASH_MAC, crate::lang::t("맥은 아직 안 돼요")),
    ];
    for (ko, shown) in all {
        if let Some(rest) = msg.strip_prefix(ko) {
            if rest.is_empty() || rest.starts_with(" (") {
                return format!("{shown}{rest}");
            }
        }
    }
    msg.to_owned()
}

/// 바탕화면 셸 항목 하나(사용자 바탕화면 + 공용 바탕화면 + 내 PC·휴지통 같은 가상 항목이 한 목록)
#[derive(Debug, Clone, PartialEq)]
pub struct DeskItem {
    /// 보이는 이름(셸 표시 이름 SHGDN_NORMAL — 확장자 숨김 설정을 따름: "보고서.docx" → "보고서")
    pub name: String,
    /// 셸 경로(SHGDN_FORPARSING) — 파일·폴더는 "C:\…\바탕 화면\보고서.docx", 가상 항목은 "::{…}"
    pub parse: String,
}

/// 항목이 있는 바탕화면 폴더
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// 이 사용자 바탕화면
    User,
    /// 공용 바탕화면(C:\Users\Public\Desktop — 지우려면 관리자)
    Public,
}

/// 이름 비교용: 보이지 않는 방향·폭 없는 글자를 빼고 앞뒤 빈칸을 뺌
fn clean(s: &str) -> String {
    s.chars()
        .filter(|c| !matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}'))
        .collect::<String>()
        .trim()
        .to_owned()
}

/// 바탕화면 아이콘 이름(label)에 맞는 셸 항목 하나. 셸 표시 이름(확장자 숨김이면 확장자 없는 이름)이 같은 것만 맞음.
/// `on_screen` = 바탕화면 목록에 같은 이름 아이콘이 몇 개 보이는지. 둘 이상이거나 셸 항목이 둘 이상 맞으면 어느 것인지 몰라 지우지 않음
pub fn match_desk_item<'a>(label: &str, on_screen: usize, items: &'a [DeskItem]) -> Result<&'a DeskItem, &'static str> {
    let want = clean(label);
    if want.is_empty() {
        return Err(TRASH_NOT_FOUND);
    }
    if on_screen > 1 {
        return Err(TRASH_SAME_NAME);
    }
    let mut hit = items.iter().filter(|d| clean(&d.name) == want);
    match (hit.next(), hit.next()) {
        (Some(d), None) => Ok(d),
        (Some(_), Some(_)) => Err(TRASH_SAME_NAME),
        (None, _) => Err(TRASH_NOT_FOUND),
    }
}

/// 드라이브 글자로 시작하는 보통 경로(C:\…)인가 — "::{…}"(가상 항목)·네트워크(\\…)·"\\?\" 는 아님
fn drive_path(p: &str) -> bool {
    let b = p.as_bytes();
    b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\'
}

/// 셸 경로가 바탕화면 폴더(사용자·공용) 바로 아래의 파일·폴더면 어느 쪽인지. 가상 항목(내 PC·휴지통·네트워크·제어판),
/// 바탕화면에 보이는 사용자 폴더(C:\Users\이름) 같은 것은 None — 지우지 않음
pub fn desktop_place(parse: &str, user: &str, public: &str) -> Option<Place> {
    let p = parse.trim();
    if !drive_path(p) {
        return None;
    }
    let (dir, name) = p.rsplit_once('\\')?;
    if name.is_empty() || name == "." || name == ".." {
        return None;
    }
    let same = |a: &str, b: &str| {
        let b = b.trim().trim_end_matches('\\');
        !b.is_empty() && a.trim_end_matches('\\').to_lowercase() == b.to_lowercase()
    };
    if same(dir, user) {
        Some(Place::User)
    } else if same(dir, public) {
        Some(Place::Public)
    } else {
        None
    }
}

/// 휴지통으로 보내도 되는 항목인가 — 그 사람 자기 바탕화면의 파일·바로가기만.
/// 공용 바탕화면(C:\Users\Public\Desktop)은 다른 사용자도 보는 아이콘이라 그 계정에 지울 권한이 있어도 거절, 가상 항목도 거절
pub fn own_desktop(parse: &str, user: &str, public: &str) -> Result<(), &'static str> {
    match desktop_place(parse, user, public) {
        Some(Place::User) => Ok(()),
        Some(Place::Public) => Err(TRASH_SHARED),
        None => Err(TRASH_VIRTUAL),
    }
}

/// 드라이브 뿌리("C:\…" → "C:\") — 휴지통이 있는 드라이브인지 볼 때. 드라이브 글자 경로가 아니면 None
pub fn drive_root(p: &str) -> Option<String> {
    drive_path(p).then(|| p[..3].to_owned())
}

/// 맥(그 밖): 아이콘을 보내지 않음
#[cfg(not(windows))]
pub fn trash_icon(id: u64) -> (bool, String) {
    crate::config::log(format!("펫 아이콘 휴지통: 번호 {id} → {TRASH_MAC}"));
    (false, shown(TRASH_MAC))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(name: &str, parse: &str) -> DeskItem {
        DeskItem { name: name.to_owned(), parse: parse.to_owned() }
    }

    const USER: &str = r"C:\Users\철수\OneDrive\바탕 화면";
    const PUBLIC: &str = r"C:\Users\Public\Desktop";

    #[test]
    fn match_hidden_extension() {
        // 확장자 숨김: 셸 표시 이름이 "보고서" → 아이콘 이름 "보고서" 로 맞음
        let items = [
            item("내 PC", "::{20D04FE0-3AEA-1069-A2D8-08002B30309D}"),
            item("보고서", r"C:\Users\철수\OneDrive\바탕 화면\보고서.docx"),
            item("Chrome", r"C:\Users\Public\Desktop\Chrome.lnk"),
        ];
        assert_eq!(match_desk_item("보고서", 1, &items), Ok(&items[1]));
        assert_eq!(match_desk_item("Chrome", 1, &items), Ok(&items[2]));
        // 보이지 않는 방향 글자·앞뒤 빈칸은 봐 줌
        assert_eq!(match_desk_item("\u{200e}보고서 ", 1, &items), Ok(&items[1]));
        // 확장자가 보이는 설정이면 셸 이름도 확장자까지 → 그대로 맞음
        let shown = [item("보고서.docx", r"C:\Users\철수\OneDrive\바탕 화면\보고서.docx")];
        assert_eq!(match_desk_item("보고서.docx", 1, &shown), Ok(&shown[0]));
        // 확장자만 빼고 맞추지는 않음(다른 아이콘을 지울 수 있어서) — 셸 이름이 같아야
        assert_eq!(match_desk_item("보고서", 1, &shown), Err(TRASH_NOT_FOUND));
    }

    #[test]
    fn match_same_name_refuses() {
        // 확장자 숨김에서 보고서.docx·보고서.pdf → 둘 다 "보고서"
        let items = [item("보고서", r"C:\D\보고서.docx"), item("보고서", r"C:\D\보고서.pdf")];
        assert_eq!(match_desk_item("보고서", 1, &items), Err(TRASH_SAME_NAME));
        // 사용자·공용 바탕화면에 같은 이름
        let items = [item("메모", r"C:\U\Desktop\메모.txt"), item("메모", r"C:\Users\Public\Desktop\메모.txt")];
        assert_eq!(match_desk_item("메모", 1, &items), Err(TRASH_SAME_NAME));
        // 화면에 같은 이름 아이콘이 둘 보이면 셸 항목이 하나여도 지우지 않음
        let one = [item("메모", r"C:\U\Desktop\메모.txt")];
        assert_eq!(match_desk_item("메모", 2, &one), Err(TRASH_SAME_NAME));
    }

    #[test]
    fn match_not_found() {
        let items = [item("메모", r"C:\U\Desktop\메모.txt")];
        assert_eq!(match_desk_item("일기", 1, &items), Err(TRASH_NOT_FOUND));
        assert_eq!(match_desk_item("", 1, &items), Err(TRASH_NOT_FOUND));
        assert_eq!(match_desk_item("메모", 1, &[]), Err(TRASH_NOT_FOUND));
        // 대소문자가 다르면 다른 이름으로 봄(셸 이름 그대로 보이므로)
        let items = [item("Memo", r"C:\U\Desktop\Memo.txt")];
        assert_eq!(match_desk_item("memo", 1, &items), Err(TRASH_NOT_FOUND));
    }

    #[test]
    fn place_of_items() {
        assert_eq!(desktop_place(r"C:\Users\철수\OneDrive\바탕 화면\보고서.docx", USER, PUBLIC), Some(Place::User));
        assert_eq!(desktop_place(r"c:\users\public\desktop\Chrome.lnk", USER, PUBLIC), Some(Place::Public));
        // 바탕화면 폴더 끝에 \ 가 붙어 있어도
        assert_eq!(desktop_place(r"C:\Users\Public\Desktop\새 폴더", USER, r"C:\Users\Public\Desktop\"), Some(Place::Public));
        // 가상 항목(내 PC·휴지통·네트워크)·사용자 폴더·더 깊은 곳·네트워크 경로는 아님
        assert_eq!(desktop_place("::{645FF040-5081-101B-9F08-00AA002F954E}", USER, PUBLIC), None);
        assert_eq!(desktop_place(r"C:\Users\철수", USER, PUBLIC), None);
        assert_eq!(desktop_place(r"C:\Users\철수\OneDrive\바탕 화면\폴더\안.txt", USER, PUBLIC), None);
        assert_eq!(desktop_place(r"\\nas\home\Desktop\a.txt", r"\\nas\home\Desktop", PUBLIC), None);
        assert_eq!(desktop_place(r"C:\Users\Public\Desktop\", USER, PUBLIC), None);
        // 바탕화면 폴더를 못 읽었으면(빈 글) 아무것도 맞지 않음
        assert_eq!(desktop_place(r"C:\a.txt", "", ""), None);
    }

    #[test]
    fn only_own_desktop() {
        // 자기 바탕화면 파일·바로가기만 휴지통으로
        assert_eq!(own_desktop(r"C:\Users\철수\OneDrive\바탕 화면\보고서.docx", USER, PUBLIC), Ok(()));
        // 공용 바탕화면(Edge·Chrome 바로가기 등)은 권한이 있어도 거절
        assert_eq!(own_desktop(r"C:\Users\Public\Desktop\Microsoft Edge.lnk", USER, PUBLIC), Err(TRASH_SHARED));
        assert_eq!(own_desktop(r"c:\users\public\desktop\Chrome.lnk", USER, PUBLIC), Err(TRASH_SHARED));
        // 가상 항목(휴지통·내 PC)은 그대로 '파일이 아닌 항목'
        assert_eq!(own_desktop("::{645FF040-5081-101B-9F08-00AA002F954E}", USER, PUBLIC), Err(TRASH_VIRTUAL));
    }

    #[cfg(not(windows))]
    #[test]
    fn mac_says_not_yet() {
        assert_eq!(trash_icon(5), (false, shown(TRASH_MAC)));
    }

    #[test]
    fn roots() {
        assert_eq!(drive_root(r"C:\Users\Public\Desktop\a.lnk").as_deref(), Some(r"C:\"));
        assert_eq!(drive_root(r"\\nas\share\a.txt"), None);
        assert_eq!(drive_root("::{20D04FE0-3AEA-1069-A2D8-08002B30309D}"), None);
    }
}
