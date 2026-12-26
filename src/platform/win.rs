//! 윈도우 — 창 자리(물리 픽셀)·마우스·열기·로그인할 때 켜기(HKCU Run)·로그인 콘솔·자식 프로그램 창 숨기기.

use crate::geom::{Rect, Screen};
use std::ffi::c_void;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;
use tao::platform::windows::WindowExtWindows;
use tao::window::Window;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CombineRgn, CreateRectRgn, DeleteObject, EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITORINFO,
    MonitorFromWindow, RGN_OR, SetWindowRgn,
};
use windows::Win32::System::Threading::{BELOW_NORMAL_PRIORITY_CLASS, GetCurrentProcessId};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
use windows::Win32::UI::Shell::{DefSubclassProc, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState, SetWindowSubclass, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::{
    GA_ROOT, GetAncestor, GetClassNameW, GetCursorPos, GetForegroundWindow, GetSystemMetrics, GetWindowRect, GetWindowThreadProcessId,
    GWL_EXSTYLE, GetWindowLongPtrW, IsIconic, IsWindowVisible, IsZoomed, SM_SWAPBUTTON, STYLESTRUCT, SW_SHOWNORMAL, SWP_FRAMECHANGED,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SetWindowLongPtrW, SetWindowPos, WM_STYLECHANGING, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
    WindowFromPoint,
};
use windows::core::{BOOL, HSTRING, PCWSTR, w};

pub const OS: &str = "windows";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;

/// 켠 뒤에 부르는 DLL 을 System32 에서만 찾게 함(이 프로그램이 끝날 때까지). 윈도우는 이름만 적힌 DLL 을 실행 파일이 놓인 폴더에서
/// 먼저 찾는데, 처음 깔 때 그 폴더는 내려받기 폴더라 거기 있던 같은 이름의 DLL 이 앱 안에서 돌 수 있음.
/// 온 경로로 부르는 것(목소리 실행기·WebView2)은 그대로 됨.
/// main 첫 줄은 늦음 — C 라이브러리가 main 앞에서 난수를 얻으며 cryptbase.dll 을 부름. 그래서 그보다 먼저 도는 C 준비 표에 둠(0 = 잘됨)
#[used]
#[unsafe(link_section = ".CRT$XIB")]
static SYSTEM_DLLS_ONLY: extern "C" fn() -> i32 = {
    extern "C" fn first() -> i32 {
        unsafe extern "system" {
            fn SetDefaultDllDirectories(flags: u32) -> i32;
        }
        unsafe { SetDefaultDllDirectories(windows::Win32::System::LibraryLoader::LOAD_LIBRARY_SEARCH_SYSTEM32.0) };
        0
    }
    first
};

// ---------- 모니터·창 자리 ----------

fn rect_of(r: RECT) -> Rect {
    Rect::new(r.left as f64, r.top as f64, (r.right - r.left) as f64, (r.bottom - r.top) as f64)
}

unsafe extern "system" fn monitor_cb(h: HMONITOR, _dc: HDC, _r: *mut RECT, data: LPARAM) -> BOOL {
    let list = unsafe { &mut *(data.0 as *mut Vec<Screen>) };
    let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    if unsafe { GetMonitorInfoW(h, &mut mi) }.as_bool() {
        // 주 모니터를 앞에
        let s = Screen { frame: rect_of(mi.rcMonitor), work: rect_of(mi.rcWork) };
        if mi.dwFlags & 1 != 0 { list.insert(0, s) } else { list.push(s) }
    }
    BOOL(1)
}

pub fn screens() -> Vec<Screen> {
    let mut list: Vec<Screen> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(monitor_cb), LPARAM(&mut list as *mut Vec<Screen> as isize));
    }
    list
}

/// 전체 화면 프로그램(게임·영상·발표)이 떠 있는 모니터. 앞 창이 모니터 전체를 덮으면(최대화 창·바탕화면·작업 표시줄·우리 창은 뺌)
/// 그 모니터, DirectX 독차지 전체 화면이면 앞 창 모니터
pub fn fullscreen_screens() -> Vec<Rect> {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() || !IsWindowVisible(fg).as_bool() || IsIconic(fg).as_bool() {
            return Vec::new();
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(fg, Some(&mut pid));
        if pid == GetCurrentProcessId() {
            return Vec::new();
        }
        let mut buf = [0u16; 64];
        let n = GetClassNameW(fg, &mut buf).max(0) as usize;
        let class = String::from_utf16_lossy(&buf[..n.min(buf.len())]);
        if ["Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd"].contains(&class.as_str()) {
            return Vec::new();
        }
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST), &mut mi).as_bool() {
            return Vec::new();
        }
        let mon = rect_of(mi.rcMonitor);
        if SHQueryUserNotificationState().is_ok_and(|s| s == QUNS_RUNNING_D3D_FULL_SCREEN) {
            return vec![mon];
        }
        // 작업 표시줄 자동 숨김이면 최대화 창도 모니터를 덮음 → 최대화는 전체 화면으로 안 봄
        if IsZoomed(fg).as_bool() {
            return Vec::new();
        }
        let mut r = RECT::default();
        if GetWindowRect(fg, &mut r).is_err() {
            return Vec::new();
        }
        if super::covers_screen(&rect_of(r), &mon) { vec![mon] } else { Vec::new() }
    }
}

/// 다른 프로그램 창(앞에서부터): (창 번호, 자리(물리 픽셀, 그림자 테두리 뺌), 앞 창 = 작업하는 창인지).
/// 보이는 보통 창만 — 최소화·숨김·다른 데스크톱(cloaked)·도구 창·마우스 통과 창·제목 없는 창·바탕화면·작업 표시줄·우리 창은 뺌
pub fn other_windows() -> Vec<(u64, Rect, bool)> {
    use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
    use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowTextLengthW, WS_EX_TRANSPARENT};
    struct Ctx {
        me: u32,
        fg: HWND,
        out: Vec<(u64, Rect, bool)>,
    }
    unsafe extern "system" fn cb(h: HWND, data: LPARAM) -> BOOL {
        let c = unsafe { &mut *(data.0 as *mut Ctx) };
        if c.out.len() >= 40 {
            return BOOL(0);
        }
        unsafe {
            if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() || GetWindowTextLengthW(h) == 0 {
                return BOOL(1);
            }
            let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
            if (ex & WS_EX_TOOLWINDOW.0 != 0 && ex & WS_EX_APPWINDOW.0 == 0) || ex & WS_EX_TRANSPARENT.0 != 0 {
                return BOOL(1);
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(h, Some(&mut pid));
            if pid == c.me {
                return BOOL(1);
            }
            let mut cloaked = 0u32;
            if DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut u32 as *mut c_void, 4).is_ok() && cloaked != 0 {
                return BOOL(1);
            }
            let mut buf = [0u16; 32];
            let n = GetClassNameW(h, &mut buf).max(0) as usize;
            let class = String::from_utf16_lossy(&buf[..n.min(buf.len())]);
            if ["Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd"].contains(&class.as_str()) {
                return BOOL(1);
            }
            let mut r = RECT::default();
            let got = DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut RECT as *mut c_void, std::mem::size_of::<RECT>() as u32);
            if got.is_err() && GetWindowRect(h, &mut r).is_err() {
                return BOOL(1);
            }
            let rc = rect_of(r);
            if rc.w < 80.0 || rc.h < 40.0 {
                return BOOL(1);
            }
            c.out.push((h.0 as usize as u64, rc, h == c.fg));
        }
        BOOL(1)
    }
    let mut c = Ctx { me: unsafe { GetCurrentProcessId() }, fg: unsafe { GetForegroundWindow() }, out: Vec::new() };
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut c as *mut Ctx as isize));
    }
    c.out
}

/// 읽어 둔 바탕화면 아이콘(번호, 자리, 보이는 이름)
static ICONS: std::sync::Mutex<Vec<(u64, Rect, String)>> = std::sync::Mutex::new(Vec::new());
/// 곧 다시 읽기(아이콘을 휴지통으로 보낸 뒤) — 읽는 실을 깨움
static ICONS_AGAIN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static ICONS_READER: std::sync::OnceLock<std::thread::Thread> = std::sync::OnceLock::new();

/// 바탕화면 아이콘 (번호, 자리(물리 픽셀), 보이는 이름). 탐색기의 바탕화면 목록을 UI 자동화로 읽음 — 따로 도는 작업 하나가 4초마다(펫 화면이 물을 때만)
/// 읽어 두고 여기선 읽어 둔 것을 줌(탐색기가 늦게 답해도 펫·앱은 안 멈춤). 아이콘 번호는 이름(같은 이름이면 그 차례까지)에서 만든 수 — 다른 아이콘이 생기거나 지워져도 그대로.
/// 이름은 펫 화면 안에서만 씀(게임 모드에서 부순 아이콘을 휴지통으로 보낼 때 그 이름으로 찾음).
/// 저장하거나 바깥(인터넷·AI)으로 보내지 않음
pub fn desktop_icons() -> Vec<(u64, Rect, String)> {
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    static ASKED: AtomicU64 = AtomicU64::new(0);
    static STARTED: AtomicBool = AtomicBool::new(false);
    let now_s = || std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    ASKED.store(now_s(), Ordering::Relaxed);
    if !STARTED.swap(true, Ordering::Relaxed) {
        let _ = std::thread::Builder::new().name("desktop-icons".into()).spawn(move || {
            use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
            use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation};
            let _ = ICONS_READER.set(std::thread::current());
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            }
            let Ok(ua) = (unsafe { CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }) else {
                return;
            };
            loop {
                if ICONS_AGAIN.swap(false, Ordering::Relaxed) {
                    std::thread::sleep(std::time::Duration::from_millis(700)); // 탐색기가 목록을 고칠 틈
                }
                let idle = now_s().saturating_sub(ASKED.load(Ordering::Relaxed)) > 15;
                let list = if idle { Vec::new() } else { read_icons(&ua).unwrap_or_default() };
                if let Ok(mut l) = ICONS.lock() {
                    *l = list;
                }
                std::thread::park_timeout(std::time::Duration::from_secs(if idle { 8 } else { 4 }));
            }
        });
    }
    icon_list()
}

/// 지금 바탕화면에 보이는 아이콘 이름을 그 자리에서 읽음(바로 열기 — quick_win.rs). 펫 화면이 읽어 두는 목록(desktop_icons)은
/// 펫을 숨기면 15초 뒤 비고 처음 부를 땐 비어 있어, 그걸 쓰면 내 PC·휴지통이 빠짐. 부른 실에 COM 이 열려 있어야 함. 못 읽으면 None
pub(super) fn desktop_names_now() -> Option<Vec<String>> {
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
    use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation};
    let ua = unsafe { CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }.ok()?;
    read_icons(&ua).map(|l| l.into_iter().map(|i| i.2).collect())
}

/// 읽어 둔 바탕화면 아이콘(trash_win.rs 가 번호로 이름을 찾음)
pub(super) fn icon_list() -> Vec<(u64, Rect, String)> {
    ICONS.lock().map(|l| l.clone()).unwrap_or_default()
}

/// 아이콘을 휴지통으로 보냄 — 목록에서 바로 빼고 곧 다시 읽음
pub(super) fn icon_gone(id: u64) {
    if let Ok(mut l) = ICONS.lock() {
        l.retain(|i| i.0 != id);
    }
    ICONS_AGAIN.store(true, std::sync::atomic::Ordering::Relaxed);
    if let Some(t) = ICONS_READER.get() {
        t.unpark();
    }
}

fn desktop_list() -> Option<HWND> {
    use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, FindWindowExW, FindWindowW};
    unsafe {
        let find_in = |parent: HWND| -> Option<HWND> {
            let dv = FindWindowExW(Some(parent), None, w!("SHELLDLL_DefView"), PCWSTR::null()).ok()?;
            FindWindowExW(Some(dv), None, w!("SysListView32"), PCWSTR::null()).ok()
        };
        if let Some(l) = FindWindowW(w!("Progman"), PCWSTR::null()).ok().and_then(find_in) {
            return Some(l);
        }
        // 바탕화면 그림이 바뀌는 중이면 목록이 WorkerW 아래로 옮겨 감
        unsafe extern "system" fn cb(h: HWND, data: LPARAM) -> BOOL {
            let out = unsafe { &mut *(data.0 as *mut Option<HWND>) };
            unsafe {
                if let Ok(dv) = FindWindowExW(Some(h), None, w!("SHELLDLL_DefView"), PCWSTR::null()) {
                    if let Ok(l) = FindWindowExW(Some(dv), None, w!("SysListView32"), PCWSTR::null()) {
                        *out = Some(l);
                        return BOOL(0);
                    }
                }
            }
            BOOL(1)
        }
        let mut out: Option<HWND> = None;
        let _ = EnumWindows(Some(cb), LPARAM(&mut out as *mut Option<HWND> as isize));
        out
    }
}

fn read_icons(ua: &windows::Win32::UI::Accessibility::IUIAutomation) -> Option<Vec<(u64, Rect, String)>> {
    use windows::Win32::UI::Accessibility::{TreeScope_Children, UIA_BoundingRectanglePropertyId, UIA_NamePropertyId};
    let list = desktop_list()?;
    if !unsafe { IsWindowVisible(list) }.as_bool() {
        return Some(Vec::new()); // 바탕화면 아이콘 숨김
    }
    unsafe {
        let el = ua.ElementFromHandle(list).ok()?;
        let cache = ua.CreateCacheRequest().ok()?;
        cache.AddProperty(UIA_BoundingRectanglePropertyId).ok()?;
        cache.AddProperty(UIA_NamePropertyId).ok()?;
        let all = el.FindAllBuildCache(TreeScope_Children, &ua.CreateTrueCondition().ok()?, &cache).ok()?;
        let n = all.Length().ok()?.clamp(0, 200);
        let mut out = Vec::new();
        // 같은 이름이 몇 번째인지 — 번호 = 이름 수 ^ 그 차례. 다른 아이콘이 생기거나 지워져도 번호가 그대로(펫 화면이 때리던 아이콘을 놓치지 않게)
        let mut nth: std::collections::HashMap<u64, u64> = std::collections::HashMap::new();
        for i in 0..n {
            let Ok(e) = all.GetElement(i) else { continue };
            let Ok(r) = e.CachedBoundingRectangle() else { continue };
            let rc = rect_of(r);
            if rc.w < 16.0 || rc.h < 16.0 {
                continue; // 화면 밖(안 보이는) 아이콘
            }
            let name = e.CachedName().map(|b| b.to_string()).unwrap_or_default();
            let h = name.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
            let k = nth.entry(h).or_insert(0);
            let id = h ^ *k;
            *k += 1;
            out.push((id & 0x1f_ffff_ffff_ffff, rc, name));
        }
        Some(out)
    }
}

/// 맥만(전체 화면 공간에도 함께 뜨기). 윈도우는 맨 위 창이라 따로 할 일 없음
pub fn set_over_fullscreen(_w: &Window, _on: bool) {}

fn hwnd_of(w: &Window) -> HWND {
    HWND(w.hwnd() as *mut c_void)
}

pub fn window_frame(w: &Window) -> Rect {
    let mut r = RECT::default();
    unsafe {
        let _ = GetWindowRect(hwnd_of(w), &mut r);
    }
    rect_of(r)
}

pub fn set_window_frame(w: &Window, r: Rect) {
    let r = r.round();
    unsafe {
        let _ = SetWindowPos(hwnd_of(w), None, r.x as i32, r.y as i32, r.w as i32, r.h as i32, SWP_NOZORDER | SWP_NOACTIVATE);
    }
}

pub fn set_window_pos(w: &Window, x: f64, y: f64) {
    unsafe {
        let _ = SetWindowPos(hwnd_of(w), None, x.round() as i32, y.round() as i32, 0, 0, SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOSIZE);
    }
}

/// CSS px 하나가 물리 픽셀로 몇인가(모니터 배율)
pub fn css_factor(w: &Window) -> f64 {
    w.scale_factor()
}

/// 화면 판 스스로 보기: 화면 점(물리 px)에서 마우스를 받을 창이 이 창인가 — 빈 곳인데 true 면 클릭이 아래 프로그램으로 안 감
pub fn takes_mouse_at(w: &Window, x: f64, y: f64) -> Option<bool> {
    unsafe {
        let h = WindowFromPoint(POINT { x: x.round() as i32, y: y.round() as i32 });
        if h.is_invalid() {
            return None;
        }
        Some(GetAncestor(h, GA_ROOT) == HWND(w.hwnd() as *mut c_void))
    }
}

/// 화면 판: 창 모양을 칸들로 — 모양 밖은 그려지지도 눌리지도 않아 클릭이 아래 프로그램으로 감.
/// 마우스 통과(WS_EX_TRANSPARENT)를 켰다 끄면 WebView2 에서 판 위 펫을 눌러도 받지 않았음. None = 모양 없앰. rects 는 창 안 물리 px.
pub const SHAPE_CLICKS: bool = true;

/// 화면 판을 '도구 창'으로 — 크롬·일렉트론 앱(Claude·ChatGPT 데스크톱 등)은 자기 창을 덮은 보통 창이 있으면
/// '가려졌다'고 보고 그리기를 멈춤(Chromium native window occlusion: 도구 창·모양이 복잡한 창은 빼고 셈).
/// 판은 모니터만 한 투명 창이라 펫이 하나(모양이 네모 하나)일 때 그 앱들이 먹통처럼 보였음.
/// tao 가 상태를 바꿀 때마다 확장 스타일을 새로 쓰므로, 바뀌려 할 때마다 도구 창을 다시 붙임. 작업 표시줄·Alt+Tab 에도 안 나옴
pub fn make_overlay(w: &Window) {
    unsafe {
        let hwnd = HWND(w.hwnd() as *mut c_void);
        if !SetWindowSubclass(hwnd, Some(overlay_proc), OVERLAY_SUBCLASS, 0).as_bool() {
            crate::config::log("화면 판: 도구 창으로 못 바꿈");
        }
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, (ex | WS_EX_TOOLWINDOW.0 as isize) & !(WS_EX_APPWINDOW.0 as isize));
        let _ = SetWindowPos(hwnd, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
    }
}

const OVERLAY_SUBCLASS: usize = 0x6D79_7065; // "mype"

unsafe extern "system" fn overlay_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _id: usize, _data: usize) -> LRESULT {
    if msg == WM_STYLECHANGING && wp.0 as i32 == GWL_EXSTYLE.0 && lp.0 != 0 {
        let s = unsafe { &mut *(lp.0 as *mut STYLESTRUCT) };
        s.styleNew = (s.styleNew | WS_EX_TOOLWINDOW.0) & !WS_EX_APPWINDOW.0;
    }
    unsafe { DefSubclassProc(hwnd, msg, wp, lp) }
}

/// 윈도우는 앱 자체는 그대로 두고 띄우는 AI 만 낮춤(prepare_child) — 앱을 낮추면 아이콘 펫이 여는 프로그램까지 낮게 물려받음
pub fn be_gentle() {}

pub fn set_shape(w: &Window, rects: Option<&[Rect]>) -> bool {
    unsafe {
        let hwnd = HWND(w.hwnd() as *mut c_void);
        let Some(rects) = rects else { return SetWindowRgn(hwnd, None, true) != 0 };
        let all = CreateRectRgn(0, 0, 0, 0);
        if all.is_invalid() {
            return false;
        }
        for r in rects {
            let r = r.round();
            if r.w <= 0.0 || r.h <= 0.0 {
                continue;
            }
            let one = CreateRectRgn(r.x as i32, r.y as i32, (r.x + r.w) as i32, (r.y + r.h) as i32);
            if one.is_invalid() {
                continue;
            }
            let _ = CombineRgn(Some(all), Some(all), Some(one), RGN_OR);
            let _ = DeleteObject(one.into());
        }
        // 성공하면 모양은 시스템 것(지우지 않음)
        if SetWindowRgn(hwnd, Some(all), true) == 0 {
            let _ = DeleteObject(all.into());
            return false;
        }
        true
    }
}

pub fn mouse() -> Option<(f64, f64, bool)> {
    unsafe {
        let mut p = POINT::default();
        GetCursorPos(&mut p).ok()?;
        let key = if GetSystemMetrics(SM_SWAPBUTTON) != 0 { VK_RBUTTON } else { VK_LBUTTON };
        let pressed = (GetAsyncKeyState(key.0 as i32) as u16 & 0x8000) != 0;
        Some((p.x as f64, p.y as f64, pressed))
    }
}

/// 펫을 오른쪽 클릭하면 트레이와 같은 메뉴를 마우스 자리에
pub fn show_menu(w: &Window, menu: &tray_icon::menu::Menu) {
    use tray_icon::menu::ContextMenu;
    unsafe {
        menu.show_context_menu_for_hwnd(w.hwnd() as isize, None);
    }
}

// ---------- 열기 ----------

/// 확인을 거친 주소(open_url·open_link)를 기본 앱으로
pub(super) fn open_address(u: &str) {
    unsafe {
        ShellExecuteW(None, w!("open"), &HSTRING::from(u), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL);
    }
}

/// 폴더·파일을 탐색기(또는 기본 앱)로
pub fn open_path(p: &Path) {
    unsafe {
        ShellExecuteW(None, w!("open"), &HSTRING::from(open_name(p)), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL);
    }
}

/// 윈도우에 넘길 이름 — 폴더는 끝에 \ 를 붙임. 안 붙이면 '자료' 폴더를 열 때 옆에 있는 '자료.exe' 가 대신 돎
fn open_name(p: &Path) -> std::ffi::OsString {
    if p.is_dir() { p.join("").into_os_string() } else { p.as_os_str().to_owned() }
}

/// 알려진 폴더(OneDrive 로 옮겼어도 맞게)
pub(super) fn known_folder(id: &windows_core::GUID) -> Option<std::path::PathBuf> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{KF_FLAG_DEFAULT, SHGetKnownFolderPath};
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const c_void));
        s.map(std::path::PathBuf::from)
    }
}

/// 문서 폴더
pub fn documents_dir() -> Option<std::path::PathBuf> {
    known_folder(&windows::Win32::UI::Shell::FOLDERID_Documents)
}

/// 내려받기 폴더(펫 묶음 고르기 처음 자리)
pub fn downloads_dir() -> Option<std::path::PathBuf> {
    known_folder(&windows::Win32::UI::Shell::FOLDERID_Downloads)
}

/// 바탕화면
pub fn desktop_dir() -> Option<std::path::PathBuf> {
    known_folder(&windows::Win32::UI::Shell::FOLDERID_Desktop)
}

/// 시작 메뉴 → 프로그램(이 사용자)
pub fn programs_dir() -> Option<std::path::PathBuf> {
    known_folder(&windows::Win32::UI::Shell::FOLDERID_Programs)
}

/// 시스템 알림(토스트) — 말로 맡긴 알림이 울릴 때(remind.rs). sound: 앱 소리가 켜져 있을 때만 알림 소리(꺼져 있으면 조용한 토스트).
/// 우리 바로가기엔 앱 번호(AUMID)가 없어 윈도우가 늘 받는 PowerShell 번호로 띄움(창 없이). 글은 -EncodedCommand 로(한글·따옴표 그대로)
/// 알림(토스트)에 쓰는 앱 ID — 보낸 이 이름 '아이콘펫'
const AUMID: &str = "kr.co.vaccorp.iconpet";

pub fn notify(title: &str, body: &str, sound: bool) {
    let x = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&apos;");
    let audio = if sound { r#"<audio src="ms-winsoundevent:Notification.Reminder"/>"# } else { r#"<audio silent="true"/>"# };
    let xml = format!(r#"<toast><visual><binding template="ToastGeneric"><text>{}</text><text>{}</text></binding></visual>{audio}</toast>"#, x(title), x(body));
    // 보낸 이 = '아이콘펫': 알림 ID 를 사용자 레지스트리
    // (HKCU\Software\Classes\AppUserModelId\<ID>)에 이름·아이콘과 함께 등록하면 바로가기 없이도 그 이름으로 뜸. 예전엔 PowerShell ID 라 'Windows PowerShell'
    let icon = crate::install::ico_path();
    let ps = format!(
        "$k = 'HKCU:\\Software\\Classes\\AppUserModelId\\{AUMID}'; if (-not (Test-Path $k)) {{ New-Item -Path $k -Force > $null }};\
         Set-ItemProperty -Path $k -Name DisplayName -Value {name}; if (Test-Path -LiteralPath {ico}) {{ Set-ItemProperty -Path $k -Name IconUri -Value {ico} }};\
         [Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] > $null;\
         [Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime] > $null;\
         $x = New-Object Windows.Data.Xml.Dom.XmlDocument; $x.LoadXml({xml});\
         [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('{AUMID}').Show([Windows.UI.Notifications.ToastNotification]::new($x))",
        ico = super::ps_quote(&icon.display().to_string()),
        xml = super::ps_quote(&xml),
        name = super::ps_quote(crate::lang::t(crate::config::DISPLAY_NAME))
    );
    let utf16: Vec<u8> = ps.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let mut cmd = Command::new(super::win_tool("powershell.exe"));
    cmd.args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-EncodedCommand", &b64(&utf16)]).creation_flags(CREATE_NO_WINDOW);
    if let Ok(mut c) = cmd.spawn() {
        std::thread::spawn(move || c.wait());
    }
}

fn b64(b: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            o.push(if i <= c.len() { T[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    o
}

/// 바로가기(.lnk) 만들기 — 대상·작업 폴더·아이콘·설명
pub fn make_shortcut(link: &Path, target: &Path, icon: &Path) -> Result<(), String> {
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, IPersistFile};
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
    use windows_core::Interface;
    let e = |e: windows::core::Error| e.to_string();
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); // 이미 되어 있으면 그대로
        let sl: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).map_err(e)?;
        sl.SetPath(&HSTRING::from(target.as_os_str())).map_err(e)?;
        if let Some(d) = target.parent() {
            let _ = sl.SetWorkingDirectory(&HSTRING::from(d.as_os_str()));
        }
        sl.SetIconLocation(&HSTRING::from(icon.as_os_str()), 0).map_err(e)?;
        let _ = sl.SetDescription(w!("아이콘펫 — 내 AI 펫"));
        let pf: IPersistFile = sl.cast().map_err(e)?;
        pf.Save(&HSTRING::from(link.as_os_str()), true).map_err(e)?;
    }
    Ok(())
}

/// 이 펫 말고 떠 있는 아이콘펫 프로그램(이름이 mypet·iconpet 으로 시작하는 exe — 받은 이름 mypet-win-x64.exe, 설치한 IconPet.exe)을 끔 → 끈 수
pub fn kill_other_instances() -> usize {
    let me = std::process::id();
    let Ok(out) = Command::new(super::win_tool("tasklist.exe")).args(["/FO", "CSV", "/NH"]).creation_flags(CREATE_NO_WINDOW).output() else {
        return 0;
    };
    let mut n = 0;
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        let cols: Vec<&str> = line.split("\",\"").map(|c| c.trim_matches('"')).collect();
        let (Some(name), Some(pid)) = (cols.first(), cols.get(1).and_then(|p| p.parse::<u32>().ok())) else { continue };
        let name = name.to_ascii_lowercase();
        if pid != me && (name.starts_with("mypet") || name.starts_with("iconpet")) && name.ends_with(".exe") {
            kill_tree(pid);
            n += 1;
        }
    }
    n
}

// ---------- 자식 프로그램 ----------

/// AI 프로그램을 부름 — npm 이 만든 껍데기(.cmd)면 그 안의 진짜 프로그램을 바로. cmd 를 거치지 않으니 아래 NO_CWD 도 필요 없어,
/// AI 가 일하는 폴더의 프로그램·배치 파일을 이름만으로 부르던 것이 그대로 됨(NO_CWD 는 AI 가 여는 명령까지 물려받음)
pub fn program(p: &Path, path: &str) -> Command {
    unshim(p, path).unwrap_or_else(|| Command::new(p))
}

fn unshim(p: &Path, path: &str) -> Option<Command> {
    let text = is_batch(p).then(|| std::fs::read_to_string(p).ok())??;
    let (node, file) = super::npm_shim(&text)?;
    let dir = p.parent()?;
    let file = Some(dir.join(file)).filter(|f| f.is_file())?;
    let Some(flags) = node else { return Some(Command::new(file)) };
    let node = std::iter::once(dir.to_owned()).chain(std::env::split_paths(path)).map(|d| d.join("node.exe")).find(|n| n.is_file())?;
    let mut c = Command::new(node);
    c.args(flags).arg(file);
    Some(c)
}

fn is_batch(p: &Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case("cmd") || e.eq_ignore_ascii_case("bat"))
}

/// Claude Code·Codex 를 검은 창 없이
pub fn prepare_child(cmd: &mut Command) {
    if is_batch(Path::new(cmd.get_program())) {
        cmd.env(NO_CWD.0, NO_CWD.1);
    }
    // AI·받기 같은 자식은 한 칸 낮게(바쁠 때 사람이 쓰는 앱이 먼저)
    cmd.creation_flags(CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS.0);
}

/// cmd 는 이름만 적힌 프로그램을 지금 폴더에서 먼저 찾음 — npm 으로 깐 AI 는 .cmd 가 `node` 를 이름으로 부르므로, 펫이 일하는 폴더에
/// 놓인 node.exe 가 돌 수 있음. 이 값이 있으면 PATH 에서만 찾음
const NO_CWD: (&str, &str) = ("NoDefaultCurrentDirectoryInExePath", "1");

/// 그 프로그램과 그 아래 프로그램을 통째로 끝냄(npm 의 .cmd 로 깔린 경우 cmd → node → 진짜 프로그램)
pub fn kill_tree(pid: u32) {
    let _ = Command::new(super::win_tool("taskkill.exe")).args(["/PID", &pid.to_string(), "/T", "/F"]).creation_flags(CREATE_NO_WINDOW).status();
}

/// 로그인 명령을 사람이 볼 수 있는 콘솔 창에서 — `<프로그램> auth login` 처럼(브라우저에서 웹 로그인). 끝나면 글을 남기고 아무 키나 누를 때까지 둠.
pub fn open_login_terminal(_name: &str, program: &Path, args: &[&str], path_env: &str) -> Result<(), String> {
    open_console(&format!("\"{}\" {}", program.display(), args.join(" ")), path_env)
}

/// Claude Code 가 없을 때: 공식 설치(PowerShell `irm https://claude.ai/install.ps1 | iex` → %USERPROFILE%\.local\bin\claude.exe)에 이어 웹 로그인
pub fn open_claude_install_terminal(path_env: &str) -> Result<(), String> {
    let home = crate::config::home().ok_or("집 폴더를 모름")?;
    let exe = home.join(".local").join("bin").join("claude.exe");
    open_console(
        &format!(
            "echo {} & echo. & \"{ps}\" -NoProfile -ExecutionPolicy Bypass -Command \"irm https://claude.ai/install.ps1 | iex\" && \"{}\" auth login",
            crate::lang::t("Claude Code 를 깔고 있어요. 다 깔리면 브라우저에 로그인 화면이 열려요."),
            exe.display(),
            ps = super::win_tool("powershell.exe").display()
        ),
        path_env,
    )
}

/// 안티그래비티 CLI(agy)가 없을 때: 공식 설치(PowerShell `irm https://antigravity.google/cli/install.ps1 | iex` → %LOCALAPPDATA%\agy\bin\agy.exe,
/// 가상 PC 에서 실제로 깔아 봄)에 이어 로그인. 안티그래비티 '앱'만 깔린 PC 도 CLI 는 따로 깔아야 함(앱 묶음엔 agy 가 없음).
/// OpenCode 는 윈도우 설치 스크립트가 없어(공식: npm·데스크톱 앱·zip) 설치 페이지로
pub fn open_cli_install_terminal(provider: &str, path_env: &str) -> Result<(), String> {
    if provider != "gemini" {
        return Err(crate::lang::t("이 프로그램은 설치 페이지에서 깔아 주세요").into());
    }
    let local = std::env::var("LOCALAPPDATA").map_err(|_| "LOCALAPPDATA 를 모름")?;
    let exe = std::path::PathBuf::from(local).join("agy").join("bin").join("agy.exe");
    open_console(
        &format!(
            "echo {} & echo. & \"{ps}\" -NoProfile -ExecutionPolicy Bypass -Command \"irm https://antigravity.google/cli/install.ps1 | iex\" && \"{}\" login",
            crate::lang::t("안티그래비티 CLI(agy)를 깔고 있어요. 다 깔리면 브라우저에 로그인 화면이 열려요."),
            exe.display(),
            ps = super::win_tool("powershell.exe").display()
        ),
        path_env,
    )
}

fn open_console(inner: &str, path_env: &str) -> Result<(), String> {
    let line = format!("/d /c \"{inner} & echo. & echo {bye} & pause\"", bye = crate::lang::t("끝났어요. 이 창은 닫아도 돼요 - mypet 이 저절로 알아채요."));
    Command::new(super::win_tool("cmd.exe"))
        .raw_arg(line)
        .env("PATH", path_env)
        .env(NO_CWD.0, NO_CWD.1)
        .creation_flags(CREATE_NEW_CONSOLE)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

// ---------- 지금 PATH(레지스트리) ----------

/// 레지스트리의 지금 PATH(컴퓨터 + 사용자, %VAR% 풀어서) — 앱을 켠 뒤 깐 프로그램이 더한 자리도 보이게.
/// 켤 때 물려받은 PATH 는 그 뒤에 바뀐 것을 모름(agy·OpenCode 설치 스크립트는 사용자 PATH 에 더함)
pub fn registry_path() -> Option<String> {
    use windows::Win32::System::Registry::{HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_NOEXPAND, RRF_RT_ANY, RegGetValueW};
    let read = |root: HKEY, sub: PCWSTR| -> Option<String> {
        unsafe {
            let mut len = 0u32;
            RegGetValueW(root, sub, w!("Path"), RRF_RT_ANY | RRF_NOEXPAND, None, None, Some(&mut len)).ok().ok()?;
            let mut buf = vec![0u16; len as usize / 2 + 2];
            let mut len2 = (buf.len() * 2) as u32;
            RegGetValueW(root, sub, w!("Path"), RRF_RT_ANY | RRF_NOEXPAND, None, Some(buf.as_mut_ptr() as *mut c_void), Some(&mut len2)).ok().ok()?;
            let n = (len2 as usize / 2).min(buf.len());
            let raw = String::from_utf16_lossy(&buf[..n]);
            Some(expand_env(raw.trim_end_matches('\0')))
        }
    };
    let machine = read(HKEY_LOCAL_MACHINE, w!(r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment"));
    let user = read(HKEY_CURRENT_USER, w!("Environment"));
    let v: Vec<String> = [machine, user].into_iter().flatten().filter(|x| !x.is_empty()).collect();
    (!v.is_empty()).then(|| v.join(";"))
}

/// "%USERPROFILE%\\x" → 지금 환경 값으로(모르는 이름은 그대로)
fn expand_env(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(a) = rest.find('%') {
        out.push_str(&rest[..a]);
        let after = &rest[a + 1..];
        match after.find('%') {
            Some(b) => {
                let name = &after[..b];
                match std::env::var(name) {
                    Ok(v) if !name.is_empty() => out.push_str(&v),
                    _ => {
                        out.push('%');
                        out.push_str(name);
                        out.push('%');
                    }
                }
                rest = &after[b + 1..];
            }
            None => {
                out.push('%');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

// ---------- 앱 및 기능(설치/제거 목록) ----------
// HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\IconPet — 이 사용자만(관리자 권한 필요 없음).
// 보이는 이름 아이콘펫·새 아이콘·판·크기, 제거 = IconPet.exe --uninstall. 설치한 자리(InstallLocation)는 받은 새 exe 가 깔린 곳을 찾는 데도 씀

const UNINSTALL_KEY: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\IconPet");

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// 앱 및 기능 줄의 글 값 하나
fn uninstall_value(name: &str) -> Option<String> {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_SZ, RegGetValueW};
    unsafe {
        let mut buf = vec![0u16; 1024];
        let mut len = (buf.len() * 2) as u32;
        RegGetValueW(HKEY_CURRENT_USER, UNINSTALL_KEY, &HSTRING::from(name), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut c_void), Some(&mut len)).ok().ok()?;
        let n = (len as usize / 2).saturating_sub(1).min(buf.len());
        let s = String::from_utf16_lossy(&buf[..n]);
        (!s.trim().is_empty()).then(|| s.trim().to_owned())
    }
}

/// 앱 및 기능에 적힌 설치한 자리
pub fn installed_root() -> Option<std::path::PathBuf> {
    uninstall_value("InstallLocation").map(std::path::PathBuf::from)
}

/// 앱 및 기능에 적힌 판(DisplayVersion) — 새 판이 처음 켤 때 다르면 다시 적음
pub fn installed_version() -> Option<String> {
    uninstall_value("DisplayVersion")
}

/// 앱 및 기능 줄을 적음(이름 아이콘펫·아이콘·판·크기·제거 명령)
pub fn set_uninstall_entry(root: &Path, exe: &Path, version: &str, size_kb: u32) -> Result<(), String> {
    use windows::Win32::System::Registry::{HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_DWORD, REG_OPTION_NON_VOLATILE, REG_SZ, RegCloseKey, RegCreateKeyExW, RegSetValueExW};
    unsafe {
        let mut key = HKEY::default();
        let r = RegCreateKeyExW(HKEY_CURRENT_USER, UNINSTALL_KEY, Some(0), None, REG_OPTION_NON_VOLATILE, KEY_SET_VALUE, None, &mut key, None);
        if r.is_err() {
            return Err(format!("목록 키를 만들지 못함({})", r.0));
        }
        let exe_s = exe.display().to_string();
        let strs = [
            ("DisplayName", crate::config::DISPLAY_NAME.to_owned()),
            ("DisplayIcon", format!("{exe_s},0")),
            ("DisplayVersion", version.to_owned()),
            ("Publisher", "아이콘펫".to_owned()),
            ("InstallLocation", root.display().to_string()),
            ("UninstallString", format!("\"{exe_s}\" {}", crate::install::UNINSTALL_ARG)),
            ("QuietUninstallString", format!("\"{exe_s}\" {}", crate::install::UNINSTALL_ARG)),
        ];
        let mut err = None;
        for (k, v) in strs {
            let wv = wide(&v);
            let bytes = std::slice::from_raw_parts(wv.as_ptr() as *const u8, wv.len() * 2);
            let r = RegSetValueExW(key, &HSTRING::from(k), Some(0), REG_SZ, Some(bytes));
            if r.is_err() {
                err = Some(format!("{k}({})", r.0));
            }
        }
        for (k, v) in [("NoModify", 1u32), ("NoRepair", 1u32), ("EstimatedSize", size_kb)] {
            let r = RegSetValueExW(key, &HSTRING::from(k), Some(0), REG_DWORD, Some(&v.to_le_bytes()));
            if r.is_err() {
                err = Some(format!("{k}({})", r.0));
            }
        }
        let _ = RegCloseKey(key);
        err.map_or(Ok(()), |e| Err(format!("목록 값을 쓰지 못함: {e}")))
    }
}

/// 알림에 쓰는 이름 등록(notify 가 적은 것)을 지움 — 앱을 지울 때
pub fn forget_notify() {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RegDeleteTreeW};
    let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(format!(r"Software\Classes\AppUserModelId\{AUMID}"))) };
}

/// 앱 및 기능 줄을 지움(없으면 그대로)
pub fn remove_uninstall_entry() -> Result<(), String> {
    use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RegDeleteTreeW};
    let r = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, UNINSTALL_KEY) };
    if r.is_ok() || r == ERROR_FILE_NOT_FOUND { Ok(()) } else { Err(format!("목록 줄을 지우지 못함({})", r.0)) }
}

// ---------- 로그인할 때 켜기(HKCU Run) ----------

const RUN_KEY: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const RUN_NAME: PCWSTR = w!("IconPet");
/// 0.9.65 까지의 값 이름 — 켜기·끄기 때 지움(둘이 남아 두 번 켜지지 않게)
const OLD_RUN_NAME: PCWSTR = w!("mypet");

/// 켜면 지금 exe 경로로 적고(옮겼으면 새 경로로 고침), 끄면 지움. 관리자 권한 필요 없음(이 사용자만).
pub fn set_autostart(on: bool) -> Result<(), String> {
    if crate::store::on() {
        return set_autostart_store(on);
    }
    use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SZ, RRF_RT_REG_SZ, RegCloseKey, RegDeleteValueW, RegGetValueW,
        RegOpenKeyExW, RegSetValueExW,
    };
    // 깔린 자리(install.rs)가 있으면 그곳 — 받기 폴더의 exe 를 가리키지 않게
    let installed = crate::install::app_exe();
    let exe = if installed.exists() && !crate::install::dev_run() { installed } else { std::env::current_exe().map_err(|e| e.to_string())? };
    let want = format!("\"{}\"", exe.display());
    unsafe {
        let mut key = HKEY::default();
        let r = RegOpenKeyExW(HKEY_CURRENT_USER, RUN_KEY, Some(0), KEY_SET_VALUE | KEY_QUERY_VALUE, &mut key);
        if r.is_err() {
            return Err(format!("Run 키를 열지 못함({})", r.0));
        }
        let _ = RegDeleteValueW(key, OLD_RUN_NAME);
        let mut buf = [0u16; 1024];
        let mut len = (buf.len() * 2) as u32;
        let got = RegGetValueW(key, PCWSTR::null(), RUN_NAME, RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut c_void), Some(&mut len));
        let cur = if got.is_ok() { Some(String::from_utf16_lossy(&buf[..(len as usize / 2).saturating_sub(1)])) } else { None };
        let res = if on {
            if cur.as_deref() == Some(want.as_str()) {
                Ok(())
            } else {
                let wide: Vec<u16> = want.encode_utf16().chain(std::iter::once(0)).collect();
                let bytes = std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2);
                let r = RegSetValueExW(key, RUN_NAME, Some(0), REG_SZ, Some(bytes));
                if r.is_ok() { Ok(()) } else { Err(format!("Run 값을 쓰지 못함({})", r.0)) }
            }
        } else {
            let r = RegDeleteValueW(key, RUN_NAME);
            if r.is_ok() || r == ERROR_FILE_NOT_FOUND { Ok(()) } else { Err(format!("Run 값을 지우지 못함({})", r.0)) }
        };
        let _ = RegCloseKey(key);
        res
    }
}

/// 스토어 판(MSIX) — 매니페스트의 시작 프로그램(windows.startupTask)을 켜고 끔. 이 실이 화면 실(STA)일 수 있어 따로 실을 띄워 기다림.
/// 사람이 윈도우 설정·작업 관리자에서 꺼 둔 것(DisabledByUser)은 다시 켜지 않음 — 그 사람이 고른 것
fn set_autostart_store(on: bool) -> Result<(), String> {
    std::thread::spawn(move || {
        use windows::ApplicationModel::{StartupTask, StartupTaskState};
        use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize};
        unsafe {
            let _ = RoInitialize(RO_INIT_MULTITHREADED);
        }
        let e = |what: &str, err: windows::core::Error| format!("시작 프로그램 {what}: {err}");
        let task = StartupTask::GetAsync(&HSTRING::from(crate::store::STARTUP_TASK_ID)).map_err(|x| e("찾기", x))?.join().map_err(|x| e("찾기", x))?;
        let state = task.State().map_err(|x| e("상태", x))?;
        if on {
            match state {
                StartupTaskState::Enabled | StartupTaskState::EnabledByPolicy => Ok(()),
                StartupTaskState::DisabledByUser | StartupTaskState::DisabledByPolicy => Err("사람이 윈도우 설정에서 꺼 둔 시작 프로그램이라 그대로 둠".to_owned()),
                _ => match task.RequestEnableAsync().map_err(|x| e("켜기", x))?.join().map_err(|x| e("켜기", x))? {
                    StartupTaskState::Enabled | StartupTaskState::EnabledByPolicy => Ok(()),
                    other => Err(format!("시작 프로그램을 켜지 못함(상태 {})", other.0)),
                },
            }
        } else {
            task.Disable().map_err(|x| e("끄기", x))?;
            Ok(())
        }
    })
    .join()
    .map_err(|_| "시작 프로그램 실이 멈춤".to_owned())?
}

/// 키보드·마우스가 마지막으로 움직인 뒤 지난 초(GetLastInputInfo — 무슨 키·어디인지는 모름)
pub fn idle_secs() -> Option<f64> {
    use windows::Win32::System::SystemInformation::GetTickCount;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    let mut li = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    if !unsafe { GetLastInputInfo(&mut li) }.as_bool() {
        return None;
    }
    Some(f64::from(unsafe { GetTickCount() }.wrapping_sub(li.dwTime)) / 1000.0)
}

/// 키를 마지막으로 누른 뒤 지난 초(어림): 마지막 입력 시각(GetLastInputInfo)이
/// 바뀌었는데 마우스 자리가 그대로이고 단추도 안 눌렸으면 키로 셈(휠 돌리기도 섞일 수 있음). 무슨 키인지·어디에 쳤는지는 모름
pub fn key_secs() -> Option<f64> {
    use std::sync::Mutex;
    use windows::Win32::System::SystemInformation::GetTickCount;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO, VK_MBUTTON};
    // (지난 입력 시각, 그때 마우스 x·y, 키로 본 마지막 입력 시각)
    static LAST: Mutex<(u32, i32, i32, Option<u32>)> = Mutex::new((0, i32::MIN, i32::MIN, None));
    let mut li = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    if !unsafe { GetLastInputInfo(&mut li) }.as_bool() {
        return None;
    }
    let mut p = POINT::default();
    unsafe { GetCursorPos(&mut p) }.ok()?;
    let down = [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON].iter().any(|k| (unsafe { GetAsyncKeyState(k.0 as i32) } as u16 & 0x8000) != 0);
    let mut s = LAST.lock().ok()?;
    let mut key = s.3;
    if s.0 != 0 && li.dwTime != s.0 && p.x == s.1 && p.y == s.2 && !down {
        key = Some(li.dwTime);
    }
    *s = (li.dwTime, p.x, p.y, key);
    Some(f64::from(unsafe { GetTickCount() }.wrapping_sub(key?)) / 1000.0)
}

/// 글자 커서 자리(물리 px)와 그것이 입력 칸 전체인지: 맨 앞 창 실의 시스템 글자 커서(GetGUIThreadInfo — 메모장·오피스·메신저 같은
/// 보통 프로그램) → 없으면 그 실에서 키를 받는 작은 칸 창(입력 칸이 따로 창인 프로그램). 우리 창이면 없음(대화창은 페이지가 알려 줌).
/// 글자·내용은 안 읽음. 크롬 계열처럼 둘 다 안 주면 없음 → 앞 창 아래 띠로 어림(main.rs)
pub fn caret_rect() -> Option<(Rect, bool)> {
    use windows::Win32::Graphics::Gdi::ClientToScreen;
    use windows::Win32::UI::WindowsAndMessaging::{GUITHREADINFO, GetGUIThreadInfo};
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_invalid() {
            return None;
        }
        let mut pid = 0u32;
        let tid = GetWindowThreadProcessId(fg, Some(&mut pid));
        if tid == 0 || pid == GetCurrentProcessId() {
            return None;
        }
        let mut gi = GUITHREADINFO { cbSize: std::mem::size_of::<GUITHREADINFO>() as u32, ..Default::default() };
        GetGUIThreadInfo(tid, &mut gi).ok()?;
        if !gi.hwndCaret.is_invalid() {
            let r = gi.rcCaret;
            let mut a = POINT { x: r.left, y: r.top };
            let mut b = POINT { x: r.right, y: r.bottom };
            if ClientToScreen(gi.hwndCaret, &mut a).as_bool() && ClientToScreen(gi.hwndCaret, &mut b).as_bool() {
                let h = (b.y - a.y).max(8);
                if h < 400 {
                    return Some((Rect::new(a.x as f64, a.y as f64, (b.x - a.x).max(2) as f64, h as f64), false));
                }
            }
        }
        if !gi.hwndFocus.is_invalid() && gi.hwndFocus != gi.hwndActive && !gi.hwndActive.is_invalid() {
            let (mut fr, mut ar) = (RECT::default(), RECT::default());
            if GetWindowRect(gi.hwndFocus, &mut fr).is_ok() && GetWindowRect(gi.hwndActive, &mut ar).is_ok() {
                let (f, a) = (rect_of(fr), rect_of(ar));
                // 앞 창의 대부분(웹 화면 전체 같은)이 아닌 작은 칸만
                if f.h >= 12.0 && f.h <= 280.0 && f.h < a.h * 0.5 && f.w >= 40.0 {
                    return Some((f, true));
                }
            }
        }
        None
    }
}

/// 운영체제 선호 언어 — 설정 › 시간 및 언어 › 언어 및 지역의 표시 언어 차례("ko-KR", "en-US" …, 앞이 먼저).
/// 못 읽으면 사용자 지역 이름(GetUserDefaultLocaleName) 하나
pub fn os_langs() -> Vec<String> {
    use windows::Win32::Globalization::{GetUserDefaultLocaleName, GetUserPreferredUILanguages, MUI_LANGUAGE_NAME};
    let mut out = Vec::new();
    unsafe {
        let (mut n, mut len) = (0u32, 0u32);
        if GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut n, None, &mut len).is_ok() && len > 0 && len < 4096 {
            let mut buf = vec![0u16; len as usize];
            if GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut n, Some(windows::core::PWSTR(buf.as_mut_ptr())), &mut len).is_ok() {
                // "ko-KR\0en-US\0\0"
                out = buf.split(|c| *c == 0).filter(|s| !s.is_empty()).map(String::from_utf16_lossy).collect();
            }
        }
        if out.is_empty() {
            let mut buf = [0u16; 85]; // LOCALE_NAME_MAX_LENGTH
            let n = GetUserDefaultLocaleName(&mut buf);
            if n > 1 {
                out.push(String::from_utf16_lossy(&buf[..(n - 1) as usize]));
            }
        }
    }
    out
}

/// 마우스 통과를 끈 뒤 창 스타일을 다시 맞춤(겹침 창이 풀린 것을 바로 반영)
pub fn refresh_frame(w: &Window) {
    unsafe {
        let _ = SetWindowPos(hwnd_of(w), None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
    }
}

// ---------- 아이콘 펫 ----------

/// 프로그램·폴더·파일 아이콘(탐색기가 보여 주는 그대로, 48px) → PNG
pub fn file_icon_png(path: &Path, _px: i64) -> Option<Vec<u8>> {
    use windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES;
    use windows::Win32::UI::Controls::{IImageList, ILD_TRANSPARENT};
    use windows::Win32::UI::Shell::{SHFILEINFOW, SHGFI_SYSICONINDEX, SHGetFileInfoW, SHGetImageList, SHIL_EXTRALARGE};
    use windows::Win32::UI::WindowsAndMessaging::DestroyIcon;
    if !path.exists() {
        return None;
    }
    unsafe {
        let mut info = SHFILEINFOW::default();
        let wide = HSTRING::from(path.as_os_str());
        if SHGetFileInfoW(&wide, FILE_FLAGS_AND_ATTRIBUTES(0), Some(&mut info), std::mem::size_of::<SHFILEINFOW>() as u32, SHGFI_SYSICONINDEX) == 0 {
            return None;
        }
        let list: IImageList = SHGetImageList(SHIL_EXTRALARGE as i32).ok()?;
        let icon = list.GetIcon(info.iIcon, ILD_TRANSPARENT.0).ok()?;
        let rgba = icon_rgba(icon);
        let _ = DestroyIcon(icon);
        let (w, h, px) = rgba?;
        super::encode_png(w, h, &px)
    }
}

pub(super) unsafe fn icon_rgba(icon: windows::Win32::UI::WindowsAndMessaging::HICON) -> Option<(u32, u32, Vec<u8>)> {
    use windows::Win32::Graphics::Gdi::{
        BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, GetDC, GetDIBits, GetObjectW, HBITMAP, ReleaseDC,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GetIconInfo, ICONINFO};
    let mut ii = ICONINFO::default();
    unsafe { GetIconInfo(icon, &mut ii) }.ok()?;
    let (color, mask) = (ii.hbmColor, ii.hbmMask);
    let out = (|| {
        if color.is_invalid() {
            return None;
        }
        let mut bm = BITMAP::default();
        if unsafe { GetObjectW(color.into(), std::mem::size_of::<BITMAP>() as i32, Some(&mut bm as *mut BITMAP as *mut c_void)) } == 0 {
            return None;
        }
        let (w, h) = (bm.bmWidth, bm.bmHeight);
        if !(1..=1024).contains(&w) || !(1..=1024).contains(&h) {
            return None;
        }
        let read = |hb: HBITMAP| -> Option<Vec<u8>> {
            let mut bi = BITMAPINFO::default();
            bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            bi.bmiHeader.biWidth = w;
            bi.bmiHeader.biHeight = -h; // 위에서 아래로
            bi.bmiHeader.biPlanes = 1;
            bi.bmiHeader.biBitCount = 32;
            bi.bmiHeader.biCompression = BI_RGB.0;
            let mut buf = vec![0u8; (w * h * 4) as usize];
            let dc = unsafe { GetDC(None) };
            let n = unsafe { GetDIBits(dc, hb, 0, h as u32, Some(buf.as_mut_ptr() as *mut c_void), &mut bi, DIB_RGB_COLORS) };
            unsafe { ReleaseDC(None, dc) };
            (n == h).then_some(buf)
        };
        let mut px = read(color)?;
        if px.chunks_exact(4).all(|c| c[3] == 0) {
            // 옛 아이콘(알파 없음): 가림 그림에서 검정 = 보이는 곳
            match (!mask.is_invalid()).then(|| read(mask)).flatten() {
                Some(m) => {
                    for (c, k) in px.chunks_exact_mut(4).zip(m.chunks_exact(4)) {
                        c[3] = if k[0] == 0 { 255 } else { 0 };
                    }
                }
                None => px.chunks_exact_mut(4).for_each(|c| c[3] = 255),
            }
        }
        px.chunks_exact_mut(4).for_each(|c| c.swap(0, 2)); // BGRA → RGBA
        Some((w as u32, h as u32, px))
    })();
    unsafe {
        if !color.is_invalid() {
            let _ = DeleteObject(color.into());
        }
        if !mask.is_invalid() {
            let _ = DeleteObject(mask.into());
        }
    }
    out
}

/// 펫 화면 웹뷰2 의 프로세스가 죽으면 알림(종류 번호: 0 웹뷰 전체 · 1 페이지 · 2 응답 없음 · 6 그리기 GPU …) — 그리기가 죽으면 펫 둘레가 흰 상자로 보일 수 있어 기록에 남김
/// (가상 PC 에선 재현 안 됨) 까닭을 기록에 남기고 앱이 되살리게
pub fn watch_webview(view: &wry::WebView, on_fail: impl Fn(i32) + 'static) {
    use webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_PROCESS_FAILED_KIND;
    use wry::WebViewExtWindows;
    let core = view.webview();
    let handler = webview2_com::ProcessFailedEventHandler::create(Box::new(move |_w, args| {
        let mut k = COREWEBVIEW2_PROCESS_FAILED_KIND(9);
        if let Some(a) = args {
            unsafe {
                let _ = a.ProcessFailedKind(&mut k);
            }
        }
        on_fail(k.0);
        Ok(())
    }));
    let mut token = 0i64;
    unsafe {
        let _ = core.add_ProcessFailed(&handler, &mut token);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 폴더를 열 때 이름이 같은 exe 가 옆에 있어도 폴더로 넘김. 파일과 설정 화면 주소는 그대로
    #[test]
    fn folder_opens_as_folder() {
        let d = std::env::temp_dir().join(format!("mypet-open-{}", std::process::id()));
        std::fs::create_dir_all(d.join("자료")).unwrap();
        std::fs::write(d.join("자료.exe"), "").unwrap();
        let folder = open_name(&d.join("자료"));
        assert_eq!(folder.to_string_lossy(), format!("{}\\", d.join("자료").display()));
        assert_eq!(open_name(Path::new(&folder)), folder, "이미 붙어 있으면 그대로");
        assert_eq!(open_name(&d.join("자료.exe")), d.join("자료.exe").as_os_str());
        assert_eq!(open_name(Path::new("ms-settings:appsfeatures")), "ms-settings:appsfeatures");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// 실행 파일 옆에 놓인 DLL 은 main 앞에서도 뒤에서도 안 올라감 — 이 시험 파일을 DLL 옆에 베껴 한 번 더 띄움
    #[test]
    fn side_dll_is_not_loaded() {
        let d = std::env::temp_dir().join(format!("mypet-side-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::copy(std::env::current_exe().unwrap(), d.join("t.exe")).unwrap();
        for n in ["cryptbase.dll", "version.dll"] {
            std::fs::copy(super::super::win_tool(n), d.join(n)).unwrap();
        }
        let out = Command::new(d.join("t.exe")).args(["--exact", "platform::win::tests::side_dll_case", "--ignored", "--nocapture"]).output().unwrap();
        let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        let _ = std::fs::remove_dir_all(&d);
        assert!(out.status.success() && text.contains("1 passed"), "{text}");
    }

    #[test]
    #[ignore = "side_dll_is_not_loaded 가 DLL 을 옆에 두고 띄움"]
    fn side_dll_case() {
        use windows::Win32::System::LibraryLoader::{GetModuleFileNameW, GetModuleHandleW, LoadLibraryW};
        let from = |name: &str| unsafe {
            let mut b = [0u16; 1024];
            let n = GetModuleFileNameW(Some(GetModuleHandleW(&HSTRING::from(name)).unwrap()), &mut b);
            String::from_utf16_lossy(&b[..n as usize]).to_lowercase()
        };
        assert!(from("cryptbase.dll").contains("system32"), "main 앞에서 {}", from("cryptbase.dll"));
        unsafe { LoadLibraryW(w!("version.dll")).unwrap() };
        assert!(from("version.dll").contains("system32"), "main 뒤에서 {}", from("version.dll"));
        let here = std::env::current_exe().unwrap().with_file_name("version.dll");
        assert!(unsafe { LoadLibraryW(&HSTRING::from(here.as_os_str())) }.is_ok(), "온 경로로 부르는 것은 됨");
    }

    /// 일하는 폴더에 놓인 같은 이름의 파일은 안 돎(npm 으로 깐 AI 처럼 .cmd 가 이름으로 부를 때)
    #[test]
    fn work_folder_is_not_searched() {
        let d = std::env::temp_dir().join(format!("mypet-plant-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("shim.cmd"), "@whoami.exe\r\n").unwrap();
        std::fs::copy(super::super::win_tool("hostname.exe"), d.join("whoami.exe")).unwrap();
        let run = |ready: bool| {
            let mut c = Command::new(d.join("shim.cmd"));
            c.current_dir(&d);
            if ready {
                prepare_child(&mut c);
            }
            String::from_utf8_lossy(&c.output().unwrap().stdout).trim().to_owned()
        };
        assert!(!run(false).contains('\\'), "그대로 부르면 놓인 파일이 돎");
        assert!(run(true).contains('\\'), "진짜 whoami 는 '컴퓨터\\사용자'");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// npm 껍데기는 진짜 프로그램을 바로 부르고, 그렇게 부른 프로그램이 여는 명령은 일하는 폴더의 것을 이름만으로 부를 수 있음
    #[test]
    fn npm_shim_is_skipped() {
        let d = std::env::temp_dir().join(format!("mypet-shim-{}", std::process::id()));
        let (npm, work, far) = (d.join("npm 폴더"), d.join("work"), d.join("nodejs"));
        for p in [&npm.join("node_modules/ai/bin"), &work, &far] {
            std::fs::create_dir_all(p).unwrap();
        }
        // cmd 를 AI 로 삼아, 그 안에서 여는 명령이 일하는 폴더의 배치 파일을 이름만으로 부르는지 봄
        std::fs::copy(super::super::win_tool("cmd.exe"), npm.join("node_modules/ai/bin/ai.exe")).unwrap();
        std::fs::write(npm.join("ai.cmd"), "@ECHO off\r\nSETLOCAL\r\n\"%dp0%\\node_modules\\ai\\bin\\ai.exe\"   %*\r\n").unwrap();
        std::fs::write(work.join("build.bat"), "@echo built\r\n").unwrap();
        let mut c = program(&npm.join("ai.cmd"), "");
        prepare_child(&mut c);
        assert!(c.get_program().to_string_lossy().ends_with("ai.exe"));
        let out = c.current_dir(&work).args(["/d", "/c", "build"]).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "built", "{}", String::from_utf8_lossy(&out.stderr));

        std::fs::write(npm.join("node_modules/ai/bin/ai.js"), "").unwrap();
        std::fs::write(npm.join("js.cmd"), "SET \"_prog=node\"\r\nendLocal & \"%_prog%\"  \"%dp0%\\node_modules\\ai\\bin\\ai.js\" %*\r\n").unwrap();
        assert!(program(&npm.join("js.cmd"), &far.to_string_lossy()).get_program().to_string_lossy().ends_with("js.cmd"), "node 가 없으면 껍데기로");
        std::fs::write(far.join("node.exe"), "").unwrap();
        let c = program(&npm.join("js.cmd"), &far.to_string_lossy());
        assert_eq!(c.get_program(), far.join("node.exe").as_os_str());
        assert!(c.get_args().next().is_some_and(|a| a.to_string_lossy().ends_with("ai.js")));
        let _ = std::fs::remove_dir_all(&d);
    }
}
