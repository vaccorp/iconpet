//! 트레이(윈도우)·메뉴 막대(맥) 아이콘과 메뉴. 펫을 오른쪽 클릭해도 같은 메뉴.
//! 아이콘은 첫 펫 캐릭터의 얼굴(assets/characters/<캐릭터>/icon-*.png). 펫마다 캐릭터·이름·성격·AI 는 대화창에서.
//! 글자는 앱 언어로(lang::t — 한국어면 한국어, 그 밖은 영어). 설정에서 언어를 바꾸면 relabel 로 다시 씀.

use crate::lang;

use tray_icon::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};

/// 트레이의 펫 크기 고르기(%) — 대화창 설정에선 60~300 을 끌어서
pub const SIZES: [(u32, &str); 6] = [(75, "작게"), (100, "보통"), (130, "크게"), (160, "아주 크게"), (220, "더 크게"), (300, "가장 크게")];

pub struct TrayMenu {
    pub menu: Menu,
    pub chat: MenuItem,
    pub setup: MenuItem,
    /// 펫 추가 — 한 마리 = AI 세션 하나 더
    pub add: MenuItem,
    pub show: MenuItem,
    pub wander: CheckMenuItem,
    pub names: CheckMenuItem,
    pub fullscreen: CheckMenuItem,
    /// 마우스 무시 — 펫이 클릭을 안 받음(이걸 켜면 펫을 못 누르므로 트레이에서도 끌 수 있게)
    pub mouse_ignore: CheckMenuItem,
    /// 말로 부르기(마이크)
    pub voice: CheckMenuItem,
    /// 펫 크기(SIZES 순서)
    pub sizes: Vec<(u32, CheckMenuItem)>,
    pub monitor: MenuItem,
    pub folder: MenuItem,
    pub autostart: CheckMenuItem,
    pub logs: MenuItem,
    /// 지금 업데이트(새 판이 있으면 받아 곧장 바꿈)
    pub update: MenuItem,
    pub quit: MenuItem,
    /// 이 펫 설정(펫을 오른쪽 클릭하면 그 펫, 트레이에서는 지금 고른 펫)
    pub pet_set: MenuItem,
    /// 표현 보기(펫을 오른쪽 클릭하면 그 펫이 그 표현을 해 보임) — (동작 이름, 항목). "all" = 모두 차례로
    pub shows: Vec<(&'static str, MenuItem)>,
    show_menu: Submenu,
    size_menu: Submenu,
}

/// 표현 보기 차례
pub const SHOWS: [(&str, &str); 15] = [
    ("all", "모두 차례로"),
    ("hello", "반가워요"),
    ("cheer", "다 했어요(기쁨)"),
    ("love", "좋아해요"),
    ("shy", "부끄러워요"),
    ("surprised", "놀랐어요"),
    ("sad", "슬퍼요"),
    ("ouch", "아파요"),
    ("angry", "화났어요"),
    ("bored", "심심해요"),
    ("think", "생각 중"),
    ("work", "일하는 중"),
    ("sleep", "자는 중"),
    ("jump", "폴짝"),
    ("dance", "춤"),
];

impl TrayMenu {
    #[allow(clippy::too_many_arguments)]
    pub fn new(hidden: bool, autostart: bool, wander: bool, names: bool, fullscreen: bool, size: u32, voice: bool, mouse_ignore: bool) -> Self {
        let menu = Menu::new();
        let chat = MenuItem::new(lang::t("대화창 열기"), true, None);
        let pet_set = MenuItem::new(lang::t("펫 설정…"), true, None);
        let shows: Vec<(&'static str, MenuItem)> = SHOWS.iter().map(|(id, n)| (*id, MenuItem::new(lang::t(*n), true, None))).collect();
        let show_menu = Submenu::new(lang::t("표현 보기"), true);
        for (i, (_, it)) in shows.iter().enumerate() {
            let _ = show_menu.append(it);
            if i == 0 {
                let _ = show_menu.append(&PredefinedMenuItem::separator());
            }
        }
        let add = MenuItem::new(lang::t("새 펫 만들기…"), true, None);
        let setup = MenuItem::new(lang::t("AI 연결…"), true, None);
        let show = MenuItem::new(show_label(hidden), true, None);
        let wander = CheckMenuItem::new(lang::t("바탕화면에서 돌아다니기"), true, wander, None);
        let names = CheckMenuItem::new(lang::t("이름 보이기"), true, names, None);
        let voice = CheckMenuItem::new(lang::t("말로 부르기"), true, voice, None);
        let fullscreen = CheckMenuItem::new(lang::t("전체 화면에서도 보이기"), true, fullscreen, None);
        let mouse_ignore = CheckMenuItem::new(lang::t("마우스 무시"), true, mouse_ignore, None);
        let sizes: Vec<(u32, CheckMenuItem)> = SIZES.iter().map(|(v, n)| (*v, CheckMenuItem::new(lang::t(*n), true, *v == size, None))).collect();
        let size_menu = Submenu::new(lang::t("펫 크기"), true);
        for (_, it) in &sizes {
            let _ = size_menu.append(it);
        }
        let monitor = MenuItem::new(lang::t("다른 모니터로 옮기기"), true, None);
        let autostart = CheckMenuItem::new(lang::t("로그인할 때 켜기"), true, autostart, None);
        let folder = MenuItem::new(lang::t("작업 폴더 열기"), true, None);
        let logs = MenuItem::new(lang::t("아이콘펫 폴더 열기"), true, None);
        // 스스로 업데이트하지 않는 판(스토어 판·직접 빌드한 판)은 까닭만 적힌, 누를 수 없는 한 줄
        let update = MenuItem::new(lang::t(crate::update::off_note().unwrap_or("지금 업데이트")), crate::update::off_note().is_none(), None);
        let quit = MenuItem::new(lang::t("끝내기"), true, None);
        let _ = menu.append_items(&[
            &chat,
            &pet_set,
            &show_menu,
            &add,
            &setup,
            &PredefinedMenuItem::separator(),
            &wander,
            &names,
            &voice,
            &fullscreen,
            &mouse_ignore,
            &size_menu,
            &monitor,
            &show,
            &PredefinedMenuItem::separator(),
            &autostart,
            &folder,
            &logs,
            &update,
            &PredefinedMenuItem::separator(),
            &quit,
        ]);
        Self { menu, chat, setup, add, show, wander, names, fullscreen, mouse_ignore, voice, sizes, monitor, folder, autostart, logs, update, quit, pet_set, shows, show_menu, size_menu }
    }

    /// 앱 언어가 바뀜(설정 › 언어) — 메뉴 글자를 그 말로 다시 씀(체크는 그대로)
    pub fn relabel(&self, hidden: bool) {
        let texts: [(&MenuItem, &'static str); 10] = [
            (&self.chat, "대화창 열기"),
            (&self.pet_set, "펫 설정…"),
            (&self.add, "새 펫 만들기…"),
            (&self.setup, "AI 연결…"),
            (&self.monitor, "다른 모니터로 옮기기"),
            (&self.folder, "작업 폴더 열기"),
            (&self.logs, "아이콘펫 폴더 열기"),
            (&self.update, crate::update::off_note().unwrap_or("지금 업데이트")),
            (&self.quit, "끝내기"),
            (&self.show, show_label_ko(hidden)),
        ];
        for (it, ko) in texts {
            it.set_text(lang::t(ko));
        }
        let checks: [(&CheckMenuItem, &'static str); 6] = [
            (&self.wander, "바탕화면에서 돌아다니기"),
            (&self.names, "이름 보이기"),
            (&self.voice, "말로 부르기"),
            (&self.fullscreen, "전체 화면에서도 보이기"),
            (&self.mouse_ignore, "마우스 무시"),
            (&self.autostart, "로그인할 때 켜기"),
        ];
        for (it, ko) in checks {
            it.set_text(lang::t(ko));
        }
        for ((_, it), (_, ko)) in self.sizes.iter().zip(SIZES.iter()) {
            it.set_text(lang::t(ko));
        }
        for ((_, it), (_, ko)) in self.shows.iter().zip(SHOWS.iter()) {
            it.set_text(lang::t(ko));
        }
        self.show_menu.set_text(lang::t("표현 보기"));
        self.size_menu.set_text(lang::t("펫 크기"));
    }

    /// 고른 크기에 체크(트레이에 없는 크기면 모두 끔)
    pub fn set_size(&self, size: u32) {
        for (v, it) in &self.sizes {
            it.set_checked(*v == size);
        }
    }

    pub fn set_hidden(&self, hidden: bool) {
        self.show.set_text(show_label(hidden));
    }
}

fn show_label(hidden: bool) -> &'static str {
    lang::t(show_label_ko(hidden))
}

fn show_label_ko(hidden: bool) -> &'static str {
    if hidden { "펫 보이기" } else { "펫 숨기기" }
}

/// 앱 아이콘의 작은 칸(글자 없는 루키 부분 — 16·24·32·44·64)
pub fn app_rgba(n: u32) -> Option<(Vec<u8>, u32, u32)> {
    crate::assets::rgba(&format!("app-icon/small-{n}.png"))
}

/// 트레이·메뉴 막대 아이콘 = 앱 아이콘 작은 칸(맥은 메뉴 막대 높이에 맞춰 시스템이 줄임)
pub fn icon() -> Option<tray_icon::Icon> {
    let n = if cfg!(target_os = "macos") { 44 } else { 32 };
    let (px, w, h) = app_rgba(n)?;
    tray_icon::Icon::from_rgba(px, w, h).ok()
}
