//! Windows implementation: app list, icons, launching, wallpaper, desktop pinning, hotkey.
//!
//! Apps come from the same virtual folder the Start menu uses (shell:AppsFolder),
//! which covers classic programs and Store/MSIX apps in one pass.

use super::{is_junk, IconPixels, RawApp};
use std::ffi::c_void;
use std::path::PathBuf;

use windows::core::{w, Interface, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{BOOL, ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, ERROR_SUCCESS, HANDLE, HWND, RECT, SIZE};
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegEnumValueW, RegOpenKeyExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_SZ,
};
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
    HWND_BOTTOM, HWND_NOTOPMOST, HWND_TOPMOST, MSG, SM_CXSCREEN, SM_CYSCREEN,
    SPI_GETCLIENTAREAANIMATION, SPI_GETDESKWALLPAPER, SPI_GETWORKAREA,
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

/// The part of the screen not covered by the taskbar: (x, y, width, height).
pub fn work_area() -> (i32, i32, u32, u32) {
    let mut r = RECT::default();
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some(&mut r as *mut RECT as *mut c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .is_ok()
    };
    if ok && r.right > r.left && r.bottom > r.top {
        (r.left, r.top, (r.right - r.left) as u32, (r.bottom - r.top) as u32)
    } else {
        let (w, h) = screen_size();
        (0, 0, w, h)
    }
}

/// True when Windows "Show animations" (SPI_GETCLIENTAREAANIMATION) is OFF — the
/// user asked the OS for reduced motion. Defaults to false (animations allowed) if
/// the query fails, so a bad read never freezes motion.
pub fn reduced_motion() -> bool {
    let mut anim = BOOL(1);
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some(&mut anim as *mut BOOL as *mut c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .is_ok()
    };
    ok && !anim.as_bool()
}

/// How many times each program was started, from Windows' own records (UserAssist).
/// Keys are lower-cased app ids, plus bare file names as a fallback.
pub fn usage_counts() -> std::collections::HashMap<String, u32> {
    let mut out = std::collections::HashMap::new();
    const GUIDS: [&str; 2] = ["{CEBFF5CD-ACE2-4F4F-9178-9926F41749EA}", "{F4E57C4B-2036-45F0-A9AB-443BCFE33D9F}"];
    for g in GUIDS {
        let path = HSTRING::from(format!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\UserAssist\\{g}\\Count"));
        let mut key = HKEY::default();
        unsafe {
            if RegOpenKeyExW(HKEY_CURRENT_USER, &path, 0, KEY_READ, &mut key) != ERROR_SUCCESS {
                continue;
            }
            let mut idx = 0u32;
            loop {
                let mut name = [0u16; 1024];
                let mut nlen = name.len() as u32;
                let mut data = [0u8; 128];
                let mut dlen = data.len() as u32;
                let r = RegEnumValueW(key, idx, PWSTR(name.as_mut_ptr()), &mut nlen, None, None, Some(data.as_mut_ptr()), Some(&mut dlen));
                idx += 1;
                if r == ERROR_MORE_DATA {
                    continue;
                }
                if r != ERROR_SUCCESS {
                    break;
                }
                if dlen < 8 {
                    continue;
                }
                let count = u32::from_le_bytes([data[4], data[5], data[6], data[7]]);
                if count == 0 {
                    continue;
                }
                let decoded: String = String::from_utf16_lossy(&name[..nlen as usize])
                    .chars()
                    .map(|c| match c {
                        'a'..='z' => (((c as u8 - b'a' + 13) % 26) + b'a') as char,
                        'A'..='Z' => (((c as u8 - b'A' + 13) % 26) + b'A') as char,
                        _ => c,
                    })
                    .collect::<String>()
                    .to_lowercase();
                let file = decoded.rsplit('\\').next().unwrap_or("").to_string();
                let e = out.entry(decoded).or_insert(0);
                *e = (*e).max(count);
                if !file.is_empty() {
                    let f = out.entry(file).or_insert(0);
                    *f = (*f).max(count);
                }
            }
            let _ = RegCloseKey(key);
        }
    }
    out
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
            if items.Next(&mut slot, Some(&mut fetched as *mut u32)).is_err() || fetched == 0 {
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

/// Open a URL in the OS default browser. SECURITY: `ShellExecuteW "open"` runs
/// whatever handler is registered for the scheme (including `file:`, `ms-*`, an
/// `.exe` path), so the caller MUST pass only an already-validated http/https URL
/// (see `handoff::safe_http_url`). Parameters and working directory stay null.
pub fn open_url_default(url: &str) {
    let target = HSTRING::from(url);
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

/// Enable or disable "start Tara when Windows starts" for the current user, via the
/// HKCU `…\CurrentVersion\Run` value (no admin). `value` is the already-quoted exe
/// path from `startup::run_value`; nothing else is written. Returns whether the
/// change took effect (deleting an absent value counts as success).
pub fn set_run_at_startup(enable: bool, value: &str) -> bool {
    let path = HSTRING::from("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    let name = HSTRING::from(crate::startup::RUN_VALUE_NAME);
    unsafe {
        let mut key = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, &path, 0, KEY_SET_VALUE, &mut key) != ERROR_SUCCESS {
            return false;
        }
        let ok = if enable {
            // REG_SZ wants a NUL-terminated UTF-16 string, sized in bytes.
            let wide: Vec<u16> = value.encode_utf16().chain(std::iter::once(0)).collect();
            let bytes =
                std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2);
            RegSetValueExW(key, &name, 0, REG_SZ, Some(bytes)) == ERROR_SUCCESS
        } else {
            let r = RegDeleteValueW(key, &name);
            r == ERROR_SUCCESS || r == ERROR_FILE_NOT_FOUND
        };
        let _ = RegCloseKey(key);
        ok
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
        let (x, y, w, hh) = work_area();
        let _ = SetWindowPos(h, HWND::default(), x, y, w as i32, hh as i32, SWP_NOACTIVATE | SWP_FRAMECHANGED);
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
