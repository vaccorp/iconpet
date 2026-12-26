//! 윈도우 — 바탕화면 아이콘을 휴지통으로(약속·이름 맞추기는 trash.rs).
//! 부르는 쪽이 따로 된 실에서 부름(펫·화면이 안 멈춤). COM 은 이 일 안에서 열고(STA — IFileOperation 이 요구) 닫음.
//! 순서: 읽어 둔 아이콘 목록에서 번호 → 이름 → 바탕화면 셸 항목(사용자 + 공용 + 가상 항목) 중 표시 이름이 같은 것 하나 →
//! 바탕화면 폴더 바로 아래의 파일·폴더인지 → 휴지통이 있는 고정 드라이브인지 → 지우기 권한(권한 올리기 창이 뜨지 않게 미리) →
//! IFileOperation 휴지통 보내기. 지우기 바로 전에 셸이 "휴지통에 못 넣음(영구 삭제)"으로 알리면 멈춤 → 영구 삭제는 하지 않음.

use super::trash::{self, DeskItem};
use std::ffi::c_void;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use windows::Win32::Foundation::{HWND, S_OK};
use windows::Win32::Storage::FileSystem::GetDriveTypeW;
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IBindCtx,
};
use windows::Win32::UI::Shell::Common::{ITEMIDLIST, STRRET};
use windows::Win32::UI::Shell::{
    COPYENGINE_E_RECYCLE_BIN_NOT_FOUND, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FOF_WANTNUKEWARNING, FOFX_EARLYFAILURE,
    FOFX_RECYCLEONDELETE, FOLDERID_Desktop, FOLDERID_PublicDesktop, FileOperation, IEnumIDList, IFileOperation, IFileOperationProgressSink,
    IFileOperationProgressSink_Impl, IShellFolder, IShellItem, SHCONTF_FOLDERS, SHCONTF_INCLUDEHIDDEN, SHCONTF_NONFOLDERS, SHCreateItemFromParsingName,
    SHGDN_FORPARSING, SHGDN_NORMAL, SHGDNF, SHGetDesktopFolder, StrRetToStrW, TSF_DELETE_RECYCLE_IF_POSSIBLE,
};
use windows::core::{HRESULT, HSTRING, PCWSTR, PWSTR, Ref, implement};

/// GetDriveTypeW 의 고정 디스크(DRIVE_FIXED)
const DRIVE_FIXED: u32 = 3;

/// 펫 화면이 고른 아이콘(번호)을 휴지통으로 — (됐는지, 펫 화면에 보일 말). 따로 된 실에서 부를 것(몇 초 걸릴 수 있음)
pub fn trash_icon(id: u64) -> (bool, String) {
    // 한 번에 하나씩(빨리 여러 번 눌러도 차례로)
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let icons = super::win::icon_list();
    let (name, r) = match icons.iter().find(|i| i.0 == id) {
        None => (format!("번호 {id}"), Err(trash::TRASH_GONE.to_owned())),
        Some(i) => {
            let on_screen = icons.iter().filter(|j| j.2 == i.2).count();
            (i.2.clone(), with_com(|| trash_named(&i.2, on_screen)))
        }
    };
    let (ok, msg) = match r {
        Ok(()) => (true, trash::TRASH_OK.to_owned()),
        Err(m) => (false, m),
    };
    crate::config::log(format!("펫 아이콘 휴지통: {name} → {msg}"));
    if ok {
        super::win::icon_gone(id);
    }
    (ok, trash::shown(&msg))
}

/// 이 실에서 COM(STA)을 열고 일을 한 뒤 닫음 — 일 안의 COM 것은 일이 끝날 때 다 놓임
pub(super) fn with_com<T>(f: impl FnOnce() -> T) -> T {
    let opened = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) }.is_ok();
    let r = f();
    if opened {
        unsafe { CoUninitialize() };
    }
    r
}

fn trash_named(label: &str, on_screen: usize) -> Result<(), String> {
    let user = super::win::known_folder(&FOLDERID_Desktop).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    let public = super::win::known_folder(&FOLDERID_PublicDesktop).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    let items = desktop_items().map_err(|e| format!("{} ({})", trash::TRASH_NOT_FOUND, e.code()))?;
    let item = trash::match_desk_item(label, on_screen, &items).map_err(str::to_owned)?;
    trash::own_desktop(&item.parse, &user, &public).map_err(str::to_owned)?; // 자기 바탕화면 파일만(공용·가상 항목은 거절)
    let path = item.parse.as_str();
    // 휴지통이 있는 고정 디스크만(USB·네트워크·CD 는 지우면 영구 삭제)
    let root = trash::drive_root(path).ok_or(trash::TRASH_NO_BIN)?;
    if unsafe { GetDriveTypeW(&HSTRING::from(root)) } != DRIVE_FIXED {
        return Err(trash::TRASH_NO_BIN.to_owned());
    }
    can_delete(path)?;
    recycle(path)
}

/// 바탕화면 셸 폴더(사용자 + 공용 + 가상 항목)의 항목들 — 표시 이름과 셸 경로
fn desktop_items() -> windows::core::Result<Vec<DeskItem>> {
    unsafe {
        let desk: IShellFolder = SHGetDesktopFolder()?;
        let mut en: Option<IEnumIDList> = None;
        let flags = (SHCONTF_FOLDERS.0 | SHCONTF_NONFOLDERS.0 | SHCONTF_INCLUDEHIDDEN.0) as u32;
        desk.EnumObjects(HWND::default(), flags, &mut en).ok()?;
        let Some(en) = en else { return Ok(Vec::new()) }; // 항목 없음
        let mut out = Vec::new();
        loop {
            let mut one = [std::ptr::null_mut::<ITEMIDLIST>(); 1];
            let mut got = 0u32;
            if en.Next(&mut one, Some(&mut got)) != S_OK || got == 0 || one[0].is_null() {
                break;
            }
            let pidl = one[0];
            let name = display_name(&desk, pidl, SHGDN_NORMAL);
            let parse = display_name(&desk, pidl, SHGDN_FORPARSING);
            CoTaskMemFree(Some(pidl as *const c_void));
            if let (Some(name), Some(parse)) = (name, parse) {
                out.push(DeskItem { name, parse });
            }
        }
        Ok(out)
    }
}

/// 셸 폴더 안 항목의 이름(표시 이름·셸 경로)
pub(super) unsafe fn display_name(folder: &IShellFolder, pidl: *const ITEMIDLIST, how: SHGDNF) -> Option<String> {
    unsafe {
        let mut sr: STRRET = std::mem::zeroed();
        folder.GetDisplayNameOf(pidl, how, &mut sr).ok()?;
        let mut p = PWSTR::null();
        StrRetToStrW(&mut sr, Some(pidl), &mut p).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const c_void));
        s
    }
}

/// 지우기 권한으로 열어 봄 — 권한이 없으면 휴지통 보내기가 권한 올리기 창을 띄울 수 있어 미리 거름
fn can_delete(path: &str) -> Result<(), String> {
    use std::os::windows::fs::OpenOptionsExt;
    const DELETE: u32 = 0x0001_0000;
    const SHARE_ALL: u32 = 0x7; // 읽기·쓰기·지우기 함께 열기 허용
    const BACKUP_SEMANTICS: u32 = 0x0200_0000; // 폴더도 열림
    const OPEN_REPARSE_POINT: u32 = 0x0020_0000; // 연결(링크) 자체를 봄
    let r = std::fs::OpenOptions::new().access_mode(DELETE).share_mode(SHARE_ALL).custom_flags(BACKUP_SEMANTICS | OPEN_REPARSE_POINT).open(path);
    match r {
        Ok(_) => Ok(()),
        Err(e) if e.raw_os_error() == Some(5) => Err(trash::TRASH_NO_RIGHT.to_owned()),
        Err(e) if e.raw_os_error() == Some(32) => Err(trash::TRASH_IN_USE.to_owned()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(trash::TRASH_NOT_FOUND.to_owned()),
        Err(_) => Ok(()), // 그 밖은 휴지통 보내기가 다시 가림
    }
}

/// 지우기 바로 전·뒤에 셸이 알려 주는 것을 봄: 휴지통에 못 넣으면(영구 삭제가 될 때) 멈춤
#[implement(IFileOperationProgressSink)]
struct Guard {
    /// 0 아직 · 1 휴지통으로 감 · 2 영구 삭제라 멈춤 · 3 휴지통에 남지 않음(영구 삭제됨)
    state: Arc<AtomicU8>,
}

impl IFileOperationProgressSink_Impl for Guard_Impl {
    fn PreDeleteItem(&self, dwflags: u32, _item: Ref<IShellItem>) -> windows::core::Result<()> {
        if dwflags & TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32 == 0 {
            self.state.store(2, Ordering::SeqCst);
            return Err(COPYENGINE_E_RECYCLE_BIN_NOT_FOUND.into());
        }
        Ok(())
    }
    fn PostDeleteItem(&self, _dwflags: u32, _item: Ref<IShellItem>, hrdelete: HRESULT, newly: Ref<IShellItem>) -> windows::core::Result<()> {
        // 휴지통으로 갔으면 휴지통 안 항목이 옴, 영구 삭제면 없음
        if hrdelete.is_ok() && self.state.load(Ordering::SeqCst) != 2 {
            self.state.store(if newly.is_some() { 1 } else { 3 }, Ordering::SeqCst);
        }
        Ok(())
    }
    fn StartOperations(&self) -> windows::core::Result<()> {
        Ok(())
    }
    fn FinishOperations(&self, _hrresult: HRESULT) -> windows::core::Result<()> {
        Ok(())
    }
    fn PreRenameItem(&self, _dwflags: u32, _item: Ref<IShellItem>, _newname: &PCWSTR) -> windows::core::Result<()> {
        Ok(())
    }
    fn PostRenameItem(&self, _dwflags: u32, _item: Ref<IShellItem>, _newname: &PCWSTR, _hr: HRESULT, _newly: Ref<IShellItem>) -> windows::core::Result<()> {
        Ok(())
    }
    fn PreMoveItem(&self, _dwflags: u32, _item: Ref<IShellItem>, _dest: Ref<IShellItem>, _newname: &PCWSTR) -> windows::core::Result<()> {
        Ok(())
    }
    fn PostMoveItem(
        &self,
        _dwflags: u32,
        _item: Ref<IShellItem>,
        _dest: Ref<IShellItem>,
        _newname: &PCWSTR,
        _hr: HRESULT,
        _newly: Ref<IShellItem>,
    ) -> windows::core::Result<()> {
        Ok(())
    }
    fn PreCopyItem(&self, _dwflags: u32, _item: Ref<IShellItem>, _dest: Ref<IShellItem>, _newname: &PCWSTR) -> windows::core::Result<()> {
        Ok(())
    }
    fn PostCopyItem(
        &self,
        _dwflags: u32,
        _item: Ref<IShellItem>,
        _dest: Ref<IShellItem>,
        _newname: &PCWSTR,
        _hr: HRESULT,
        _newly: Ref<IShellItem>,
    ) -> windows::core::Result<()> {
        Ok(())
    }
    fn PreNewItem(&self, _dwflags: u32, _dest: Ref<IShellItem>, _newname: &PCWSTR) -> windows::core::Result<()> {
        Ok(())
    }
    fn PostNewItem(
        &self,
        _dwflags: u32,
        _dest: Ref<IShellItem>,
        _newname: &PCWSTR,
        _template: &PCWSTR,
        _attrs: u32,
        _hr: HRESULT,
        _newitem: Ref<IShellItem>,
    ) -> windows::core::Result<()> {
        Ok(())
    }
    fn UpdateProgress(&self, _total: u32, _sofar: u32) -> windows::core::Result<()> {
        Ok(())
    }
    fn ResetTimer(&self) -> windows::core::Result<()> {
        Ok(())
    }
    fn PauseTimer(&self) -> windows::core::Result<()> {
        Ok(())
    }
    fn ResumeTimer(&self) -> windows::core::Result<()> {
        Ok(())
    }
}

/// 휴지통으로(되살리기 가능). 묻는 창·진행 창·오류 창 없이 — 사람은 펫 화면에서 이미 [휴지통으로]를 눌렀음.
/// 영구 삭제가 될 때만 윈도우가 경고하게(FOF_WANTNUKEWARNING) 해 두고, 그 전에 Guard 가 멈춤
fn recycle(path: &str) -> Result<(), String> {
    let fail = |e: windows::core::Error| format!("{} ({})", trash::TRASH_FAIL, e.code());
    let state = Arc::new(AtomicU8::new(0));
    let done = unsafe {
        let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL).map_err(fail)?;
        op.SetOperationFlags(
            FOF_ALLOWUNDO | FOFX_RECYCLEONDELETE | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI | FOF_WANTNUKEWARNING | FOFX_EARLYFAILURE,
        )
        .map_err(fail)?;
        let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(path), None::<&IBindCtx>).map_err(fail)?;
        // 알림은 작업 전체에 붙임(항목마다 붙이는 자리는 비움 — 두 번 오지 않게)
        let sink: IFileOperationProgressSink = Guard { state: state.clone() }.into();
        let cookie = op.Advise(&sink).map_err(fail)?;
        let r = op.DeleteItem(&item, None::<&IFileOperationProgressSink>).and_then(|()| op.PerformOperations());
        let _ = op.Unadvise(cookie);
        r
    };
    let still = std::fs::symlink_metadata(path).is_ok();
    let st = state.load(Ordering::SeqCst);
    match st {
        2 => return Err(trash::TRASH_NO_BIN.to_owned()),
        3 => return Err(trash::TRASH_NUKED.to_owned()),
        _ => {}
    }
    if !still && (st == 1 || done.is_ok()) {
        return Ok(());
    }
    match done {
        Ok(()) => Err(trash::TRASH_FAIL.to_owned()),
        Err(e) if e.code() == HRESULT(0x8007_0005_u32 as i32) => Err(trash::TRASH_NO_RIGHT.to_owned()),
        Err(e) if e.code() == HRESULT(0x8007_0020_u32 as i32) => Err(trash::TRASH_IN_USE.to_owned()),
        Err(e) => Err(fail(e)),
    }
}
