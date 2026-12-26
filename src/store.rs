//! 마이크로소프트 스토어 판(윈도우 MSIX) — 빌드 기능 `store` 하나로 켬(scripts/build-win.sh --store · packaging/store/).
//!
//! 사이트 판과 다른 점 셋(나머지는 그대로):
//! · 스스로 업데이트를 끔 — 새 판은 스토어가 바꿔 줌(update::enabled 가 false → 설정·트레이에 "스토어에서 업데이트돼요").
//! · 스스로 깔기(install.rs setup)를 건너뜀 — 프로그램은 MSIX 가 깔고(시작 메뉴 칸·앱 목록·지우기도 스토어가), 앱은 자료 폴더만 정함.
//! · 로그인할 때 켜기는 레지스트리 Run 대신 매니페스트의 windows.startupTask(IconPetStartup) — platform/win.rs set_autostart.
//! 사이트 판(기능 `store` 없이 빌드)은 이 파일의 어느 것도 타지 않음.

/// 이 빌드가 스토어 판인가
pub const fn on() -> bool {
    cfg!(feature = "store")
}

/// 설정·트레이에 보일 한 줄(업데이트 칸)
pub const UPDATE_NOTE: &str = "스토어에서 업데이트돼요";

/// 매니페스트(packaging/store/AppxManifest.xml.in)의 시작 프로그램 이름 — 바꾸면 둘 다
pub const STARTUP_TASK_ID: &str = "IconPetStartup";

#[cfg(test)]
mod tests {
    /// 스토어 판은 시험용 환경값이 있어도 스스로 업데이트하지 않음(사이트 판은 이 시험이 아무것도 보지 않음)
    #[test]
    fn store_build_never_self_updates() {
        if super::on() {
            unsafe { std::env::set_var("MYPET_UPDATE_TEST", "1") };
            assert!(!crate::update::enabled());
        }
    }
}
