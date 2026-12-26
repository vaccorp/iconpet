//! 웹뷰2 로더를 exe 안에 — 맥에서 gnullvm 으로 교차 빌드할 때만(build.rs 가 `wv2_static` 을 켬).
//!
//! webview2-com-sys 는 msvc 가 아니면 `WebView2Loader.dll` 을 exe 옆에 두고 부르게 링크한다. 우리는 같은 크레이트에 든
//! 마이크로소프트 공식 정적 로더(WebView2LoaderStatic.lib, MSVC 로 만든 COFF)를 함께 링크해 DLL 없이 exe 하나로 돈다.
//! 그 정적 로더가 MSVC 런타임에서 기대하는 조각 몇 개를 여기서 채운다(C++ 예외 처리는 쓰지 않는 라이브러리라 조각이 적다):
//!  - operator new(nothrow)/new[]/delete(크기)/delete[], std::nothrow → CRT malloc·free
//!  - /GS 스택 보호 쿠키(__security_cookie·__security_check_cookie)
//!  - 스레드 안전 정적 초기화(_Init_thread_header·footer·abort, TLS _Init_thread_epoch)
//!  - webview2-com 이 부르는 두 함수의 `__imp_` 주소 → 정적 로더(LTO 를 끈 개발 빌드용 — 릴리스(LTO)에서는 같은 이름이
//!    하나로 합쳐져 wry 가 정적 로더 함수를 바로 부른다. 두 경우 모두 WebView2Loader.dll 가져오기가 생기지 않음:
//!    scripts/build-win.sh 가 가져오는 DLL 목록으로 확인)
#![allow(non_upper_case_globals, non_snake_case, clippy::missing_safety_doc)]

use std::ffi::c_void;
use std::sync::{Condvar, Mutex};

unsafe extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    fn free(ptr: *mut c_void);
}

// ---------- C++ new/delete (MSVC 이름) ----------

#[unsafe(export_name = "??2@YAPEAX_KAEBUnothrow_t@std@@@Z")]
pub unsafe extern "C" fn msvc_new_nothrow(size: usize, _nothrow: *const c_void) -> *mut c_void {
    unsafe { malloc(size.max(1)) }
}

#[unsafe(export_name = "??_U@YAPEAX_K@Z")]
pub unsafe extern "C" fn msvc_new_array(size: usize) -> *mut c_void {
    let p = unsafe { malloc(size.max(1)) };
    if p.is_null() {
        std::process::abort();
    }
    p
}

#[unsafe(export_name = "??3@YAXPEAX_K@Z")]
pub unsafe extern "C" fn msvc_delete_sized(ptr: *mut c_void, _size: usize) {
    unsafe { free(ptr) }
}

#[unsafe(export_name = "??_V@YAXPEAX@Z")]
pub unsafe extern "C" fn msvc_delete_array(ptr: *mut c_void) {
    unsafe { free(ptr) }
}

#[unsafe(export_name = "?nothrow@std@@3Unothrow_t@1@B")]
pub static MSVC_STD_NOTHROW: u8 = 0;

// ---------- /GS 스택 보호 ----------

#[unsafe(no_mangle)]
pub static mut __security_cookie: u64 = 0x0000_2B99_2DDF_A232;

// 돌려줄 값(rax)을 건드리면 안 되므로 어셈블리로: 쿠키가 같으면 그냥 돌아가고, 다르면 멈춤
core::arch::global_asm!(
    ".globl __security_check_cookie",
    "__security_check_cookie:",
    "cmp rcx, qword ptr [rip + __security_cookie]",
    "jne 2f",
    "ret",
    "2:",
    "ud2",
);

// ---------- 스레드 안전 정적 초기화(MSVC "magic statics") ----------
// 생성된 코드: if (guard > _Init_thread_epoch[TLS]) { _Init_thread_header(&guard); if (guard == -1) { 초기화; _Init_thread_footer(&guard); } }
// 스레드별 epoch 는 늘 INT_MIN 그대로 둔다 → 끝난 뒤에도 header 를 한 번 거치지만(잠깐 잠금) 결과는 같다.

#[unsafe(no_mangle)]
#[unsafe(link_section = ".tls$")]
pub static mut _Init_thread_epoch: i32 = i32::MIN;

static INIT_LOCK: Mutex<i32> = Mutex::new(i32::MIN); // 안에 든 값 = 전체 epoch
static INIT_CV: Condvar = Condvar::new();

#[unsafe(no_mangle)]
pub unsafe extern "C" fn _Init_thread_header(guard: *mut i32) {
    let mut g = INIT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        if guard.read_volatile() == 0 {
            guard.write_volatile(-1); // 이 스레드가 초기화
            return;
        }
        while guard.read_volatile() == -1 {
            g = INIT_CV.wait(g).unwrap_or_else(|e| e.into_inner());
            if guard.read_volatile() == 0 {
                guard.write_volatile(-1); // 앞 스레드가 그만둠 → 이 스레드가
                return;
            }
        }
    }
    drop(g);
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn _Init_thread_footer(guard: *mut i32) {
    let mut g = INIT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    *g = g.wrapping_add(1).max(i32::MIN + 1);
    unsafe { guard.write_volatile(*g) };
    drop(g);
    INIT_CV.notify_all();
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn _Init_thread_abort(guard: *mut i32) {
    let g = INIT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    unsafe { guard.write_volatile(0) };
    drop(g);
    INIT_CV.notify_all();
}

// ---------- 웹뷰2 로더 함수 ----------

type CreateEnvFn = unsafe extern "system" fn(*const u16, *const u16, *mut c_void, *mut c_void) -> i32;
type VersionFn = unsafe extern "system" fn(*const u16, *mut *mut u16) -> i32;

// 정적 로더(build.rs 가 libwv2loader_static.a 로 링크)
unsafe extern "system" {
    fn CreateCoreWebView2EnvironmentWithOptions(folder: *const u16, data: *const u16, options: *mut c_void, handler: *mut c_void) -> i32;
    fn GetAvailableCoreWebView2BrowserVersionString(folder: *const u16, version: *mut *mut u16) -> i32;
}

// webview2-com-sys 의 dllimport 부름(`call [__imp_X]`)이 이 주소를 쓴다 → WebView2Loader.dll 가져오기가 생기지 않음
#[unsafe(no_mangle)]
#[used]
pub static __imp_CreateCoreWebView2EnvironmentWithOptions: CreateEnvFn = CreateCoreWebView2EnvironmentWithOptions;

#[unsafe(no_mangle)]
#[used]
pub static __imp_GetAvailableCoreWebView2BrowserVersionString: VersionFn = GetAvailableCoreWebView2BrowserVersionString;
