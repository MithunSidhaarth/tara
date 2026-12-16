//! Windows implementation: app list, icons, launching, desktop pinning, window shape, hotkey.
//!
//! Apps come from the same virtual folder the Start menu uses (shell:AppsFolder),
//! which covers classic programs and Store/MSIX apps in one pass.

use super::{is_junk, Activity, IconPixels, RawApp};
use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::{c_void, CStr};

use windows::core::{w, Interface, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, BOOL, ERROR_ALREADY_EXISTS, ERROR_MORE_DATA, ERROR_SUCCESS, HANDLE, HWND, LPARAM, LRESULT,
    POINT, RECT, SIZE, WPARAM,
};
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::System::Threading::{
    CreateMutexW, GetCurrentProcessId, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Shell::{
    SHQueryUserNotificationState, QUNS_ACCEPTS_NOTIFICATIONS, QUNS_BUSY, QUNS_NOT_PRESENT, QUNS_PRESENTATION_MODE,
    QUNS_RUNNING_D3D_FULL_SCREEN,
};
use windows::Win32::System::Registry::{RegCloseKey, RegEnumValueW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, KEY_READ};
use windows::Win32::Graphics::Gdi::{
    DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    DIB_RGB_COLORS, HBITMAP, HGDIOBJ,
};
use windows::Win32::System::Com::{
    CoInitializeEx, CoTaskMemFree, IBindCtx, COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::HiDpi::{
    GetDpiForSystem, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetLastInputInfo, RegisterHotKey, ReleaseCapture, LASTINPUTINFO, MOD_ALT, MOD_NOREPEAT, MOD_SHIFT, VK_SPACE,
};
use windows::Win32::UI::Shell::{
    BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, IShellItemImageFactory,
    SHGetKnownFolderItem, ShellExecuteW, KF_FLAG_DEFAULT, SIGDN_NORMALDISPLAY,
    SIGDN_PARENTRELATIVEPARSING, SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, DefWindowProcW, EnumChildWindows, FindWindowExW, FindWindowW, GetClassNameW, GetCursorPos, GetForegroundWindow,
    GetMessageW, GetSystemMetrics, GetWindow, GetWindowLongPtrW, GetWindowThreadProcessId, IsWindowVisible, PostMessageW,
    SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, SystemParametersInfoW, GWLP_WNDPROC, GWL_EXSTYLE, GWL_STYLE,
    GW_HWNDPREV, HTCAPTION, HWND_BOTTOM, HWND_NOTOPMOST, HWND_TOP, HWND_TOPMOST, MSG, SM_CXSCREEN, SM_CYSCREEN,
    SPI_GETWORKAREA, STYLESTRUCT, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW,
    SW_SHOWNORMAL, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, WINDOWPOS, WM_EXITSIZEMOVE, WM_HOTKEY, WM_LBUTTONUP,
    WM_NCACTIVATE, WM_NCCALCSIZE, WM_NCDESTROY, WM_NCLBUTTONDOWN, WM_NCPAINT, WM_STYLECHANGING, WM_WINDOWPOSCHANGING,
    WNDPROC, WS_BORDER, WS_CAPTION, WS_DLGFRAME, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_WINDOWEDGE,
    WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU, WS_THICKFRAME,
};

/// Asked for large and scaled down once in `icons.rs`, so icons stay crisp.
const ICON_PX: i32 = 256;

/// Call once, before any window exists, so sizes are in real pixels.
pub fn init_process() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

fn screen_size() -> (u32, u32) {
    unsafe {
        (
            GetSystemMetrics(SM_CXSCREEN).max(800) as u32,
            GetSystemMetrics(SM_CYSCREEN).max(600) as u32,
        )
    }
}

/// False if another Tara is already running (say, one from startup).
pub fn single_instance() -> bool {
    unsafe {
        match CreateMutexW(None, false, w!("Local\\TaraDesktopWidgets")) {
            Ok(_) => GetLastError() != ERROR_ALREADY_EXISTS,
            Err(_) => true,
        }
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

fn hwnd(raw: isize) -> HWND {
    HWND(raw as *mut c_void)
}

/// What Tara knows about each of its native windows.
#[derive(Clone, Copy)]
struct Win {
    /// the window procedure that was there before ours
    prev: isize,
    /// a widget: stays right above the desktop, under every app
    pinned: bool,
    /// temporarily on top, because "Show desktop" put the desktop over everything
    raised: bool,
    dragging: bool,
}

thread_local! {
    // Only ever touched from the UI thread. Borrows are kept short, because
    // SetWindowPos and friends call straight back into `window_proc`.
    static WINS: RefCell<HashMap<isize, Win>> = RefCell::new(HashMap::new());
}

fn info(raw: isize) -> Option<Win> {
    WINS.with(|m| m.borrow().get(&raw).copied())
}

fn update(raw: isize, f: impl FnOnce(&mut Win)) {
    WINS.with(|m| {
        if let Some(w) = m.borrow_mut().get_mut(&raw) {
            f(w)
        }
    });
}

pub fn system_scale() -> f32 {
    let dpi = unsafe { GetDpiForSystem() };
    if dpi == 0 { 1.0 } else { dpi as f32 / 96.0 }
}

/// No title bar and no frame at all. winit keeps a title bar on borderless windows and
/// merely hides it, and Windows will paint that title bar over the window when it likes.
fn frameless(style: u32) -> u32 {
    let strip = WS_CAPTION.0 | WS_THICKFRAME.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0 | WS_MAXIMIZEBOX.0 | WS_BORDER.0 | WS_DLGFRAME.0;
    (style & !strip) | WS_POPUP.0
}

/// Off the taskbar and out of Alt-Tab, with no raised edge.
fn frameless_ex(style: u32) -> u32 {
    (style | WS_EX_TOOLWINDOW.0) & !(WS_EX_APPWINDOW.0 | WS_EX_WINDOWEDGE.0)
}

unsafe extern "system" fn window_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let raw = h.0 as isize;
    let Some(win) = info(raw) else { return DefWindowProcW(h, msg, wp, lp) };
    let prev: WNDPROC = std::mem::transmute(win.prev);
    match msg {
        // the whole window is ours to draw
        WM_NCCALCSIZE if wp.0 != 0 => return LRESULT(0),
        // 0xAE and 0xAF are the undocumented "draw the themed caption / frame" messages
        WM_NCPAINT | 0x00AE | 0x00AF => return LRESULT(0),
        // -1: handle the activation, but don't repaint a title bar for it
        WM_NCACTIVATE => return CallWindowProcW(prev, h, msg, wp, LPARAM(-1)),
        WM_STYLECHANGING => {
            let out = CallWindowProcW(prev, h, msg, wp, lp);
            let change = &mut *(lp.0 as *mut STYLESTRUCT);
            if wp.0 as i32 == GWL_STYLE.0 {
                change.styleNew = frameless(change.styleNew);
            } else if wp.0 as i32 == GWL_EXSTYLE.0 {
                change.styleNew = frameless_ex(change.styleNew);
            }
            return out;
        }
        WM_WINDOWPOSCHANGING if win.pinned && !win.raised => {
            // clicking a widget must not lift it over the apps you have open
            let pos = &mut *(lp.0 as *mut WINDOWPOS);
            if (pos.flags.0 & SWP_NOZORDER.0) == 0 {
                match pin_target(h) {
                    Some(after) => pos.hwndInsertAfter = after,
                    None => pos.flags.0 |= SWP_NOZORDER.0,
                }
            }
        }
        WM_EXITSIZEMOVE if win.dragging => {
            update(raw, |w| w.dragging = false);
            let out = CallWindowProcW(prev, h, msg, wp, lp);
            // the system's move loop swallowed the mouse-up; the UI still needs it
            let _ = PostMessageW(h, WM_LBUTTONUP, WPARAM(0), LPARAM(0));
            return out;
        }
        WM_NCDESTROY => {
            WINS.with(|m| m.borrow_mut().remove(&raw));
        }
        _ => {}
    }
    CallWindowProcW(prev, h, msg, wp, lp)
}

/// Takes charge of one of Tara's windows. Safe to call again for a window already done.
pub fn adopt(raw: isize, pinned: bool) {
    if raw == 0 || info(raw).is_some() {
        return;
    }
    let h = hwnd(raw);
    unsafe {
        let prev = GetWindowLongPtrW(h, GWLP_WNDPROC);
        if prev == 0 {
            return;
        }
        WINS.with(|m| m.borrow_mut().insert(raw, Win { prev, pinned, raised: false, dragging: false }));
        SetWindowLongPtrW(h, GWLP_WNDPROC, window_proc as *const () as usize as isize);
        let style = GetWindowLongPtrW(h, GWL_STYLE);
        SetWindowLongPtrW(h, GWL_STYLE, frameless(style as u32) as isize);
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
        SetWindowLongPtrW(h, GWL_EXSTYLE, frameless_ex(ex as u32) as isize);
        let _ = SetWindowPos(h, HWND::default(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
        if pinned {
            pin(h);
        }
    }
}

fn class_of(h: HWND) -> String {
    let mut buf = [0u16; 64];
    let n = unsafe { GetClassNameW(h, &mut buf) }.max(0) as usize;
    String::from_utf16_lossy(&buf[..n])
}

fn is_ours(h: HWND) -> bool {
    let mut pid = 0u32;
    unsafe {
        GetWindowThreadProcessId(h, Some(&mut pid));
        pid == GetCurrentProcessId()
    }
}

unsafe fn has_icons(h: HWND) -> bool {
    FindWindowExW(h, HWND::default(), w!("SHELLDLL_DefView"), PCWSTR::null()).is_ok_and(|v| !v.is_invalid())
}

/// The window that draws the desktop icons: Progman, or one of its WorkerW siblings.
unsafe fn desktop_window() -> Option<HWND> {
    let progman = FindWindowW(w!("Progman"), PCWSTR::null()).ok().filter(|h| !h.is_invalid());
    if let Some(p) = progman {
        if has_icons(p) {
            return Some(p);
        }
    }
    let mut at = HWND::default();
    for _ in 0..512 {
        match FindWindowExW(HWND::default(), at, w!("WorkerW"), PCWSTR::null()) {
            Ok(next) if !next.is_invalid() => {
                if has_icons(next) {
                    return Some(next);
                }
                at = next;
            }
            _ => break,
        }
    }
    progman
}

/// Where `h` belongs in the stack: directly above the desktop. None if it is already there.
unsafe fn pin_target(h: HWND) -> Option<HWND> {
    let Some(desk) = desktop_window() else { return Some(HWND_BOTTOM) };
    let mut above = GetWindow(desk, GW_HWNDPREV).unwrap_or_default();
    for _ in 0..4096 {
        if above.is_invalid() || !is_ours(above) {
            break;
        }
        if above == h {
            return None;
        }
        above = GetWindow(above, GW_HWNDPREV).unwrap_or_default();
    }
    if above.is_invalid() || GetWindowLongPtrW(above, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0 {
        return Some(HWND_TOP);
    }
    Some(above)
}

unsafe fn pin(h: HWND) {
    if let Some(after) = pin_target(h) {
        let _ = SetWindowPos(h, after, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

unsafe fn is_above(upper: HWND, lower: HWND) -> bool {
    let mut at = GetWindow(lower, GW_HWNDPREV).unwrap_or_default();
    for _ in 0..4096 {
        if at.is_invalid() {
            return false;
        }
        if at == upper {
            return true;
        }
        at = GetWindow(at, GW_HWNDPREV).unwrap_or_default();
    }
    false
}

/// "Show desktop" (Win+D) lifts the desktop over every window. Widgets belong on the
/// desktop, so they come up with it, and go back down when an app takes over again.
pub fn keep_on_desktop() {
    diag();
    let widgets: Vec<(isize, Win)> =
        WINS.with(|m| m.borrow().iter().filter(|(_, w)| w.pinned).map(|(k, w)| (*k, *w)).collect());
    if widgets.is_empty() {
        return;
    }
    unsafe {
        let Some(desk) = desktop_window() else { return };
        let front = GetForegroundWindow();
        // No app has the focus: it's the desktop, the taskbar, or one of our own windows.
        // (After using the search bar, it is the search bar that still has it.)
        let no_app = front.is_invalid()
            || front == desk
            || is_ours(front)
            || matches!(class_of(front).as_str(), "WorkerW" | "Progman" | "Shell_TrayWnd");
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        let others = widgets.clone();
        for (raw, win) in widgets {
            let h = hwnd(raw);
            if !IsWindowVisible(h).as_bool() {
                continue;
            }
            if win.raised {
                if !no_app {
                    let _ = SetWindowPos(h, HWND_NOTOPMOST, 0, 0, 0, 0, flags);
                    update(raw, |w| w.raised = false);
                    pin(h);
                } else if GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 == 0 {
                    try_raise(h, &others);
                }
            } else if is_above(desk, h) {
                if no_app {
                    update(raw, |w| w.raised = true);
                    let _ = SetWindowPos(h, HWND_TOPMOST, 0, 0, 0, 0, flags);
                } else {
                    pin(h);
                }
            }
        }
    }
}

fn diag() {
    let Ok(path) = std::env::var("TARA_DEBUG") else { return };
    thread_local! { static LAST: RefCell<String> = RefCell::new(String::new()); }
    unsafe {
        let desk = desktop_window().unwrap_or_default();
        let front = GetForegroundWindow();
        let mut line = format!("front={}:{:?} desk={}:{:?} |", class_of(front), front.0, class_of(desk), desk.0);
        let mut all: Vec<(isize, Win)> = WINS.with(|m| m.borrow().iter().map(|(k, w)| (*k, *w)).collect());
        all.sort_by_key(|x| x.0);
        for (raw, win) in all {
            let h = hwnd(raw);
            let mut buf = [0u16; 64];
            let n = windows::Win32::UI::WindowsAndMessaging::GetWindowTextW(h, &mut buf).max(0) as usize;
            line += &format!(
                " [{} {:x} vis={} pin={} raised={} top={} under_desk={}]",
                String::from_utf16_lossy(&buf[..n]),
                raw,
                IsWindowVisible(h).as_bool() as u8,
                win.pinned as u8,
                win.raised as u8,
                (GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0) as u8,
                is_above(desk, h) as u8
            );
        }
        if LAST.with(|l| *l.borrow() != line) {
            LAST.with(|l| *l.borrow_mut() = line.clone());
            use std::io::Write;
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
                let _ = writeln!(f, "{} {}", GetTickCount(), line);
            }
        }
    }
}

fn note(line: &str) {
    let Ok(path) = std::env::var("TARA_DEBUG") else { return };
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(f, "{} {}", unsafe { GetTickCount() }, line);
    }
}

unsafe fn try_raise(h: HWND, others: &[(isize, Win)]) {
    use windows::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE, SW_SHOWNA};
    static TRIES: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = TRIES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
    let top = |h: HWND| GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0;
    let r = SetWindowPos(h, HWND_TOPMOST, 0, 0, 0, 0, flags);
    let mut log = format!("try{} {:?} A ok={:?} top={}", n, h.0, r.is_ok(), top(h));
    if !top(h) {
        if let Some((o, _)) = others.iter().find(|(o, _)| *o != h.0 as isize && top(hwnd(*o))) {
            let r = SetWindowPos(h, hwnd(*o), 0, 0, 0, 0, flags);
            log += &format!(" | B after {:x} ok={:?} top={}", o, r.is_ok(), top(h));
        }
    }
    if !top(h) {
        let _ = SetWindowPos(h, HWND_NOTOPMOST, 0, 0, 0, 0, flags);
        let r = SetWindowPos(h, HWND_TOPMOST, 0, 0, 0, 0, flags);
        log += &format!(" | D ok={:?} top={}", r.is_ok(), top(h));
    }
    if !top(h) {
        let _ = ShowWindow(h, SW_HIDE);
        let _ = ShowWindow(h, SW_SHOWNA);
        let r = SetWindowPos(h, HWND_TOPMOST, 0, 0, 0, 0, flags);
        log += &format!(" | C ok={:?} top={}", r.is_ok(), top(h));
    }
    if n < 40 {
        note(&log);
    }
}

/// Hands the drag to Windows, exactly as if the user had grabbed a title bar.
pub fn start_drag(raw: isize) -> bool {
    if info(raw).is_none() {
        return false;
    }
    update(raw, |w| w.dragging = true);
    unsafe {
        let _ = ReleaseCapture();
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let at = (((p.y as u32 & 0xffff) << 16) | (p.x as u32 & 0xffff)) as i32 as isize;
        let ok = PostMessageW(hwnd(raw), WM_NCLBUTTONDOWN, WPARAM(HTCAPTION as usize), LPARAM(at)).is_ok();
        if !ok {
            update(raw, |w| w.dragging = false);
        }
        ok
    }
}

/// Lets frames go out as soon as they are drawn. Windows' compositor does the syncing.
pub fn disable_vsync(get_proc_address: &dyn Fn(&CStr) -> *const c_void) {
    let p = get_proc_address(c"wglSwapIntervalEXT");
    if matches!(p as isize, -1..=3) {
        return;
    }
    unsafe {
        let set: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(p);
        set(0);
    }
}

// ---------------- screen time ----------------

/// No keyboard or mouse for this long, with nothing full-screen, means the user stepped away.
const AWAY_AFTER_MS: u32 = 3 * 60 * 1000;

pub fn activity() -> Activity {
    unsafe {
        let shell = SHQueryUserNotificationState().unwrap_or(QUNS_ACCEPTS_NOTIFICATIONS);
        if shell == QUNS_NOT_PRESENT {
            return Activity::Away; // locked, or the screensaver is on
        }
        // a film or a lecture in full screen counts, even with no input
        let full_screen = shell == QUNS_BUSY || shell == QUNS_RUNNING_D3D_FULL_SCREEN || shell == QUNS_PRESENTATION_MODE;
        let mut last = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        if !full_screen && GetLastInputInfo(&mut last).as_bool() && GetTickCount().wrapping_sub(last.dwTime) > AWAY_AFTER_MS {
            return Activity::Away;
        }
        let front = GetForegroundWindow();
        if front.is_invalid() || is_ours(front) || matches!(class_of(front).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd") {
            return Activity::Active(None);
        }
        let Some(mut path) = exe_of(front) else { return Activity::Active(None) };
        if file_name(&path) == "applicationframehost.exe" {
            // Store apps live inside a shared frame; the app itself owns a window inside it
            match hosted_exe(front) {
                Some(inner) => path = inner,
                None => return Activity::Active(None),
            }
        }
        match file_name(&path).as_str() {
            "lockapp.exe" | "logonui.exe" => Activity::Away,
            "searchhost.exe" | "searchapp.exe" | "shellexperiencehost.exe" | "startmenuexperiencehost.exe" | "textinputhost.exe" => {
                Activity::Active(None)
            }
            "explorer.exe" => Activity::Active(Some("File Explorer".into())),
            _ => Activity::Active(Some(app_name(&path))),
        }
    }
}

fn file_name(path: &str) -> String {
    path.rsplit('\\').next().unwrap_or(path).to_lowercase()
}

unsafe fn exe_of(h: HWND) -> Option<String> {
    let mut pid = 0u32;
    GetWindowThreadProcessId(h, Some(&mut pid));
    if pid == 0 {
        return None;
    }
    let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    let found = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len);
    let _ = CloseHandle(process);
    found.ok()?;
    Some(String::from_utf16_lossy(&buf[..len as usize]))
}

unsafe fn hosted_exe(frame: HWND) -> Option<String> {
    unsafe extern "system" fn look(child: HWND, out: LPARAM) -> BOOL {
        let out = &mut *(out.0 as *mut Option<String>);
        if let Some(path) = exe_of(child) {
            if file_name(&path) != "applicationframehost.exe" {
                *out = Some(path);
                return false.into();
            }
        }
        true.into()
    }
    let mut out: Option<String> = None;
    let _ = EnumChildWindows(frame, Some(look), LPARAM(&mut out as *mut Option<String> as isize));
    out
}

/// What the program calls itself ("Google Chrome"), or its file name if it doesn't say.
fn app_name(path: &str) -> String {
    thread_local! {
        static NAMES: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new());
    }
    if let Some(name) = NAMES.with(|m| m.borrow().get(path).cloned()) {
        return name;
    }
    let name = unsafe { file_description(path) }.unwrap_or_else(|| {
        let file = path.rsplit('\\').next().unwrap_or(path);
        file.strip_suffix(".exe").unwrap_or(file).to_string()
    });
    NAMES.with(|m| m.borrow_mut().insert(path.to_string(), name.clone()));
    name
}

unsafe fn file_description(path: &str) -> Option<String> {
    let file = HSTRING::from(path);
    let size = GetFileVersionInfoSizeW(&file, None);
    if size == 0 {
        return None;
    }
    let mut data = vec![0u16; size as usize / 2 + 1];
    GetFileVersionInfoW(&file, 0, size, data.as_mut_ptr().cast()).ok()?;
    let block = data.as_ptr() as *const c_void;
    let mut p: *mut c_void = std::ptr::null_mut();
    let mut len = 0u32;
    let mut langs: Vec<(u16, u16)> = Vec::new();
    if VerQueryValueW(block, w!("\\VarFileInfo\\Translation"), &mut p, &mut len).as_bool() && !p.is_null() {
        let words = std::slice::from_raw_parts(p as *const u16, len as usize / 2);
        langs = words.chunks_exact(2).map(|c| (c[0], c[1])).collect();
    }
    langs.extend([(0x0409, 0x04b0), (0x0409, 0x04e4), (0x0000, 0x04b0)]);
    for (lang, page) in langs {
        let key = HSTRING::from(format!("\\StringFileInfo\\{lang:04x}{page:04x}\\FileDescription"));
        len = 0;
        if VerQueryValueW(block, &key, &mut p, &mut len).as_bool() && !p.is_null() && len > 0 {
            let text = String::from_utf16_lossy(std::slice::from_raw_parts(p as *const u16, len as usize));
            let text = text.trim_end_matches('\0').trim();
            if !text.is_empty() {
                return Some(text.to_string());
            }
        }
    }
    None
}

pub fn is_foreground(raw: isize) -> bool {
    raw != 0 && unsafe { GetForegroundWindow() } == hwnd(raw)
}

pub fn bring_front(raw: isize) {
    let h = hwnd(raw);
    // while "Show desktop" has the widgets on top, the drawer has to stay on top of them
    let raised = WINS.with(|m| m.borrow().values().any(|w| w.raised));
    unsafe {
        let _ = SetWindowPos(h, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW);
        if !raised {
            let _ = SetWindowPos(h, HWND_NOTOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW);
        }
        let _ = SetForegroundWindow(h);
    }
}

/// Alt+Space anywhere calls `on_press` (from a background thread). If another app owns
/// that, Alt+Shift+Space is tried. `on_ready` is told which one stuck.
pub fn spawn_hotkey<F, G>(on_press: F, on_ready: G)
where
    F: Fn() + Send + 'static,
    G: FnOnce(&'static str) + Send + 'static,
{
    std::thread::spawn(move || unsafe {
        let key = VK_SPACE.0 as u32;
        let label = if RegisterHotKey(HWND::default(), 1, MOD_ALT | MOD_NOREPEAT, key).is_ok() {
            "alt space"
        } else if RegisterHotKey(HWND::default(), 1, MOD_ALT | MOD_SHIFT | MOD_NOREPEAT, key).is_ok() {
            "alt shift space"
        } else {
            "click"
        };
        on_ready(label);
        if label == "click" {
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
