// Tara.scr — the ambient screensaver. Shows a calm glance board when the PC is
// idle, and gets out of the way the moment you touch the keyboard or mouse.
//
// Windows calls a screensaver with:
//   /s          show full screen
//   /p <hwnd>   draw a little preview (we skip this for now)
//   /c          configuration (we point back to the Tara app)
#![cfg_attr(windows, windows_subsystem = "windows")]

slint::include_modules!();

use std::time::{Duration, Instant};

fn main() -> Result<(), slint::PlatformError> {
    let arg = std::env::args().nth(1).unwrap_or_default().to_lowercase();
    if arg.starts_with("/s") || arg.starts_with("-s") {
        run_saver()
    } else if arg.starts_with("/p") || arg.starts_with("-p") {
        Ok(()) // preview: nothing to draw yet
    } else {
        config();
        Ok(())
    }
}

fn config() {
    #[cfg(windows)]
    unsafe {
        use windows::core::w;
        use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONINFORMATION, MB_OK};
        MessageBoxW(
            None,
            w!("Tara's ambient screensaver.\r\nIts look is set in the Tara app."),
            w!("Tara"),
            MB_OK | MB_ICONINFORMATION,
        );
    }
}

fn run_saver() -> Result<(), slint::PlatformError> {
    // Same renderer as the rest of Tara: OpenGL via femtovg.
    let selector = slint::BackendSelector::new().renderer_name("femtovg".into());
    #[cfg(windows)]
    let selector = selector.with_winit_window_attributes_hook(|attrs| {
        use slint::winit_030::winit::platform::windows::WindowAttributesExtWindows;
        use slint::winit_030::winit::window::Fullscreen;
        attrs
            .with_skip_taskbar(true)
            .with_decorations(false)
            .with_fullscreen(Some(Fullscreen::Borderless(None)))
    });
    let _ = selector.select();

    let ui = SaverWindow::new()?;
    ui.set_style(style());
    refresh(&ui);

    ui.on_dismiss(|| {
        let _ = slint::quit_event_loop();
    });
    // The window grabs the pointer as it appears, which fires one spurious move.
    // Ignore movement for the first instant; after that, any nudge ends it.
    let start = Instant::now();
    ui.on_moved(move || {
        if start.elapsed() > Duration::from_millis(700) {
            let _ = slint::quit_event_loop();
        }
    });

    let weak = ui.as_weak();
    let timer = slint::Timer::default();
    timer.start(slint::TimerMode::Repeated, Duration::from_secs(1), move || {
        if let Some(ui) = weak.upgrade() {
            refresh(&ui);
        }
    });

    ui.show()?;
    #[cfg(windows)]
    top_and_hide_cursor(&ui);

    slint::run_event_loop_until_quit()?;
    Ok(())
}

fn refresh(ui: &SaverWindow) {
    use chrono::{Datelike, Local, Timelike};
    let now = Local::now();
    let h12 = ((now.hour() + 11) % 12) + 1;
    let days = [
        "Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday",
    ];
    let months = [
        "January", "February", "March", "April", "May", "June", "July", "August",
        "September", "October", "November", "December",
    ];
    ui.set_time(format!("{}:{:02}", h12, now.minute()).into());
    ui.set_date(
        format!(
            "{}, {} {}",
            days[now.weekday().num_days_from_sunday() as usize],
            now.day(),
            months[(now.month() - 1) as usize]
        )
        .into(),
    );
    ui.set_battery(battery().into());
    let (weather, next, focus) = glance();
    ui.set_weather(weather.into());
    ui.set_next(next.into());
    ui.set_focus_today(focus.into());
}

fn battery() -> String {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
        let mut s = SYSTEM_POWER_STATUS::default();
        if GetSystemPowerStatus(&mut s).is_ok() && s.BatteryLifePercent <= 100 {
            return format!("{}%", s.BatteryLifePercent);
        }
    }
    String::new()
}

fn tara_dir() -> Option<std::path::PathBuf> {
    std::env::var_os("APPDATA")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config"))
        })
        .map(|b| b.join("Tara"))
}

// Optional extras the Tara app can leave in %APPDATA%\Tara\glance.json.
// If the file is missing, the board simply shows time, date and battery.
fn glance() -> (String, String, String) {
    (|| {
        let txt = std::fs::read_to_string(tara_dir()?.join("glance.json")).ok()?;
        let v: serde_json::Value = serde_json::from_str(&txt).ok()?;
        let g = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
        Some((g("weather"), g("next"), g("focus")))
    })()
    .unwrap_or_default()
}

fn style() -> i32 {
    (|| {
        let txt = std::fs::read_to_string(tara_dir()?.join("config.json")).ok()?;
        let v: serde_json::Value = serde_json::from_str(&txt).ok()?;
        v.get("saver_style").and_then(|x| x.as_i64()).map(|n| n as i32)
    })()
    .unwrap_or(2) // Ember field
}

#[cfg(windows)]
fn top_and_hide_cursor(ui: &SaverWindow) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::ffi::c_void;
    use windows::Win32::Foundation::{BOOL, HWND};
    use windows::Win32::UI::WindowsAndMessaging::{
        SetForegroundWindow, SetWindowPos, ShowCursor, HWND_TOPMOST, SWP_NOMOVE, SWP_NOSIZE,
        SWP_SHOWWINDOW,
    };
    let wh = ui.window().window_handle();
    let raw = match wh.window_handle().map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Win32(w)) => w.hwnd.get(),
        _ => return,
    };
    let h = HWND(raw as *mut c_void);
    unsafe {
        let _ = SetWindowPos(h, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW);
        let _ = SetForegroundWindow(h);
        for _ in 0..8 {
            if ShowCursor(BOOL::from(false)) < 0 {
                break;
            }
        }
    }
}
