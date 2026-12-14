//! Windows implementation: app list, icons, launching, wallpaper, desktop pinning, hotkey.
//!
//! Apps come from the same virtual folder the Start menu uses (shell:AppsFolder),
//! which covers classic programs and Store/MSIX apps in one pass.

use super::{is_junk, IconPixels, RawApp};
use std::ffi::c_void;
use std::path::PathBuf;

use windows::core::{w, Interface, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{HANDLE, HWND, SIZE, S_OK};
use windows::Win32::Graphics::Gdi::{
    DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, DIB_RGB_COLORS, HBITMAP, HGDIOBJ,
};
use windows::Win32::System::Com::{
    CoInitializeEx, CoTaskMemFree, IBindCtx, COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, MOD_ALT, MOD_NOREPEAT, VK_SPACE,
};
use windows::Win32::UI::Shell::{
    BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, IShellItemImageFactory,
    SHGetKnownFolderItem, ShellExecuteW, KF_FLAG_DEFAULT, SIGDN_NORMALDISPLAY,
    SIGDN_PARENTRELATIVEPARSING, SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetMessageW, GetSystemMetrics, GetWindowLongPtrW, SetForegroundWindow,
    SetWindowLongPtrW, SetWindowPos, SystemParametersInfoW, GWLP_HWNDPARENT, GWL_EXSTYLE,
    HWND_BOTTOM, HWND_NOTOPMOST, HWND_TOPMOST, MSG, SM_CXSCREEN, SM_CYSCREEN, SPI_GETDESKWALLPAPER,
    SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SW_SHOWNORMAL,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, WM_HOTKEY, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
};

const ICON_PX: i32 = 96;

/// Call once, before any window exists, so sizes are in real pixels.
pub fn init_process() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

pub fn screen_size() -> (u32, u32) {
    unsafe {
        (
            GetSystemMetrics(SM_CXSCREEN).max(800) as u32,
            GetSystemMetrics(SM_CYSCREEN).max(600) as u32,
        )
    }
}

fn take_pwstr(p: PWSTR) -> String {
    unsafe {
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as *const c_void));
        s
    }
}

/// Runs on a worker thread. Takes ~0.5–2 s for a few hundred apps.
pub fn scan_apps() -> Vec<RawApp> {
    let mut out = Vec::new();
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let folder: IShellItem =
            match SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, HANDLE::default()) {
                Ok(f) => f,
                Err(_) => return out,
            };
        let items: IEnumShellItems = match folder.BindToHandler(None::<&IBindCtx>, &BHID_EnumItems) {
            Ok(e) => e,
            Err(_) => return out,
        };
        loop {
            let mut slot: [Option<IShellItem>; 1] = [None];
            let mut fetched = 0u32;
            if items.Next(&mut slot, Some(&mut fetched as *mut u32)) != S_OK || fetched == 0 {
                break;
            }
            let Some(item) = slot[0].take() else { break };
            let name = match item.GetDisplayName(SIGDN_NORMALDISPLAY) {
                Ok(p) => take_pwstr(p),
                Err(_) => continue,
            };
            let id = match item.GetDisplayName(SIGDN_PARENTRELATIVEPARSING) {
                Ok(p) => take_pwstr(p),
                Err(_) => continue,
            };
            if name.trim().is_empty() || is_junk(&name, &id) {
                continue;
            }
            let icon = icon_of(&item);
            out.push(RawApp { name, id, icon });
        }
    }
    out
}

unsafe fn icon_of(item: &IShellItem) -> Option<IconPixels> {
    let factory: IShellItemImageFactory = item.cast().ok()?;
    let hbm: HBITMAP = factory
        .GetImage(SIZE { cx: ICON_PX, cy: ICON_PX }, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK)
        .ok()?;
    let px = bitmap_pixels(hbm);
    let _ = DeleteObject(HGDIOBJ(hbm.0));
    px
}

unsafe fn bitmap_pixels(hbm: HBITMAP) -> Option<IconPixels> {
    let mut bm = BITMAP::default();
    if GetObjectW(
        HGDIOBJ(hbm.0),
        std::mem::size_of::<BITMAP>() as i32,
        Some(&mut bm as *mut BITMAP as *mut c_void),
    ) == 0
    {
        return None;
    }
    let (w, h) = (bm.bmWidth.max(1), bm.bmHeight.max(1));
    let mut info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h, // top-down rows
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut buf = vec![0u8; (w * h * 4) as usize];
    let dc = GetDC(HWND::default());
    let rows = GetDIBits(
        dc,
        hbm,
        0,
        h as u32,
        Some(buf.as_mut_ptr() as *mut c_void),
        &mut info,
        DIB_RGB_COLORS,
    );
    ReleaseDC(HWND::default(), dc);
    if rows == 0 {
        return None;
    }
    // BGRA -> RGBA. Old icons sometimes carry no alpha at all: treat those as opaque.
    let has_alpha = buf.chunks_exact(4).any(|p| p[3] != 0);
    for p in buf.chunks_exact_mut(4) {
        p.swap(0, 2);
        if !has_alpha {
            p[3] = 255;
        }
    }
    Some(IconPixels { w: w as u32, h: h as u32, rgba_premul: buf })
}

pub fn launch(id: &str) {
    let target = HSTRING::from(format!("shell:AppsFolder\\{id}"));
    unsafe {
        ShellExecuteW(
            HWND::default(),
            w!("open"),
            &target,
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    }
}

pub fn wallpaper_path() -> Option<PathBuf> {
    let mut buf = [0u16; 520];
    unsafe {
        SystemParametersInfoW(
            SPI_GETDESKWALLPAPER,
            buf.len() as u32,
            Some(buf.as_mut_ptr() as *mut c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .ok()?;
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    let s = String::from_utf16_lossy(&buf[..len]);
    if s.is_empty() {
        None
    } else {
        Some(PathBuf::from(s))
    }
}

fn hwnd(raw: isize) -> HWND {
    HWND(raw as *mut c_void)
}

/// Borderless, full-screen, kept off the taskbar and Alt-Tab.
/// In desktop mode it is owned by the desktop window, so it sits right above the
/// wallpaper, stays under your other windows and survives "Show desktop".
pub fn configure_window(raw: isize, desktop_mode: bool) {
    let h = hwnd(raw);
    unsafe {
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
        let ex = (ex | WS_EX_TOOLWINDOW.0 as isize) & !(WS_EX_APPWINDOW.0 as isize);
        SetWindowLongPtrW(h, GWL_EXSTYLE, ex);
        let (w, hh) = screen_size();
        let _ = SetWindowPos(h, HWND::default(), 0, 0, w as i32, hh as i32, SWP_NOACTIVATE | SWP_FRAMECHANGED);
        if desktop_mode {
            if let Ok(progman) = FindWindowW(w!("Progman"), PCWSTR::null()) {
                SetWindowLongPtrW(h, GWLP_HWNDPARENT, progman.0 as isize);
            }
            send_back(raw);
        }
    }
}

pub fn send_back(raw: isize) {
    unsafe {
        let _ = SetWindowPos(hwnd(raw), HWND_BOTTOM, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

pub fn bring_front(raw: isize) {
    let h = hwnd(raw);
    unsafe {
        let _ = SetWindowPos(h, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW);
        let _ = SetWindowPos(h, HWND_NOTOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW);
        let _ = SetForegroundWindow(h);
    }
}

/// Alt+Space anywhere calls `on_press` (from a background thread).
pub fn spawn_hotkey<F: Fn() + Send + 'static>(on_press: F) {
    std::thread::spawn(move || unsafe {
        if RegisterHotKey(HWND::default(), 1, MOD_ALT | MOD_NOREPEAT, VK_SPACE.0 as u32).is_err() {
            eprintln!("Tara: Alt+Space is taken by another app; hotkey disabled.");
            return;
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {
            if msg.message == WM_HOTKEY {
                on_press();
            }
        }
    });
}
