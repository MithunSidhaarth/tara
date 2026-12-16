// Tara: glass widgets for the Windows desktop, plus an app drawer.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod categorize;
mod config;
mod icons;
mod layout;
mod platform;
mod search;

use config::Config;
use layout::Rect;
use slint::{ComponentHandle, Image, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::time::{Duration, Instant};

slint::include_modules!();

/// One app as Tara keeps it.
struct App {
    name: String,
    id: String,
    auto_cat: usize,
    tint: [u8; 3],
    image: Image,
    full: bool,
    tags: String,
    /// launches Windows has recorded for it (UserAssist)
    os_uses: u32,
}

struct State {
    apps: Vec<App>,
    cfg: Config,
    scanned: bool,
    /// "foryou", "all", "fav", "g:<group>", "customize" or "settings"
    tab: String,
    area: (i32, i32, u32, u32),
    opened_at: Instant,
    /// months away from the current one that the calendar is showing
    cal_offset: i32,
    /// kept alive so rows can be updated in place while the list is on screen
    groups: Rc<VecModel<GroupRow>>,
}

type Shared = Rc<RefCell<State>>;

static HWND: AtomicIsize = AtomicIsize::new(0);

thread_local! {
    /// the window shape last handed to Windows, so it is only set when it changes
    static REGION: RefCell<Option<Option<Vec<(i32, i32, i32, i32, i32)>>>> = const { RefCell::new(None) };
    /// until this moment a widget may still be gliding, so the window stays whole
    static HOLD: std::cell::Cell<Option<Instant>> = const { std::cell::Cell::new(None) };
}

/// Leaves the window unclipped while widgets animate to new spots, then clips it again.
fn settle_region(ui: &AppWindow) {
    HOLD.with(|h| h.set(Some(Instant::now() + Duration::from_millis(450))));
    apply_region(ui);
    let weak = ui.as_weak();
    slint::Timer::single_shot(Duration::from_millis(470), move || {
        if let Some(ui) = weak.upgrade() {
            apply_region(&ui);
        }
    });
}

struct ScannedApp {
    name: String,
    id: String,
    tint: [u8; 3],
    full: bool,
    icon: Option<SharedPixelBuffer<Rgba8Pixel>>,
}

fn main() -> Result<(), slint::PlatformError> {
    platform::init_process();
    if !platform::single_instance() {
        return Ok(()); // Tara is already on the desktop
    }
    let cfg = Config::load();

    // OpenGL: the renderer that gives per-pixel transparency on Windows.
    let _ = slint::BackendSelector::new().renderer_name("femtovg".into()).select();

    let ui = AppWindow::new()?;
    let area = platform::work_area();
    apply_prefs(&ui, &cfg);
    ui.set_name_text(cfg.prompt_name.clone().into());
    ui.set_note_text(cfg.note.clone().into());
    ui.window().set_position(slint::PhysicalPosition::new(area.0, area.1));
    ui.window().set_size(slint::PhysicalSize::new(area.2, area.3));
    if cfg.welcome && cfg.motion != 2 {
        ui.set_intro(1);
    }

    let groups: Rc<VecModel<GroupRow>> = Rc::new(VecModel::default());
    ui.set_cz_groups(ModelRc::from(groups.clone()));
    let state: Shared = Rc::new(RefCell::new(State {
        apps: Vec::new(),
        cfg,
        scanned: false,
        tab: "all".into(),
        area,
        opened_at: Instant::now(),
        cal_offset: 0,
        groups,
    }));

    // App list, icons and Windows' own usage history, off the UI thread.
    {
        let weak = ui.as_weak();
        let state = state.clone();
        let (tx, rx) = std::sync::mpsc::channel::<(Vec<ScannedApp>, HashMap<String, u32>)>();
        std::thread::spawn(move || {
            let uses = platform::usage_counts();
            let found = platform::scan_apps()
                .into_iter()
                .map(|r| match r.icon.as_ref().and_then(icons::prepare) {
                    Some(p) => ScannedApp {
                        tint: p.tint,
                        full: p.full,
                        icon: Some(SharedPixelBuffer::clone_from_slice(&p.rgba_premul, p.w, p.h)),
                        name: r.name,
                        id: r.id,
                    },
                    None => ScannedApp { tint: icons::tint_from_name(&r.name), full: false, icon: None, name: r.name, id: r.id },
                })
                .collect();
            let _ = tx.send((found, uses));
        });
        poll(Duration::from_millis(60), move || {
            let Ok((found, uses)) = rx.try_recv() else { return false };
            if let Some(ui) = weak.upgrade() {
                ingest(&ui, &state, found, uses);
            }
            true
        });
    }

    update_clock(&ui);
    update_calendar(&ui, 0);
    refresh(&ui, &state);
    wire_callbacks(&ui, &state);
    apply_widget_switches(&ui, &state);

    {
        let weak = ui.as_weak();
        let t = slint::Timer::default();
        let state = state.clone();
        t.start(slint::TimerMode::Repeated, Duration::from_millis(500), move || {
            if let Some(ui) = weak.upgrade() {
                housekeeping(&ui, &state);
            }
        });
        std::mem::forget(t);
    }

    // The native window appears a moment after show(); pin and shape it as soon as it does.
    {
        let weak = ui.as_weak();
        let state = state.clone();
        poll(Duration::from_millis(50), move || {
            let Some(ui) = weak.upgrade() else { return true };
            if !cfg!(windows) {
                place_widgets(&ui, &state);
                return true;
            }
            let h = native_handle(&ui);
            if h == 0 {
                return false;
            }
            HWND.store(h, Ordering::SeqCst);
            platform::configure_window(h);
            place_widgets(&ui, &state);
            true
        });
    }
    // Alt+F4 puts the drawer away. Quitting is in Settings, so Tara can't end up running invisibly.
    {
        let weak = ui.as_weak();
        ui.window().on_close_requested(move || {
            if let Some(ui) = weak.upgrade() {
                close_drawer(&ui);
            }
            slint::CloseRequestResponse::KeepWindowShown
        });
    }
    {
        let weak = ui.as_weak();
        let weak2 = ui.as_weak();
        platform::spawn_hotkey(
            move || {
                let _ = weak.upgrade_in_event_loop(|ui| ui.invoke_open_drawer("toggle".into()));
            },
            move |label| {
                let _ = weak2.upgrade_in_event_loop(move |ui| ui.set_hotkey_text(label.into()));
            },
        );
    }

    place_widgets(&ui, &state);
    ui.show()?;
    slint::run_event_loop_until_quit()
}

/// Calls `f` every `every` until it returns true.
fn poll<F: FnMut() -> bool + 'static>(every: Duration, mut f: F) {
    let timer = Rc::new(slint::Timer::default());
    let t2 = timer.clone();
    timer.start(slint::TimerMode::Repeated, every, move || {
        if f() {
            t2.stop();
        }
    });
    std::mem::forget(timer);
}

fn native_handle(ui: &AppWindow) -> isize {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let wh = ui.window().window_handle();
    match wh.window_handle().map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Win32(w)) => w.hwnd.get(),
        _ => 0,
    }
}

/// Twice a second: the clock, taskbar or resolution changes, and closing the drawer
/// when the user clicks into another app.
fn housekeeping(ui: &AppWindow, state: &Shared) {
    let day = ui.get_date_text();
    update_clock(ui);
    if ui.get_date_text() != day {
        update_calendar(ui, state.borrow().cal_offset);
    }
    let area = platform::work_area();
    if state.borrow().area != area {
        state.borrow_mut().area = area;
        ui.window().set_position(slint::PhysicalPosition::new(area.0, area.1));
        ui.window().set_size(slint::PhysicalSize::new(area.2, area.3));
        REGION.with(|r| *r.borrow_mut() = None);
        let (weak, state) = (ui.as_weak(), state.clone());
        slint::Timer::single_shot(Duration::from_millis(120), move || {
            if let Some(ui) = weak.upgrade() {
                place_widgets(&ui, &state);
            }
        });
    }
    let h = HWND.load(Ordering::SeqCst);
    let settled = state.borrow().opened_at.elapsed() > Duration::from_millis(900);
    if !platform::is_foreground(h) {
        if ui.get_drawer_open() && settled {
            close_drawer(ui);
        } else if ui.get_menu_open() && !ui.get_drawer_open() {
            ui.set_menu_open(false);
        }
    }
    apply_region(ui);
}

fn update_clock(ui: &AppWindow) {
    use chrono::{Local, Timelike};
    let now = Local::now();
    let t = ui.global::<T>();
    let (time, ampm) = if t.get_clock_12h() {
        let (pm, h) = now.hour12();
        (format!("{h}:{:02}", now.minute()), if pm { "  ·  pm" } else { "  ·  am" })
    } else {
        (now.format("%H:%M").to_string(), "")
    };
    let sec = if t.get_clock_seconds() { format!("{:02}", now.second()) } else { String::new() };
    if ui.get_sec_text() != sec.as_str() {
        ui.set_sec_text(sec.into());
    }
    if ui.get_time_text() == time.as_str() && ui.get_ampm_text() == ampm && !ui.get_day_text().is_empty() {
        return; // nothing else to redraw until the minute changes
    }
    ui.set_time_text(time.into());
    ui.set_ampm_text(ampm.into());
    ui.set_day_text(now.format("%A").to_string().to_lowercase().into());
    ui.set_date_text(now.format("%d %b").to_string().to_lowercase().into());
    ui.set_day_frac((now.hour() * 60 + now.minute()) as f32 / 1440.0);
}

/// The 42 cells (six weeks, Monday first) of the month `offset` months from `today`.
fn month_grid(today: chrono::NaiveDate, offset: i32) -> (chrono::NaiveDate, Vec<CalDay>) {
    use chrono::{Datelike, Duration as Days, NaiveDate};
    let months = today.year() * 12 + today.month0() as i32 + offset;
    let first = NaiveDate::from_ymd_opt(months.div_euclid(12), months.rem_euclid(12) as u32 + 1, 1).unwrap_or(today);
    let start = first - Days::days(first.weekday().num_days_from_monday() as i64);
    let cells = (0..42)
        .map(|i| {
            let d = start + Days::days(i);
            let dim = d.month() != first.month();
            CalDay { text: d.day().to_string().into(), today: d == today && !dim, dim }
        })
        .collect();
    (first, cells)
}

fn update_calendar(ui: &AppWindow, offset: i32) {
    let (first, cells) = month_grid(chrono::Local::now().date_naive(), offset);
    ui.set_cal_title(first.format("%B").to_string().to_lowercase().into());
    ui.set_cal_year(first.format("%Y").to_string().into());
    ui.set_cal_days(model(cells));
}

// ---------------- the user's look ----------------

fn parse_hex(s: &str) -> Option<slint::Color> {
    let v = u32::from_str_radix(s.strip_prefix('#')?, 16).ok()?;
    (s.len() == 7).then(|| slint::Color::from_rgb_u8((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

fn prompt_of(name: &str) -> SharedString {
    let name = name.trim();
    format!("{}@os ~ %", if name.is_empty() { "tara" } else { name }).into()
}

fn apply_prefs(ui: &AppWindow, cfg: &Config) {
    let t = ui.global::<T>();
    t.set_accent(parse_hex(&cfg.accent).unwrap_or(slint::Color::from_rgb_u8(0xff, 0x35, 0x24)));
    t.set_glass(cfg.glass.clamp(0.3, 1.0));
    t.set_corners(cfg.corners.clamp(0.0, 32.0));
    t.set_glow(cfg.glow);
    t.set_locked(cfg.locked);
    t.set_icon_style(cfg.icon_style);
    t.set_motion(cfg.motion);
    t.set_clock_style(cfg.clock_style.clamp(0, 2));
    t.set_clock_12h(cfg.clock_12h);
    t.set_clock_seconds(cfg.clock_seconds);
    t.set_fav_cols(cfg.fav_cols.clamp(3, 5));
    t.set_used_rows(cfg.used_rows.clamp(3, 8));
    t.set_icon_size(cfg.icon_size.clamp(0, 2));
    t.set_prompt(prompt_of(&cfg.prompt_name));
}

/// Copies what Settings changed back into the config.
fn read_prefs(ui: &AppWindow, cfg: &mut Config) {
    let t = ui.global::<T>();
    let c = t.get_accent();
    cfg.accent = format!("#{:02x}{:02x}{:02x}", c.red(), c.green(), c.blue());
    cfg.glass = t.get_glass();
    cfg.corners = t.get_corners();
    cfg.glow = t.get_glow();
    cfg.locked = t.get_locked();
    cfg.clock_style = t.get_clock_style();
    cfg.clock_12h = t.get_clock_12h();
    cfg.clock_seconds = t.get_clock_seconds();
    cfg.fav_cols = t.get_fav_cols();
    cfg.used_rows = t.get_used_rows();
    cfg.icon_size = t.get_icon_size();
}

thread_local! {
    static SAVE_LATER: slint::Timer = slint::Timer::default();
}

/// For things that change on every keystroke: write once the typing pauses.
fn save_soon(state: &Shared) {
    let state = state.clone();
    SAVE_LATER.with(|t| {
        t.start(slint::TimerMode::SingleShot, Duration::from_millis(500), move || state.borrow().cfg.save())
    });
}

// ---------------- widgets on the desktop ----------------

/// In the order they claim their spot.
const WIDGETS: [&str; 6] = ["find", "clock", "favs", "used", "cal", "note"];

fn visible(cfg: &Config, id: &str) -> bool {
    id == "find" || !cfg.widgets_off.iter().any(|w| w == id)
}

fn screen(ui: &AppWindow) -> (f32, f32) {
    let s = ui.window().scale_factor().max(0.5);
    let size = ui.window().size();
    (size.width as f32 / s, size.height as f32 / s)
}

fn rect_of(ui: &AppWindow, id: &str) -> Rect {
    match id {
        "clock" => Rect { x: ui.get_clock_x(), y: ui.get_clock_y(), w: ui.get_clock_w(), h: ui.get_clock_h() },
        "favs" => Rect { x: ui.get_favs_x(), y: ui.get_favs_y(), w: ui.get_favs_w(), h: ui.get_favs_h() },
        "used" => Rect { x: ui.get_used_x(), y: ui.get_used_y(), w: ui.get_used_w(), h: ui.get_used_h() },
        "cal" => Rect { x: ui.get_cal_x(), y: ui.get_cal_y(), w: ui.get_cal_w(), h: ui.get_cal_h() },
        "note" => Rect { x: ui.get_note_x(), y: ui.get_note_y(), w: ui.get_note_w(), h: ui.get_note_h() },
        _ => Rect { x: ui.get_find_x(), y: ui.get_find_y(), w: ui.get_find_w(), h: ui.get_find_h() },
    }
}

fn move_to(ui: &AppWindow, id: &str, r: Rect) {
    match id {
        "clock" => {
            ui.set_clock_x(r.x);
            ui.set_clock_y(r.y);
        }
        "favs" => {
            ui.set_favs_x(r.x);
            ui.set_favs_y(r.y);
        }
        "used" => {
            ui.set_used_x(r.x);
            ui.set_used_y(r.y);
        }
        "cal" => {
            ui.set_cal_x(r.x);
            ui.set_cal_y(r.y);
        }
        "note" => {
            ui.set_note_x(r.x);
            ui.set_note_y(r.y);
        }
        _ => {
            ui.set_find_x(r.x);
            ui.set_find_y(r.y);
        }
    }
}

fn zoom_of(ui: &AppWindow, id: &str) -> f32 {
    match id {
        "clock" => ui.get_clock_zoom(),
        "favs" => ui.get_favs_zoom(),
        "used" => ui.get_used_zoom(),
        "cal" => ui.get_cal_zoom(),
        "note" => ui.get_note_zoom(),
        _ => ui.get_find_zoom(),
    }
}

fn set_zoom(ui: &AppWindow, id: &str, z: f32) {
    let z = z.clamp(0.7, 1.6);
    match id {
        "clock" => ui.set_clock_zoom(z),
        "favs" => ui.set_favs_zoom(z),
        "used" => ui.set_used_zoom(z),
        "cal" => ui.set_cal_zoom(z),
        "note" => ui.set_note_zoom(z),
        _ => ui.set_find_zoom(z),
    }
}

/// Puts every visible widget where the user left it, or in its starting spot.
fn place_widgets(ui: &AppWindow, state: &Shared) {
    let (sw, sh) = screen(ui);
    if sw < 100.0 || sh < 100.0 {
        return;
    }
    let cfg = state.borrow().cfg.clone();
    for id in WIDGETS {
        set_zoom(ui, id, cfg.widget_zoom.get(id).copied().unwrap_or(1.0));
    }
    let m = 28.0;
    let mut taken: Vec<Rect> = Vec::new();
    let mut moved = false;
    // widgets the user placed themselves go first, so defaults move out of their way
    let mut order: Vec<&str> = WIDGETS.iter().copied().filter(|id| visible(&cfg, id)).collect();
    order.sort_by_key(|id| !cfg.widget_pos.contains_key(*id));
    for id in order {
        let mut r = rect_of(ui, id);
        match cfg.widget_pos.get(id) {
            Some((fx, fy)) => {
                r.x = fx * sw;
                r.y = fy * sh;
            }
            None => {
                let clock = rect_of(ui, "clock");
                let favs = rect_of(ui, "favs");
                (r.x, r.y) = match id {
                    "find" => ((sw - r.w) / 2.0, sh - m - r.h),
                    "clock" => (m, m),
                    "favs" => (sw - m - r.w, m),
                    "cal" => (m, m + clock.h + 16.0),
                    "note" => (m + clock.w + 16.0, m),
                    _ => {
                        let right = if visible(&cfg, "favs") { m + favs.h + 16.0 } else { m };
                        if right + r.h <= sh - 8.0 {
                            (sw - m - r.w, right)
                        } else {
                            (m, m + clock.h + 16.0)
                        }
                    }
                };
            }
        }
        let r = layout::nearest_free(r, &taken, sw, sh);
        moved |= rect_of(ui, id) != r;
        move_to(ui, id, r);
        taken.push(r);
    }
    if moved {
        settle_region(ui);
    } else {
        apply_region(ui);
    }
}

fn widget_dropped(ui: &AppWindow, state: &Shared, id: &str) {
    let (sw, sh) = screen(ui);
    let taken: Vec<Rect> = {
        let s = state.borrow();
        WIDGETS.iter().filter(|w| **w != id && visible(&s.cfg, w)).map(|w| rect_of(ui, w)).collect()
    };
    let mut r = rect_of(ui, id);
    r.x = (r.x / 8.0).round() * 8.0;
    r.y = (r.y / 8.0).round() * 8.0;
    let r = layout::nearest_free(r, &taken, sw, sh);
    move_to(ui, id, r);
    {
        let mut s = state.borrow_mut();
        s.cfg.widget_pos.insert(id.to_string(), (r.x / sw, r.y / sh));
        s.cfg.save();
    }
    settle_region(ui);
    platform::send_back(HWND.load(Ordering::SeqCst));
}

/// The widget being resized keeps its place. Any widget it grew into steps aside.
fn widget_resized(ui: &AppWindow, state: &Shared, id: &str) {
    let (sw, sh) = screen(ui);
    let me = layout::nearest_free(rect_of(ui, id), &[], sw, sh);
    move_to(ui, id, me);
    {
        let mut s = state.borrow_mut();
        s.cfg.widget_zoom.insert(id.to_string(), zoom_of(ui, id));
        s.cfg.widget_pos.insert(id.to_string(), (me.x / sw, me.y / sh));
        let others: Vec<&str> = WIDGETS.iter().copied().filter(|w| *w != id && visible(&s.cfg, w)).collect();
        let (hit, clear): (Vec<&str>, Vec<&str>) =
            others.into_iter().partition(|w| layout::overlaps(&rect_of(ui, w), &me));
        let mut taken: Vec<Rect> = clear.iter().map(|w| rect_of(ui, w)).collect();
        taken.push(me);
        for w in hit {
            let r = layout::nearest_free(rect_of(ui, w), &taken, sw, sh);
            move_to(ui, w, r);
            s.cfg.widget_pos.insert(w.to_string(), (r.x / sw, r.y / sh));
            taken.push(r);
        }
        s.cfg.save();
    }
    settle_region(ui);
    platform::send_back(HWND.load(Ordering::SeqCst));
}

fn apply_widget_switches(ui: &AppWindow, state: &Shared) {
    let s = state.borrow();
    ui.set_show_cal(visible(&s.cfg, "cal"));
    ui.set_show_note(visible(&s.cfg, "note"));
    ui.set_show_clock(visible(&s.cfg, "clock"));
    ui.set_show_favs(visible(&s.cfg, "favs"));
    ui.set_show_used(visible(&s.cfg, "used"));
}

/// While only the widgets are showing, the window is cut down to their shapes, so the
/// rest of the desktop (icons, right-click, your wallpaper) works as if Tara weren't there.
fn apply_region(ui: &AppWindow) {
    let h = HWND.load(Ordering::SeqCst);
    if h == 0 {
        return;
    }
    let holding = HOLD.with(|h| h.get().is_some_and(|t| Instant::now() < t));
    let want = if ui.get_busy() || holding {
        None
    } else {
        let s = ui.window().scale_factor();
        let px = |v: f32| (v * s).round() as i32;
        let shown = |id: &str| match id {
            "clock" => ui.get_show_clock(),
            "favs" => ui.get_show_favs(),
            "used" => ui.get_show_used(),
            "cal" => ui.get_show_cal(),
            "note" => ui.get_show_note(),
            _ => true,
        };
        let corners = ui.global::<T>().get_corners();
        Some(
            WIDGETS
                .iter()
                .filter(|id| shown(id))
                .map(|id| {
                    let r = rect_of(ui, id);
                    (px(r.x), px(r.y), px(r.w), px(r.h), px(corners * zoom_of(ui, id)))
                })
                .collect::<Vec<_>>(),
        )
    };
    REGION.with(|last| {
        let mut last = last.borrow_mut();
        if last.as_ref() != Some(&want) {
            platform::set_region(h, want.as_deref());
            *last = Some(want);
        }
    });
}

// ---------------- apps & groups ----------------

fn ingest(ui: &AppWindow, state: &Shared, found: Vec<ScannedApp>, uses: HashMap<String, u32>) {
    {
        let mut s = state.borrow_mut();
        let mut seen = std::collections::HashSet::new();
        let mut apps = Vec::new();
        for f in found {
            if !seen.insert(f.name.to_lowercase()) {
                continue;
            }
            let auto_cat = categorize::categorise(&f.name, &HashMap::new());
            let image = f.icon.map(Image::from_rgba8_premultiplied).unwrap_or_default();
            let tags = format!("{} {}", f.name.to_lowercase(), categorize::intents(auto_cat));
            let id_l = f.id.to_lowercase();
            let file = id_l.rsplit(['\\', '/']).next().unwrap_or("").to_string();
            let os_uses = *uses
                .get(&id_l)
                .or_else(|| uses.get(&file))
                .or_else(|| uses.get(&f.name.to_lowercase()))
                .unwrap_or(&0);
            apps.push(App { name: f.name, id: f.id, auto_cat, tint: f.tint, image, full: f.full, tags, os_uses });
        }
        apps.sort_by_key(|a| a.name.to_lowercase());
        s.apps = apps;
        s.scanned = true;
    }
    refresh(ui, state);
    place_widgets(ui, state);
}

/// Every group (built-in and the user's own), in the user's order.
fn ordered_groups(cfg: &Config) -> Vec<String> {
    let mut all = categorize::all_names();
    all.extend(cfg.custom_groups.iter().cloned());
    let mut out: Vec<String> = cfg.group_order.iter().filter(|g| all.contains(g)).cloned().collect();
    for g in all {
        if !out.contains(&g) {
            out.push(g);
        }
    }
    out
}

fn display_name(cfg: &Config, g: &str) -> String {
    cfg.renames.get(g).cloned().unwrap_or_else(|| g.to_string())
}

fn group_of(cfg: &Config, a: &App, groups: &[String]) -> String {
    match cfg.overrides.get(&a.name) {
        Some(g) if groups.contains(g) => g.clone(),
        _ => categorize::all_names()[a.auto_cat].clone(),
    }
}

fn launches(cfg: &Config, a: &App) -> u32 {
    a.os_uses + cfg.usage.get(&a.name).map_or(0, |u| u.0)
}

fn used(cfg: &Config, a: &App) -> bool {
    launches(cfg, a) > 0 || cfg.favorites.contains(&a.name)
}

fn rank_weight(cfg: &Config, a: &App) -> f32 {
    cfg.frecency(&a.name) + (a.os_uses as f32).ln_1p() * 0.6
}

fn item(cfg: &Config, i: usize, a: &App) -> AppItem {
    AppItem {
        name: a.name.clone().into(),
        icon: a.image.clone(),
        full: a.full,
        tint: slint::Color::from_rgb_u8(a.tint[0], a.tint[1], a.tint[2]),
        id: i as i32,
        fav: cfg.favorites.contains(&a.name),
        hidden: cfg.hidden.contains(&a.name),
    }
}

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}

/// Indices of visible apps, most used first, then by name.
fn by_use(s: &State, keep: impl Fn(&App) -> bool) -> Vec<usize> {
    let mut v: Vec<(usize, f32)> = s
        .apps
        .iter()
        .enumerate()
        .filter(|(_, a)| !s.cfg.hidden.contains(&a.name) && keep(a))
        .map(|(i, a)| (i, rank_weight(&s.cfg, a)))
        .collect();
    // `apps` is already alphabetical and the sort is stable
    v.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    v.into_iter().map(|(i, _)| i).collect()
}

fn favorite_indices(s: &State) -> Vec<usize> {
    s.cfg
        .favorites
        .iter()
        .filter_map(|n| s.apps.iter().position(|a| &a.name == n))
        .filter(|&i| !s.cfg.hidden.contains(&s.apps[i].name))
        .collect()
}

/// Rebuilds every list the UI shows from the apps and settings.
fn refresh(ui: &AppWindow, state: &Shared) {
    {
        // a group that was renamed away or deleted can't stay selected
        let mut s = state.borrow_mut();
        if let Some(g) = s.tab.strip_prefix("g:").map(str::to_string) {
            if !ordered_groups(&s.cfg).contains(&g) {
                s.tab = "all".into();
            }
        }
    }
    let s = state.borrow();
    let cfg = &s.cfg;
    let order = ordered_groups(cfg);
    let query = ui.get_query().trim().to_string();

    // widgets
    let favs = favorite_indices(&s);
    ui.set_fav_count(favs.len() as i32);
    let fav_slots = cfg.fav_cols.clamp(3, 5) as usize * 2;
    ui.set_favorites(model(favs.iter().take(fav_slots).map(|&i| item(cfg, i, &s.apps[i])).collect()));

    let top: Vec<usize> = by_use(&s, |a| launches(cfg, a) > 0).into_iter().take(cfg.used_rows.clamp(3, 8) as usize).collect();
    let most = top.iter().map(|&i| launches(cfg, &s.apps[i])).max().unwrap_or(1).max(1);
    ui.set_used_rows(model(
        top.iter()
            .enumerate()
            .map(|(rank, &i)| {
                let n = launches(cfg, &s.apps[i]);
                UsedRow {
                    app: item(cfg, i, &s.apps[i]),
                    rank: format!("{:02}", rank + 1).into(),
                    count: format!("{n}×").into(),
                    frac: n as f32 / most as f32,
                }
            })
            .collect(),
    ));

    // drawer sidebar
    let for_you = by_use(&s, |a| used(cfg, a));
    let everything: Vec<usize> = (0..s.apps.len()).filter(|&i| !cfg.hidden.contains(&s.apps[i].name)).collect();
    let mut tabs = vec![
        Tab { key: "foryou".into(), name: "For you".into(), count: for_you.len() as i32 },
        Tab { key: "all".into(), name: "All apps".into(), count: everything.len() as i32 },
        Tab { key: "fav".into(), name: "Favorites".into(), count: favs.len() as i32 },
    ];
    for g in &order {
        let count = everything.iter().filter(|&&i| &group_of(cfg, &s.apps[i], &order) == g).count();
        if count > 0 {
            tabs.push(Tab { key: format!("g:{g}").into(), name: display_name(cfg, g).into(), count: count as i32 });
        }
    }
    ui.set_tabs(model(tabs));
    ui.set_tab_key(s.tab.clone().into());

    // drawer main column
    let view = match s.tab.as_str() {
        "customize" => 1,
        "settings" if query.is_empty() => 2,
        _ => 0,
    };
    let (title, sub, empty, list): (String, String, &str, Vec<usize>) = if view == 1 {
        ("CUSTOMIZE".into(), String::new(), "", Vec::new())
    } else if view == 2 {
        ("SETTINGS".into(), String::new(), "", Vec::new())
    } else if !query.is_empty() {
        let items: Vec<search::Searchable> = everything
            .iter()
            .map(|&i| {
                let a = &s.apps[i];
                search::Searchable { name: &a.name, tags: &a.tags, frecency: rank_weight(cfg, a) }
            })
            .collect();
        let hits: Vec<usize> = search::rank(&query, &items, 40).into_iter().map(|k| everything[k]).collect();
        ("RESULTS".into(), format!("{} found", hits.len()), "no app matches that. try part of the name, initials like vsc, or what it does.", hits)
    } else {
        let (title, empty, list) = match s.tab.as_str() {
            "foryou" => ("FOR YOU".to_string(), "open a few apps and the ones you use show up here.", for_you),
            "fav" => ("FAVORITES".to_string(), "nothing pinned yet. right-click any app and add it to favorites.", favs.clone()),
            t => match t.strip_prefix("g:") {
                Some(g) => (
                    display_name(cfg, g).to_uppercase(),
                    "no apps in this group yet. right-click an app and move it here.",
                    by_use(&s, |a| group_of(cfg, a, &order) == g),
                ),
                None => ("ALL APPS".to_string(), "looking for your apps…", everything.clone()),
            },
        };
        let n = list.len();
        (title, format!("{n} {}", if n == 1 { "app" } else { "apps" }), empty, list)
    };
    ui.set_view(view);
    ui.set_drawer_title(title.into());
    ui.set_drawer_sub(sub.into());
    ui.set_drawer_empty(if s.scanned && empty.starts_with("looking") { "no apps found.".into() } else { empty.into() });
    let count = list.len() as i32;
    ui.set_drawer_apps(model(list.into_iter().map(|i| item(cfg, i, &s.apps[i])).collect()));
    ui.set_sel(ui.get_sel().clamp(0, (count - 1).max(0)));

    // customize
    let rows: Vec<GroupRow> = order
        .iter()
        .map(|g| GroupRow {
            key: g.clone().into(),
            name: display_name(cfg, g).into(),
            count: everything.iter().filter(|&&i| &group_of(cfg, &s.apps[i], &order) == g).count() as i32,
            custom: cfg.custom_groups.contains(g),
        })
        .collect();
    let same = s.groups.row_count() == rows.len() && rows.iter().enumerate().all(|(i, r)| s.groups.row_data(i).as_ref() == Some(r));
    if !same {
        s.groups.set_vec(rows);
    }
    let q = query.to_lowercase();
    ui.set_cz_apps(model(if view == 1 {
        s.apps
            .iter()
            .enumerate()
            .filter(|(_, a)| q.is_empty() || a.name.to_lowercase().contains(&q))
            .map(|(i, a)| AppRow { app: item(cfg, i, a), group: display_name(cfg, &group_of(cfg, a, &order)).into() })
            .collect()
    } else {
        Vec::new()
    }));
}

fn save_and_refresh(ui: &AppWindow, state: &Shared) {
    state.borrow().cfg.save();
    refresh(ui, state);
    place_widgets(ui, state);
}

fn select_tab(ui: &AppWindow, state: &Shared, key: &str) {
    state.borrow_mut().tab = key.to_string();
    ui.set_query(SharedString::new());
    ui.set_sel(0);
    refresh(ui, state);
    ui.set_tab_serial(ui.get_tab_serial().wrapping_add(1));
    ui.invoke_focus_input();
}

fn open_drawer(ui: &AppWindow, state: &Shared, tab: &str) {
    let h = HWND.load(Ordering::SeqCst);
    if tab == "toggle" && ui.get_drawer_open() && platform::is_foreground(h) {
        close_drawer(ui);
        return;
    }
    let key = match tab {
        "" | "toggle" => {
            let s = state.borrow();
            if by_use(&s, |a| used(&s.cfg, a)).len() >= 4 { "foryou" } else { "all" }.to_string()
        }
        t => t.to_string(),
    };
    if ui.get_intro() < 3 {
        ui.set_intro(3);
    }
    state.borrow_mut().opened_at = Instant::now();
    ui.set_menu_open(false);
    ui.set_drawer_open(true);
    apply_region(ui);
    platform::bring_front(h);
    select_tab(ui, state, &key);
}

fn close_drawer(ui: &AppWindow) {
    // moving focus off a half-typed group name is what saves it
    ui.invoke_release_focus();
    ui.set_menu_open(false);
    ui.set_drawer_open(false);
    let weak = ui.as_weak();
    slint::Timer::single_shot(Duration::from_millis(450), move || {
        if let Some(ui) = weak.upgrade() {
            if !ui.get_drawer_open() {
                ui.set_query(SharedString::new());
                platform::send_back(HWND.load(Ordering::SeqCst));
                apply_region(&ui);
            }
        }
    });
}

fn rename_group(cfg: &mut Config, key: &str, text: &str) -> Option<String> {
    let text = text.trim();
    let order = ordered_groups(cfg);
    if text.is_empty() || !order.iter().any(|g| g == key) {
        return None;
    }
    let taken = order.iter().any(|g| g != key && display_name(cfg, g).to_lowercase() == text.to_lowercase());
    if taken {
        return None;
    }
    if cfg.custom_groups.iter().any(|c| c == key) {
        if order.iter().any(|g| g != key && g == text) {
            return None;
        }
        for list in [&mut cfg.custom_groups, &mut cfg.group_order] {
            for g in list.iter_mut().filter(|g| *g == key) {
                *g = text.to_string();
            }
        }
        for v in cfg.overrides.values_mut().filter(|v| *v == key) {
            *v = text.to_string();
        }
        Some(text.to_string())
    } else {
        cfg.renames.insert(key.to_string(), text.to_string());
        Some(key.to_string())
    }
}

fn wire_callbacks(ui: &AppWindow, state: &Shared) {
    macro_rules! on {
        ($setter:ident, |$ui:ident, $st:ident $(, $arg:ident : $ty:ty)*| $body:block) => {{
            let weak = ui.as_weak();
            let $st = state.clone();
            ui.$setter(move |$($arg),*| {
                #[allow(unused_variables)]
                let Some($ui) = weak.upgrade() else { return };
                #[allow(unused_variables)]
                let $st = &$st;
                $body
            });
        }};
    }

    on!(on_region_changed, |ui, st| {
        apply_region(&ui);
    });
    on!(on_query_edited, |ui, st, _q: SharedString| {
        ui.set_sel(0);
        refresh(&ui, st);
        ui.set_tab_serial(ui.get_tab_serial().wrapping_add(1));
    });
    on!(on_open_drawer, |ui, st, tab: SharedString| {
        open_drawer(&ui, st, &tab);
    });
    on!(on_close_drawer, |ui, st| {
        close_drawer(&ui);
    });
    on!(on_select_tab, |ui, st, key: SharedString| {
        select_tab(&ui, st, &key);
    });
    on!(on_launch, |ui, st, idx: i32| {
        let Some((id, name)) = st.borrow().apps.get(idx as usize).map(|a| (a.id.clone(), a.name.clone())) else { return };
        platform::launch(&id);
        st.borrow_mut().cfg.record_launch(&name);
        st.borrow().cfg.save();
        close_drawer(&ui);
        // let the click finish before the lists under it are rebuilt
        let (weak, st) = (ui.as_weak(), st.clone());
        slint::Timer::single_shot(Duration::from_millis(500), move || {
            if let Some(ui) = weak.upgrade() {
                refresh(&ui, &st);
                place_widgets(&ui, &st);
            }
        });
    });
    on!(on_toggle_fav, |ui, st, idx: i32| {
        {
            let mut s = st.borrow_mut();
            let Some(name) = s.apps.get(idx as usize).map(|a| a.name.clone()) else { return };
            if let Some(p) = s.cfg.favorites.iter().position(|f| f == &name) {
                s.cfg.favorites.remove(p);
            } else {
                s.cfg.favorites.push(name);
            }
        }
        save_and_refresh(&ui, st);
    });
    on!(on_toggle_hidden, |ui, st, idx: i32| {
        {
            let mut s = st.borrow_mut();
            let Some(name) = s.apps.get(idx as usize).map(|a| a.name.clone()) else { return };
            if let Some(p) = s.cfg.hidden.iter().position(|h| h == &name) {
                s.cfg.hidden.remove(p);
            } else {
                s.cfg.hidden.push(name);
            }
        }
        save_and_refresh(&ui, st);
    });
    on!(on_move_app, |ui, st, idx: i32, key: SharedString| {
        {
            let mut s = st.borrow_mut();
            let Some(name) = s.apps.get(idx as usize).map(|a| a.name.clone()) else { return };
            if !ordered_groups(&s.cfg).iter().any(|g| g == key.as_str()) {
                return;
            }
            s.cfg.overrides.insert(name, key.to_string());
        }
        save_and_refresh(&ui, st);
    });
    on!(on_group_rename, |ui, st, key: SharedString, text: SharedString| {
        let renamed = rename_group(&mut st.borrow_mut().cfg, &key, &text);
        match renamed {
            Some(new_key) => {
                let mut s = st.borrow_mut();
                if s.tab == format!("g:{key}") {
                    s.tab = format!("g:{new_key}");
                }
            }
            // refused (empty or already taken): put the old name back in the box
            None => st.borrow().groups.set_vec(Vec::new()),
        }
        // rebuild after the text box has finished handling its own event
        let (weak, st) = (ui.as_weak(), st.clone());
        slint::Timer::single_shot(Duration::ZERO, move || {
            if let Some(ui) = weak.upgrade() {
                save_and_refresh(&ui, &st);
            }
        });
    });
    on!(on_group_new, |ui, st| {
        {
            let mut s = st.borrow_mut();
            let order = ordered_groups(&s.cfg);
            let mut n = 1;
            let name = loop {
                let c = if n == 1 { "New group".to_string() } else { format!("New group {n}") };
                if !order.contains(&c) && !order.iter().any(|g| display_name(&s.cfg, g) == c) {
                    break c;
                }
                n += 1;
            };
            s.cfg.group_order = order;
            s.cfg.group_order.insert(0, name.clone());
            s.cfg.custom_groups.push(name);
        }
        save_and_refresh(&ui, st);
    });
    on!(on_group_delete, |ui, st, key: SharedString| {
        {
            let mut s = st.borrow_mut();
            if !s.cfg.custom_groups.iter().any(|c| c == key.as_str()) {
                return;
            }
            s.cfg.custom_groups.retain(|c| c != key.as_str());
            s.cfg.overrides.retain(|_, v| v != key.as_str());
            s.cfg.group_order.retain(|o| o != key.as_str());
        }
        save_and_refresh(&ui, st);
    });
    on!(on_group_move, |ui, st, key: SharedString, dir: i32| {
        {
            let mut s = st.borrow_mut();
            let mut order = ordered_groups(&s.cfg);
            let Some(a) = order.iter().position(|g| g == key.as_str()) else { return };
            let b = a as i32 + dir;
            if b < 0 || b as usize >= order.len() {
                return;
            }
            order.swap(a, b as usize);
            s.cfg.group_order = order;
        }
        save_and_refresh(&ui, st);
    });
    on!(on_prefs_changed, |ui, st| {
        read_prefs(&ui, &mut st.borrow_mut().cfg);
        ui.set_time_text(SharedString::new());
        update_clock(&ui);
        save_and_refresh(&ui, st);
        REGION.with(|r| *r.borrow_mut() = None);
        settle_region(&ui);
    });
    on!(on_cal_shift, |ui, st, by: i32| {
        let offset = {
            let mut s = st.borrow_mut();
            s.cal_offset = if by == 0 { 0 } else { (s.cal_offset + by).clamp(-1200, 1200) };
            s.cal_offset
        };
        update_calendar(&ui, offset);
    });
    on!(on_note_edited, |ui, st, text: SharedString| {
        st.borrow_mut().cfg.note = text.to_string();
        save_soon(st);
    });
    on!(on_name_edited, |ui, st, text: SharedString| {
        st.borrow_mut().cfg.prompt_name = text.to_string();
        ui.global::<T>().set_prompt(prompt_of(&text));
        save_soon(st);
    });
    on!(on_widget_resized, |ui, st, id: SharedString| {
        widget_resized(&ui, st, &id);
    });
    on!(on_set_icons, |ui, st, v: i32| {
        ui.global::<T>().set_icon_style(v);
        st.borrow_mut().cfg.icon_style = v;
        st.borrow().cfg.save();
    });
    on!(on_set_motion, |ui, st, v: i32| {
        ui.global::<T>().set_motion(v);
        st.borrow_mut().cfg.motion = v;
        st.borrow().cfg.save();
    });
    on!(on_toggle_widget, |ui, st, id: SharedString| {
        {
            let mut s = st.borrow_mut();
            if let Some(p) = s.cfg.widgets_off.iter().position(|w| w == id.as_str()) {
                s.cfg.widgets_off.remove(p);
            } else {
                s.cfg.widgets_off.push(id.to_string());
            }
        }
        apply_widget_switches(&ui, st);
        save_and_refresh(&ui, st);
    });
    on!(on_reset_widgets, |ui, st| {
        {
            let mut s = st.borrow_mut();
            s.cfg.widget_pos.clear();
            s.cfg.widget_zoom.clear();
        }
        save_and_refresh(&ui, st);
    });
    on!(on_widget_dropped, |ui, st, id: SharedString| {
        widget_dropped(&ui, st, &id);
    });
    on!(on_replay, |ui, st| {
        close_drawer(&ui);
        ui.set_frame(0);
        ui.set_intro(1);
        apply_region(&ui);
    });
    on!(on_quit, |ui, st| {
        st.borrow().cfg.save();
        let _ = slint::quit_event_loop();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renaming_a_builtin_group_keeps_its_key() {
        let mut cfg = Config::default();
        assert_eq!(rename_group(&mut cfg, "Games", "Fun").as_deref(), Some("Games"));
        assert_eq!(display_name(&cfg, "Games"), "Fun");
    }

    #[test]
    fn renaming_a_custom_group_carries_its_apps() {
        let mut cfg = Config::default();
        cfg.custom_groups.push("New group".into());
        cfg.overrides.insert("TradingView".into(), "New group".into());
        assert_eq!(rename_group(&mut cfg, "New group", "Trading").as_deref(), Some("Trading"));
        assert_eq!(cfg.overrides["TradingView"], "Trading");
        assert_eq!(cfg.custom_groups, vec!["Trading".to_string()]);
    }

    #[test]
    fn calendar_starts_on_monday_and_marks_today() {
        let today = chrono::NaiveDate::from_ymd_opt(2026, 12, 17).unwrap();
        let (first, cells) = month_grid(today, 0);
        assert_eq!(first, chrono::NaiveDate::from_ymd_opt(2026, 12, 1).unwrap());
        assert_eq!(cells.len(), 42);
        // 1 Dec 2026 is a Tuesday, so the grid opens on Monday 30 Nov
        assert!(cells[0].dim && cells[0].text == "30");
        assert!(!cells[1].dim && cells[1].text == "1");
        assert_eq!(cells.iter().filter(|c| c.today).count(), 1);
        assert!(cells[17].today);
    }

    #[test]
    fn calendar_crosses_years() {
        let today = chrono::NaiveDate::from_ymd_opt(2026, 12, 17).unwrap();
        assert_eq!(month_grid(today, 1).0, chrono::NaiveDate::from_ymd_opt(2027, 1, 1).unwrap());
        assert_eq!(month_grid(today, -12).0, chrono::NaiveDate::from_ymd_opt(2025, 12, 1).unwrap());
    }

    #[test]
    fn prompt_falls_back_to_tara() {
        assert_eq!(prompt_of("  ").as_str(), "tara@os ~ %");
        assert_eq!(prompt_of("kc").as_str(), "kc@os ~ %");
    }

    #[test]
    fn empty_and_duplicate_names_are_refused() {
        let mut cfg = Config::default();
        assert!(rename_group(&mut cfg, "Games", "   ").is_none());
        assert!(rename_group(&mut cfg, "Games", "study").is_none());
    }
}
