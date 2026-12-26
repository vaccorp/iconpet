//! 윈도우 — 바로 열기(quick.rs): 바탕화면 셸 항목과 그 아이콘(탐색기 그대로), 열기(두 번 누른 것과 같게).
//! 셸 바탕화면은 탐색기가 바탕화면에 그리는 목록과 같은 곳(사용자·공용 바탕화면 + 내 PC·휴지통 같은 항목).
//! 넣는 것(quick::pick): 사용자·공용 바탕화면 폴더 바로 아래의 파일·폴더·바로가기 + 지금 바탕화면에 보이는 가상 항목(내 PC·휴지통 등) —
//! 바탕화면 아이콘 설정에서 끈 '제어판'·'네트워크' 같은 것은 띄우지 않음. 숨김 파일(desktop.ini 등)은 읽지 않음.
//! 따로 된 실에서 부름 — COM(STA)은 일 안에서 열고 닫음(trash_win.rs with_com).

use super::trash::desktop_place;
use super::trash_win::{display_name, with_com};
use crate::quick::Item;
use std::ffi::c_void;
use windows::Win32::Foundation::{HWND, S_OK};
use windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Controls::{IImageList, ILD_TRANSPARENT};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{
    FOLDERID_Desktop, FOLDERID_PublicDesktop, IEnumIDList, ILFree, IShellFolder, SEE_MASK_FLAG_NO_UI, SEE_MASK_IDLIST, SEE_MASK_NOASYNC,
    SHCONTF_FOLDERS, SHCONTF_NONFOLDERS, SHELLEXECUTEINFOW, SHFILEINFOW, SHGDN_FORPARSING, SHGDN_NORMAL, SHGFI_PIDL, SHGFI_SYSICONINDEX,
    SHGetDesktopFolder, SHGetFileInfoW, SHGetImageList, SHIL_EXTRALARGE, SHParseDisplayName, ShellExecuteExW,
};
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, SW_SHOWNORMAL};
use windows::core::{HSTRING, PCWSTR};

/// 바탕화면 항목(이름·열쇠·48px 아이콘)
pub fn quick_items() -> Vec<Item> {
    let user = super::win::known_folder(&FOLDERID_Desktop).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    let public = super::win::known_folder(&FOLDERID_PublicDesktop).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    let r = with_com(|| unsafe {
        // 지금 바탕화면에 보이는 이름 — 그 자리에서 읽음(못 읽으면 펫 화면이 읽어 둔 목록)
        let shown = super::win::desktop_names_now().unwrap_or_else(|| super::win::desktop_icons().into_iter().map(|i| i.2).collect());
        read(&shown, &user, &public)
    });
    match r {
        Ok(l) => l,
        Err(e) => {
            crate::config::log(format!("바로 열기: 바탕화면을 못 읽음 ({})", e.code()));
            Vec::new()
        }
    }
}

unsafe fn read(shown: &[String], user: &str, public: &str) -> windows::core::Result<Vec<Item>> {
    unsafe {
        let desk: IShellFolder = SHGetDesktopFolder()?;
        let mut en: Option<IEnumIDList> = None;
        desk.EnumObjects(HWND::default(), (SHCONTF_FOLDERS.0 | SHCONTF_NONFOLDERS.0) as u32, &mut en).ok()?;
        let Some(en) = en else { return Ok(Vec::new()) };
        let images: Option<IImageList> = SHGetImageList(SHIL_EXTRALARGE as i32).ok();
        // 먼저 다 모은 뒤 고름(quick::pick — 보이는 이름을 파일 항목이 먼저 가져감)
        let mut found: Vec<(*mut ITEMIDLIST, (String, String, bool))> = Vec::new();
        loop {
            let mut one = [std::ptr::null_mut::<ITEMIDLIST>(); 1];
            let mut got = 0u32;
            if en.Next(&mut one, Some(&mut got)) != S_OK || got == 0 || one[0].is_null() {
                break;
            }
            let pidl = one[0];
            match (display_name(&desk, pidl, SHGDN_NORMAL), display_name(&desk, pidl, SHGDN_FORPARSING)) {
                (Some(name), Some(parse)) => {
                    let file = desktop_place(&parse, user, public).is_some();
                    found.push((pidl, (name, parse, file)));
                }
                _ => CoTaskMemFree(Some(pidl as *const c_void)),
            }
        }
        let keep = crate::quick::pick(&found.iter().map(|f| f.1.clone()).collect::<Vec<_>>(), shown);
        let mut out = Vec::new();
        for ((pidl, (name, id, _)), k) in found.into_iter().zip(keep) {
            if k {
                // 바탕화면 셸 폴더의 자식 항목 번호는 바탕화면이 뿌리라 그대로 전체 번호 — 아이콘을 그 번호로 물음
                let icon = images.as_ref().and_then(|l| icon_of(l, pidl));
                out.push(Item { id, name, icon });
            }
            CoTaskMemFree(Some(pidl as *const c_void));
        }
        Ok(out)
    }
}

/// 셸 항목 번호 → 탐색기가 보이는 48px 아이콘 PNG
unsafe fn icon_of(list: &IImageList, pidl: *const ITEMIDLIST) -> Option<Vec<u8>> {
    unsafe {
        let mut info = SHFILEINFOW::default();
        let r = SHGetFileInfoW(
            PCWSTR(pidl as *const u16),
            FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&mut info),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_PIDL | SHGFI_SYSICONINDEX,
        );
        if r == 0 {
            return None;
        }
        let icon = list.GetIcon(info.iIcon, ILD_TRANSPARENT.0).ok()?;
        let rgba = super::win::icon_rgba(icon);
        let _ = DestroyIcon(icon);
        let (w, h, px) = rgba?;
        super::encode_png(w, h, &px)
    }
}

/// 열쇠(셸 경로)를 엶 — 바탕화면에서 두 번 누른 것과 같은 기본 동작. 끝날 때까지 기다림(따로 된 실에서 부를 것)
pub fn quick_open(id: &str) -> Result<(), String> {
    let id = id.to_owned();
    with_com(move || unsafe {
        let mut pidl: *mut ITEMIDLIST = std::ptr::null_mut();
        if SHParseDisplayName(&HSTRING::from(id.as_str()), None, &mut pidl, 0, None).is_err() || pidl.is_null() {
            return Err(crate::lang::t("바탕화면에서 없어졌어요").to_owned());
        }
        let mut info = SHELLEXECUTEINFOW {
            cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_IDLIST | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
            lpIDList: pidl as *mut c_void,
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        let r = ShellExecuteExW(&mut info);
        ILFree(Some(pidl as *const ITEMIDLIST));
        match r {
            // 관리자 권한 창에서 사람이 [아니요]를 누름(ERROR_CANCELLED) — 사람이 고른 것이라 알림 없이 끝
            Err(e) if e.code().0 as u32 == 0x8007_04C7 => Ok(()),
            r => r.map_err(|e| format!("{} ({})", crate::lang::t("열지 못했어요"), e.code())),
        }
    })
}
