// Tara: glass widgets for the Windows desktop, plus an app drawer.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod categorize;
mod config;
mod csage;
mod icons;
mod layout;
mod look;
mod media;
mod platform;
mod screentime;
mod search;
mod storage;
mod sun;

use config::Config;
use layout::Rect;
use slint::{ComponentHandle, Image, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel};
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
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
    /// "foryou", "all", "fav", "g:<group>", "customize", "settings" or "about"
    tab: String,
    area: (i32, i32, u32, u32),
    opened_at: Instant,
    /// months away from the current one that the calendar is showing
    cal_offset: i32,
    /// kept alive so rows can be updated in place while the list is on screen
    groups: Rc<VecModel<GroupRow>>,
    screen: screentime::Log,
    csage: csage::Snapshot,
}

type Shared = Rc<RefCell<State>>;

/// Every window Tara has. Each widget is its own small window, exactly the size of the
/// widget, so using one only ever redraws that one. The overlay (app drawer, right-click
/// menu, intro) covers the screen, so it is only shown while one of those is up.
struct Wins {
    overlay: AppWindow,
    always: Vec<(&'static str, AppWindow)>,
    /// App folders. Even a hidden window takes about 13 MB of graphics memory, so this one is
    /// only made once the user switches it on. See `widgets_changed`.
    folders: OnceCell<AppWindow>,
    /// where each widget is, in logical pixels from the top-left of the work area
    spots: RefCell<HashMap<&'static str, (f32, f32)>>,
    /// the windows that are showing right now
    shown: RefCell<HashSet<&'static str>>,
    /// true while Windows itself is moving the widget being dragged
    native_drag: Cell<bool>,
    /// where a right-click menu from a widget goes; None while the overlay holds the drawer
    menu_at: Cell<Option<(f32, f32)>>,
}

type Ui = Rc<Wins>;

impl Wins {
    fn widgets(&self) -> impl Iterator<Item = (&'static str, &AppWindow)> {
        self.always.iter().map(|(id, ui)| (*id, ui)).chain(self.folders.get().map(|ui| ("folders", ui)))
    }

    /// The window of a widget, or the overlay for "overlay".
    fn of(&self, id: &str) -> &AppWindow {
        self.widgets().find(|(w, _)| *w == id).map_or(&self.overlay, |(_, ui)| ui)
    }

    fn all(&self) -> Vec<(&'static str, &AppWindow)> {
        let mut v = vec![("overlay", &self.overlay)];
        v.extend(self.widgets());
        v
    }

    fn is_shown(&self, id: &str) -> bool {
        self.shown.borrow().contains(id)
    }

    fn set_shown(&self, id: &'static str, on: bool) {
        if on == self.is_shown(id) {
            return;
        }
        let ui = self.of(id);
        let done = match (on, id) {
            (true, "overlay") => ui.show(),
            // a widget switched on in Settings must not take the keyboard from it
            (true, _) => platform::keep_active(|| ui.show()),
            (false, _) => ui.hide(),
        };
        if done.is_ok() {
            if on {
                self.shown.borrow_mut().insert(id);
            } else {
                self.shown.borrow_mut().remove(id);
            }
        }
    }

    /// Display scaling. Known exactly once a window exists, estimated until then.
    fn scale(&self) -> f32 {
        match self.widgets().find(|(_, ui)| native_handle(ui) != 0) {
            Some((_, ui)) => ui.window().scale_factor(),
            None => platform::system_scale(),
        }
    }
}

struct ScannedApp {
    name: String,
    id: String,
    tint: [u8; 3],
    full: bool,
    icon: Option<SharedPixelBuffer<Rgba8Pixel>>,
}

fn new_window(mode: &str) -> Result<AppWindow, slint::PlatformError> {
    let ui = AppWindow::new()?;
    ui.set_mode(mode.into());
    ui.global::<T>().set_still(mode == "overlay");
    // Windows composites these windows itself. Waiting for vsync on top of that makes
    // several small windows queue behind each other. The overlay is big and alone, so it
    // keeps vsync and can never draw faster than the screen refreshes.
    #[cfg(windows)]
    {
        if mode != "overlay" {
            let _ = ui.window().set_rendering_notifier(|state, api| {
                if let (slint::RenderingState::RenderingSetup, slint::GraphicsAPI::NativeOpenGL { get_proc_address }) = (state, api) {
                    platform::disable_vsync(*get_proc_address);
                }
            });
        }
    }
    Ok(ui)
}

fn main() -> Result<(), slint::PlatformError> {
    platform::init_process();
    if !platform::single_instance() {
        return Ok(()); // Tara is already on the desktop
    }
    let cfg = Config::load();

    // OpenGL: the renderer that gives per-pixel transparency on Windows.
    let selector = slint::BackendSelector::new().renderer_name("femtovg".into());
    #[cfg(windows)]
    let selector = selector.with_winit_window_attributes_hook(|attrs| {
        use slint::winit_030::winit::platform::windows::WindowAttributesExtWindows;
        attrs.with_skip_taskbar(true).with_undecorated_shadow(false)
    });
    let _ = selector.select();

    let mut widgets = Vec::new();
    for id in WIDGETS.into_iter().filter(|id| *id != "folders") {
        widgets.push((id, new_window(id)?));
    }
    let w: Ui = Rc::new(Wins {
        overlay: new_window("overlay")?,
        always: widgets,
        folders: OnceCell::new(),
        spots: RefCell::new(HashMap::new()),
        shown: RefCell::new(HashSet::new()),
        native_drag: Cell::new(false),
        menu_at: Cell::new(None),
    });

    if visible(&cfg, "folders") {
        let _ = w.folders.set(new_window("folders")?);
    }
    for (_, ui) in w.all() {
        apply_prefs(ui, &cfg);
    }
    w.overlay.set_looks(model(look::LOOKS.iter().map(|(_, l)| look_info(l)).collect()));
    w.overlay.set_cities(model(sun::CITIES.iter().map(|c| c.0.into()).collect()));
    w.overlay.set_look_index(look::index_of(&cfg.look) as i32);
    w.overlay.set_name_text(cfg.prompt_name.clone().into());
    w.of("note").set_note_text(cfg.note.clone().into());
    let intro = cfg.welcome && cfg.motion != 2;
    if intro {
        w.overlay.set_intro(1);
        for (_, ui) in w.widgets() {
            ui.set_arrived(false);
        }
    }

    let groups: Rc<VecModel<GroupRow>> = Rc::new(VecModel::default());
    w.overlay.set_cz_groups(ModelRc::from(groups.clone()));
    let state: Shared = Rc::new(RefCell::new(State {
        apps: Vec::new(),
        cfg,
        scanned: false,
        tab: "all".into(),
        area: platform::work_area(),
        opened_at: Instant::now(),
        cal_offset: 0,
        groups,
        screen: screentime::Log::load(),
        csage: Default::default(),
    }));
    track_screen_time(&w, &state);
    track_csage(&w, &state);
    w.overlay.set_version(env!("CARGO_PKG_VERSION").into());
    w.overlay.set_startup(platform::starts_with_windows());

    // App list, icons and Windows' own usage history, off the UI thread.
    {
        let weak = Rc::downgrade(&w);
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
            if let Some(w) = weak.upgrade() {
                ingest(&w, &state, found, uses);
            }
            true
        });
    }

    update_clock(w.of("clock"));
    update_calendar(w.of("cal"), 0);
    refresh(&w, &state);
    wire_callbacks(&w, &state);
    place_widgets(&w, &state);
    show_widgets(&w, &state);
    if intro {
        show_overlay(&w, &state);
    }

    {
        let weak = Rc::downgrade(&w);
        let t = slint::Timer::default();
        let state = state.clone();
        t.start(slint::TimerMode::Repeated, Duration::from_millis(500), move || {
            if let Some(w) = weak.upgrade() {
                housekeeping(&w, &state);
            }
        });
        std::mem::forget(t);
    }

    // Native windows appear a moment after show(). Each one is made frameless and pinned
    // to the desktop as soon as it does, and kept there through "Show desktop".
    if cfg!(windows) {
        let weak = Rc::downgrade(&w);
        let t = slint::Timer::default();
        let state = state.clone();
        let placed = Cell::new(false);
        t.start(slint::TimerMode::Repeated, Duration::from_millis(100), move || {
            let Some(w) = weak.upgrade() else { return };
            adopt_windows(&w);
            close_if_left(&w, &state);
            if !placed.get() && w.widgets().any(|(_, ui)| native_handle(ui) != 0) {
                placed.set(true);
                place_widgets(&w, &state); // again, now that the real display scale is known
            }
            platform::keep_on_desktop();
        });
        std::mem::forget(t);
    }

    for (id, ui) in w.all() {
        keep_open(&w, id, ui);
    }
    {
        let weak = w.overlay.as_weak();
        let find = w.of("find").as_weak();
        platform::spawn_hotkey(
            move || {
                let _ = weak.upgrade_in_event_loop(|ui| ui.invoke_open_drawer("toggle".into()));
            },
            move |label| {
                let _ = find.upgrade_in_event_loop(move |ui| ui.set_hotkey_text(label.into()));
            },
        );
    }

    let ended = slint::run_event_loop_until_quit();
    // Slint stops when it can't make a window. If that was the App folders' window, Tara would stop
    // at every start, so they go off.
    if ended.is_err() && w.folders.get().is_some_and(|ui| native_handle(ui) == 0) {
        let mut s = state.borrow_mut();
        s.cfg.widgets_on.retain(|o| o != "folders");
        s.cfg.save();
    }
    ended
}

/// Alt+F4 puts the drawer away and does nothing to a widget. Quitting is in Settings, so Tara
/// can't end up running invisibly.
fn keep_open(w: &Ui, id: &'static str, ui: &AppWindow) {
    let weak = Rc::downgrade(w);
    ui.window().on_close_requested(move || {
        if let (Some(w), "overlay") = (weak.upgrade(), id) {
            close_drawer(&w);
        }
        slint::CloseRequestResponse::KeepWindowShown
    });
}

/// After a switch in Settings: saves, and shows what is on now. Makes the App folders window if
/// they have just been switched on; it gets everything the other windows got when Tara started.
fn widgets_changed(w: &Ui, state: &Shared) {
    if w.folders.get().is_none() && visible(&state.borrow().cfg, "folders") {
        match new_window("folders") {
            Ok(ui) => {
                apply_prefs(&ui, &state.borrow().cfg);
                wire_window(w, state, "folders", &ui);
                keep_open(w, "folders", &ui);
                let _ = w.folders.set(ui);
                // Windows makes the real window a moment later. Shown before that, it would take
                // the keyboard from Settings (see `set_shown`)
                let (weak, st) = (Rc::downgrade(w), state.clone());
                let mut tries = 0;
                poll(Duration::from_millis(15), move || {
                    let Some(w) = weak.upgrade() else { return true };
                    tries += 1;
                    if native_handle(w.of("folders")) == 0 && tries < 100 {
                        return false;
                    }
                    place_widgets(&w, &st);
                    show_widgets(&w, &st);
                    true
                });
                save_and_refresh(w, state);
                w.overlay.set_show_folders(true); // the switch moves right away
                return;
            }
            // the switch goes back to off
            Err(_) => state.borrow_mut().cfg.widgets_on.retain(|o| o != "folders"),
        }
    }
    save_and_refresh(w, state);
    show_widgets(w, state);
}

/// Calls `f` every `every` until it returns true.
fn poll<F: FnMut() -> bool + 'static>(every: Duration, mut f: F) {
    slint::Timer::single_shot(every, move || {
        if !f() {
            poll(every, f);
        }
    });
}

fn native_handle(ui: &AppWindow) -> isize {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let wh = ui.window().window_handle();
    match wh.window_handle().map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Win32(w)) => w.hwnd.get(),
        _ => 0,
    }
}

fn adopt_windows(w: &Wins) {
    for (id, ui) in w.all() {
        if w.is_shown(id) {
            platform::adopt(native_handle(ui), id != "overlay");
        }
    }
}

// ---------------- screen time ----------------

/// Every few seconds: if the user is at the computer, add the time to today.
/// Nothing is looked at or recorded while the Screen time widget is off.
fn track_screen_time(w: &Ui, state: &Shared) {
    show_screen_time(w, state);
    let weak = Rc::downgrade(w);
    let state = state.clone();
    let last = Cell::new(Instant::now());
    let unsaved = Cell::new(0u64);
    let t = slint::Timer::default();
    t.start(slint::TimerMode::Repeated, Duration::from_secs(5), move || {
        let Some(w) = weak.upgrade() else { return };
        let now = Instant::now();
        // capped, because after sleep or hibernate the gap can be hours
        let secs = now.duration_since(last.replace(now)).as_secs_f32().round().min(6.0) as u64;
        if !visible(&state.borrow().cfg, "screen") {
            return;
        }
        if let platform::Activity::Active(app) = platform::activity() {
            let mut s = state.borrow_mut();
            s.screen.add(chrono::Local::now().date_naive(), secs, app.as_deref());
            unsaved.set(unsaved.get() + secs);
            if unsaved.get() >= 30 {
                s.screen.save();
                unsaved.set(0);
            }
        }
        show_screen_time(&w, &state);
    });
    std::mem::forget(t);
}

/// An app from the screen time log, with its icon if it is one of the scanned apps.
fn screen_app(s: &State, name: &str) -> AppItem {
    let lower = name.to_lowercase();
    let exact = s.apps.iter().enumerate().find(|(_, a)| a.name.to_lowercase() == lower);
    let found = exact.or_else(|| {
        s.apps.iter().enumerate().find(|(_, a)| {
            let n = a.name.to_lowercase();
            n.len() >= 4 && lower.len() >= 4 && (lower.contains(&n) || n.contains(&lower))
        })
    });
    match found {
        Some((i, a)) => AppItem { name: name.into(), ..item(&s.cfg, i, a) },
        None => {
            let [r, g, b] = icons::tint_from_name(name);
            AppItem { name: name.into(), tint: slint::Color::from_rgb_u8(r, g, b), id: -1, ..Default::default() }
        }
    }
}

fn same<X: Clone + PartialEq + 'static>(have: &ModelRc<X>, want: &[X]) -> bool {
    have.row_count() == want.len() && have.iter().eq(want.iter().cloned())
}

/// Puts the numbers on the widget. Only touches what changed, so it redraws about once a minute.
fn show_screen_time(w: &Wins, state: &Shared) {
    use chrono::Datelike;
    let today = chrono::Local::now().date_naive();
    let (total, note, days, apps) = {
        let s = state.borrow();
        let week = s.screen.week(today);
        let most = week.iter().map(|d| d.1).max().unwrap_or(0).max(3600);
        let step = |x: f32| (x * 50.0).round() / 50.0;
        let days: Vec<ScreenDay> = week
            .iter()
            .map(|(d, secs)| ScreenDay {
                label: ["m", "t", "w", "t", "f", "s", "s"][d.weekday().num_days_from_monday() as usize].into(),
                frac: step(*secs as f32 / most as f32),
                today: *d == today,
            })
            .collect();
        let top = s.screen.top(today, 3);
        let longest = top.first().map_or(1, |t| t.1).max(1);
        let apps: Vec<ScreenApp> = top
            .iter()
            .map(|(name, secs)| ScreenApp {
                app: screen_app(&s, name),
                time: screentime::pretty(*secs).into(),
                frac: step(*secs as f32 / longest as f32),
            })
            .collect();
        let now = s.screen.total(today);
        let before = s.screen.total(today.pred_opt().unwrap_or(today));
        (screentime::pretty(now), screentime::compared(now, before), days, apps)
    };
    let ui = w.of("screen");
    ui.set_screen_blank(days.iter().all(|d| d.frac == 0.0) && apps.is_empty());
    if ui.get_screen_total() != total.as_str() {
        ui.set_screen_total(total.into());
    }
    if ui.get_screen_note() != note.as_str() {
        ui.set_screen_note(note.into());
    }
    if !same(&ui.get_screen_days(), &days) {
        ui.set_screen_days(model(days));
    }
    if !same(&ui.get_screen_apps(), &apps) {
        ui.set_screen_apps(model(apps));
    }
}

// ---------------- csage: Claude Code accounts and usage ----------------

/// Looks at csage's saved readings twice a minute while the widget is on. It only reads
/// csage's cache file: Tara never runs csage and never switches accounts.
fn track_csage(w: &Ui, state: &Shared) {
    read_csage(w, state);
    let (weak, st) = (Rc::downgrade(w), state.clone());
    let t = slint::Timer::default();
    t.start(slint::TimerMode::Repeated, Duration::from_secs(30), move || {
        if let Some(w) = weak.upgrade() {
            read_csage(&w, &st);
        }
    });
    std::mem::forget(t);
}

fn read_csage(w: &Wins, state: &Shared) {
    if state.borrow().cfg.csage {
        let data = csage::read();
        state.borrow_mut().csage = data;
        show_csage(w, state);
    }
}

/// Most accounts the widget lists before it says how many more there are.
const CSAGE_ROWS: usize = 5;

/// Puts the limits on the widget. Only touches what changed.
/// "resets 17:40", or with the day when it isn't today. Empty when it is unknown or past.
fn resets_at(at: Option<i64>, now: i64, h12: bool) -> String {
    use chrono::{DateTime, Local};
    let local = |t| DateTime::from_timestamp(t, 0).map(|d| d.with_timezone(&Local));
    let (Some(at), Some(now)) = (at.filter(|t| *t > now).and_then(local), local(now)) else { return String::new() };
    let time = at.format(if h12 { "%-I:%M %P" } else { "%H:%M" });
    if at.date_naive() == now.date_naive() { format!("resets {time}") } else { format!("resets {} {time}", at.format("%a")).to_lowercase() }
}

fn show_csage(w: &Wins, state: &Shared) {
    let now = config::now_secs() as i64;
    let (accounts, more) = {
        let s = state.borrow();
        let h12 = s.cfg.clock_12h;
        let row = |l: &Option<csage::Limit>| match l {
            Some(l) => {
                let (frac, text, left) = csage::describe(l, now);
                CsageLimit { known: true, frac, text: text.into(), left: left.into(), resets: resets_at(l.resets_at, now, h12).into() }
            }
            None => CsageLimit::default(),
        };
        let accounts: Vec<CsageAccount> = s
            .csage
            .accounts
            .iter()
            .take(CSAGE_ROWS)
            .map(|a| CsageAccount {
                name: format!("account {}", a.slot).into(),
                five: row(&a.five_hour),
                week: row(&a.week),
                problem: a.problem.to_lowercase().into(),
            })
            .collect();
        (accounts, s.csage.accounts.len().saturating_sub(CSAGE_ROWS) as i32)
    };
    let ui = w.of("csage");
    let before = size_of(w, "csage");
    if ui.get_csage_more() != more {
        ui.set_csage_more(more);
    }
    if !same(&ui.get_csage_accounts(), &accounts) {
        ui.set_csage_accounts(model(accounts));
    }
    // a card that grew or shrank needs its window refitted, and may need to make room
    if size_of(w, "csage") != before && w.is_shown("csage") {
        place_widgets(w, state);
    }
}

// ---------------- the overlay: drawer, menu, intro ----------------

/// Room inside the overlay window for the shadow of the drawer, and of a menu.
const DRAWER_PAD: f32 = 28.0;
const MENU_PAD: f32 = 26.0;

/// Sizes the overlay to what it is about to show. Windows has to recompose everything a
/// transparent window covers each time that window draws, so it must not cover the
/// screen. Only the welcome animation does.
fn fit_overlay(w: &Wins, state: &Shared) {
    let (ax, ay, aw, ah) = state.borrow().area;
    let s = w.scale();
    let (sw, sh) = (aw as f32 / s, ah as f32 / s);
    let ui = &w.overlay;
    ui.set_area_w(sw);
    ui.set_area_h(sh);
    let r = if ui.get_intro() < 3 {
        Rect { x: 0.0, y: 0.0, w: sw, h: sh }
    } else if let Some((mx, my)) = w.menu_at.get() {
        let (mw, mh) = ((ui.get_menu_w() + 2.0 * MENU_PAD).min(sw), (ui.get_menu_h() + 2.0 * MENU_PAD).min(sh));
        let r = Rect { x: (mx - MENU_PAD).clamp(0.0, sw - mw), y: (my - MENU_PAD).clamp(0.0, sh - mh), w: mw, h: mh };
        // the menu places itself from the corner of its window
        ui.set_menu_x(mx - r.x);
        ui.set_menu_y(my - r.y);
        r
    } else {
        let (dw, dh) = ((ui.get_dw() + 2.0 * DRAWER_PAD).min(sw), (ui.get_dh() + 2.0 * DRAWER_PAD).min(sh));
        Rect { x: (sw - dw) / 2.0, y: (sh - dh) / 2.0, w: dw, h: dh }
    };
    let win = ui.window();
    win.set_size(slint::PhysicalSize::new((r.w * s).round().max(1.0) as u32, (r.h * s).round().max(1.0) as u32));
    win.set_position(slint::PhysicalPosition::new(ax + (r.x * s).round() as i32, ay + (r.y * s).round() as i32));
}

fn show_overlay(w: &Ui, state: &Shared) {
    fit_overlay(w, state);
    state.borrow_mut().opened_at = Instant::now();
    // Task Manager can change this while Tara runs
    w.overlay.set_startup(platform::starts_with_windows());
    w.set_shown("overlay", true);
    let weak = Rc::downgrade(w);
    let mut tries = 0;
    poll(Duration::from_millis(15), move || {
        let Some(w) = weak.upgrade() else { return true };
        if !w.is_shown("overlay") {
            return true;
        }
        let h = native_handle(&w.overlay);
        if h == 0 {
            tries += 1;
            return tries > 100;
        }
        platform::adopt(h, false);
        platform::bring_front(h);
        true
    });
}

/// Takes the overlay off the screen once nothing on it is showing any more.
fn hide_overlay_when_idle(w: &Ui) {
    let weak = Rc::downgrade(w);
    // long enough for the empty frame to be drawn, so nothing stale shows next time
    slint::Timer::single_shot(Duration::from_millis(120), move || {
        let Some(w) = weak.upgrade() else { return };
        let ui = &w.overlay;
        if !ui.get_drawer_open() && !ui.get_menu_open() && ui.get_intro() >= 3 {
            ui.set_query(SharedString::new());
            w.set_shown("overlay", false);
        }
    });
}

/// Puts the drawer or menu away once the user has clicked anywhere outside it.
fn close_if_left(w: &Ui, state: &Shared) {
    let ui = &w.overlay;
    if !w.is_shown("overlay") || state.borrow().opened_at.elapsed() < Duration::from_millis(900) {
        return;
    }
    if platform::is_foreground(native_handle(ui)) {
        return;
    }
    if ui.get_drawer_open() {
        // the search bar toggles the drawer itself, when its click lands
        if !platform::is_foreground(native_handle(w.of("find"))) {
            close_drawer(w);
        }
    } else if ui.get_menu_open() {
        ui.set_menu_open(false);
    }
}

/// Twice a second: the clock, and taskbar or resolution changes.
fn housekeeping(w: &Ui, state: &Shared) {
    let clock = w.of("clock");
    let day = clock.get_date_text();
    update_clock(clock);
    if clock.get_date_text() != day {
        let offset = state.borrow().cal_offset;
        update_calendar(w.of("cal"), offset);
    }
    update_sun(w, state);
    let area = platform::work_area();
    if state.borrow().area != area {
        state.borrow_mut().area = area;
        place_widgets(w, state);
        if w.is_shown("overlay") {
            fit_overlay(w, state);
        }
    }
    close_if_left(w, state);
}

fn update_clock(ui: &AppWindow) {
    use chrono::{Datelike, Local, Timelike};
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
    ui.set_year_text(now.format("%Y").to_string().into());
    let days = if now.date_naive().leap_year() { 366 } else { 365 };
    ui.set_week_text(format!("week {}  ·  day {} of {days}", now.iso_week().week(), now.ordinal()).into());
    ui.set_day_frac((now.hour() * 60 + now.minute()) as f32 / 1440.0);
}

/// The Day arc card. Cheap, and the window only redraws when something it shows has changed.
fn update_sun(w: &Wins, state: &Shared) {
    let (city, h12, on) = {
        let cfg = &state.borrow().cfg;
        (cfg.city.clone(), cfg.clock_12h, visible(cfg, "arc"))
    };
    let found = sun::CITIES.iter().position(|c| c.0 == city);
    w.overlay.set_city_index(found.map_or(-1, |i| i as i32));
    if !on {
        return;
    }
    w.of("arc").set_sun(match found {
        None => SunDay::default(),
        Some(i) => {
            let (name, lat, lon) = sun::CITIES[i];
            // whole minutes, so the card is redrawn once a minute and not twice a second
            let now = chrono::Local::now();
            let d = sun::day(now - chrono::Duration::seconds(now.timestamp().rem_euclid(60)), lat, lon);
            let clock = |t: chrono::DateTime<chrono::Local>| t.format(if h12 { "%-I:%M" } else { "%H:%M" }).to_string().into();
            SunDay {
                city: name.to_lowercase().into(),
                rise: clock(d.rise),
                set: clock(d.set),
                left: d.left.into(),
                frac: d.frac,
                up: d.up,
            }
        }
    });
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
    use chrono::{Datelike, Duration as Days};
    let today = chrono::Local::now().date_naive();
    let month = |d: chrono::NaiveDate| d.format("%B").to_string().to_lowercase().into();
    let (first, cells) = month_grid(today, offset);
    ui.set_cal_title(month(first));
    ui.set_cal_year(first.format("%Y").to_string().into());
    ui.set_cal_days(model(cells));
    let monday = |d: chrono::NaiveDate| d - Days::days(d.weekday().num_days_from_monday() as i64);
    ui.set_cal_weeks(model((0..6).map(|i| (monday(first) + Days::weeks(i)).iso_week().week() as i32).collect()));
    ui.set_cal_today(Today {
        month: month(today),
        year: today.format("%Y").to_string().into(),
        week: today.iso_week().week() as i32,
        days: model(
            (0..7)
                .map(|i| monday(today) + Days::days(i))
                .map(|d| CalDay { text: d.day().to_string().into(), today: d == today, dim: d.month() != today.month() })
                .collect(),
        ),
        text: today.format("%A %d %b").to_string().to_lowercase().into(),
    });
}

// ---------------- the user's look ----------------

fn hex(v: u32) -> slint::Color {
    slint::Color::from_rgb_u8((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

fn parse_hex(s: &str) -> Option<slint::Color> {
    let v = u32::from_str_radix(s.strip_prefix('#')?, 16).ok()?;
    (s.len() == 7).then(|| hex(v))
}

/// What the picker in Settings draws for a look.
fn look_info(l: &look::Look) -> LookInfo {
    LookInfo {
        name: l.name.into(),
        blurb: l.blurb.into(),
        sky1: hex(l.sky[0].0),
        sky2: hex(l.sky[1].0),
        sky3: hex(l.sky[2].0),
        sky_mid: l.sky[1].1,
        g1: hex(l.g1),
        g2: hex(l.g2),
        g3: hex(l.g3),
        rim: hex(l.rim.0).with_alpha(l.rim.1),
        accent: hex(l.accent),
        glass: l.glass,
        corners: l.corners,
        glow: l.glow,
    }
}

fn prompt_of(name: &str) -> SharedString {
    let name = name.trim();
    format!("{}@os ~ %", if name.is_empty() { "tara" } else { name }).into()
}

fn apply_prefs(ui: &AppWindow, cfg: &Config) {
    let t = ui.global::<T>();
    let lk = look::by_name(&cfg.look);
    let base = lk.anchors();
    t.set_december(lk.name == "Ember");
    t.set_light(lk.light);
    t.set_base_body1(hex(base.body[0]));
    t.set_base_body2(hex(base.body[1]));
    t.set_base_body3(hex(base.body[2]));
    t.set_base_card(hex(base.card));
    t.set_base_panel(hex(base.panel));
    t.set_base_menu(hex(base.menu));
    t.set_base_sel(hex(base.sel));
    t.set_own_tint(lk.tint.is_some());
    t.set_look_tint(hex(lk.tint.unwrap_or(lk.accent)));
    t.set_ink(hex(lk.text));
    t.set_muted(hex(lk.text).with_alpha(lk.muted as f32 / 255.0));
    t.set_dim(hex(lk.text).with_alpha(lk.dim as f32 / 255.0));
    t.set_look_accent(hex(lk.accent));
    t.set_look_accent_text(hex(lk.accent_text));
    t.set_look_on_accent(hex(lk.on_accent));
    t.set_paper(hex(lk.paper));
    t.set_paper2(hex(lk.paper2));
    t.set_paper_ink(hex(lk.ink));
    t.set_accent(parse_hex(&cfg.accent).unwrap_or(hex(lk.accent)));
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
    cfg.accent = if c == t.get_look_accent() {
        String::new() // not the user's own, so it changes with the look
    } else {
        format!("#{:02x}{:02x}{:02x}", c.red(), c.green(), c.blue())
    };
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
const WIDGETS: [&str; 11] = ["find", "clock", "favs", "used", "cal", "screen", "note", "csage", "now", "arc", "folders"];

fn visible(cfg: &Config, id: &str) -> bool {
    match id {
        "find" => true,
        "csage" => cfg.csage,
        "now" | "arc" => cfg.widgets_on.iter().any(|w| w == id),
        // switched on but with no folder chosen there is nothing to show
        "folders" => cfg.widgets_on.iter().any(|w| w == id) && !folder_keys(cfg).is_empty(),
        _ => !cfg.widgets_off.iter().any(|w| w == id),
    }
}

/// Shows the widgets that are switched on and hides the rest.
fn show_widgets(w: &Wins, state: &Shared) {
    let cfg = state.borrow().cfg.clone();
    for id in WIDGETS {
        w.set_shown(id, visible(&cfg, id));
    }
    let ui = &w.overlay;
    ui.set_show_cal(visible(&cfg, "cal"));
    ui.set_show_note(visible(&cfg, "note"));
    ui.set_show_clock(visible(&cfg, "clock"));
    ui.set_show_favs(visible(&cfg, "favs"));
    ui.set_show_used(visible(&cfg, "used"));
    ui.set_show_screen(visible(&cfg, "screen"));
    ui.set_show_csage(visible(&cfg, "csage"));
    ui.set_show_arc(visible(&cfg, "arc"));
    ui.set_show_folders(cfg.widgets_on.iter().any(|w| w == "folders"));
    let now = visible(&cfg, "now");
    ui.set_show_now(now);
    w.of("now").set_show_now(now);
    media::set_on(w.of("now").as_weak(), now);
    update_sun(w, state);
}

/// The work area in logical pixels.
fn screen(w: &Wins, state: &Shared) -> (f32, f32) {
    let s = w.scale().max(0.5);
    let (_, _, width, height) = state.borrow().area;
    (width as f32 / s, height as f32 / s)
}

/// A widget's size on screen, in logical pixels.
fn size_of(w: &Wins, id: &str) -> (f32, f32) {
    let ui = w.of(id);
    let (size, zoom) = (ui.get_card_size(), ui.get_zoom());
    (ui.invoke_base_w(size) * zoom, ui.invoke_base_h(size) * zoom)
}

fn rect_of(w: &Wins, id: &str) -> Rect {
    let (x, y) = w.spots.borrow().get(id).copied().unwrap_or((0.0, 0.0));
    let (width, height) = size_of(w, id);
    Rect { x, y, w: width, h: height }
}

/// Room around a widget, inside its window, for its shadow. Matches `T.pad` in the UI.
const PAD: f32 = 16.0;

/// Gives a widget's window the size and place of the widget.
fn put_window(w: &Wins, state: &Shared, id: &str) {
    let mut r = rect_of(w, id);
    r = Rect { x: r.x - PAD, y: r.y - PAD, w: r.w + 2.0 * PAD, h: r.h + 2.0 * PAD };
    let s = w.scale();
    let (ax, ay, _, _) = state.borrow().area;
    let win = w.of(id).window();
    win.set_size(slint::PhysicalSize::new((r.w * s).round().max(1.0) as u32, (r.h * s).round().max(1.0) as u32));
    win.set_position(slint::PhysicalPosition::new(ax + (r.x * s).round() as i32, ay + (r.y * s).round() as i32));
}

fn move_to(w: &Wins, state: &Shared, id: &'static str, r: Rect) {
    w.spots.borrow_mut().insert(id, (r.x, r.y));
    put_window(w, state, id);
}

/// Puts every visible widget where the user left it, or in its starting spot.
fn place_widgets(w: &Wins, state: &Shared) {
    let (sw, sh) = screen(w, state);
    if sw < 100.0 || sh < 100.0 {
        return;
    }
    let cfg = state.borrow().cfg.clone();
    let mut items: Vec<layout::Item> = WIDGETS
        .iter()
        .filter(|id| visible(&cfg, id))
        .map(|id| layout::Item {
            id,
            sizes: sizes_of(w, id),
            size: cfg.card_sizes.get(*id).copied().unwrap_or(1).clamp(0, 2) as usize,
            zoom: cfg.widget_zoom.get(*id).copied().unwrap_or(1.0).clamp(layout::ZOOM.0, layout::ZOOM.1),
            own_size: cfg.widget_zoom.contains_key(*id),
            spot: cfg.widget_pos.get(*id).map(|(fx, fy)| (fx * sw, fy * sh)),
        })
        .collect();
    for (r, item) in layout::arrange(&mut items, sw, sh).into_iter().zip(&items) {
        let ui = w.of(item.id);
        ui.set_card_size(item.size as i32);
        ui.set_zoom(item.zoom);
        move_to(w, state, item.id, r);
    }
}

/// A widget's S, M and L at zoom 1.
fn sizes_of(w: &Wins, id: &str) -> [(f32, f32); 3] {
    let ui = w.of(id);
    [0, 1, 2].map(|i| (ui.invoke_base_w(i), ui.invoke_base_h(i)))
}

fn drag_begin(w: &Wins, id: &str) {
    // On Windows the system moves the window, which is as smooth as dragging any window.
    w.native_drag.set(platform::start_drag(native_handle(w.of(id))));
}

fn drag_move(w: &Wins, state: &Shared, id: &'static str, dx: f32, dy: f32) {
    if w.native_drag.get() {
        return;
    }
    let (sw, sh) = screen(w, state);
    let mut r = rect_of(w, id);
    r.x = (r.x + dx).clamp(0.0, (sw - r.w).max(0.0));
    r.y = (r.y + dy).clamp(0.0, (sh - r.h).max(0.0));
    move_to(w, state, id, r);
}

fn drag_end(w: &Wins, state: &Shared, id: &'static str) {
    if w.native_drag.replace(false) {
        let p = w.of(id).window().position();
        let s = w.scale();
        let (ax, ay, _, _) = state.borrow().area;
        w.spots.borrow_mut().insert(id, ((p.x - ax) as f32 / s + PAD, (p.y - ay) as f32 / s + PAD));
    }
    let (sw, sh) = screen(w, state);
    let cfg = state.borrow().cfg.clone();
    let taken: Vec<Rect> =
        WIDGETS.iter().filter(|o| **o != id && visible(&cfg, o)).map(|o| rect_of(w, o)).collect();
    let mut r = rect_of(w, id);
    r.x = (r.x / 8.0).round() * 8.0;
    r.y = (r.y / 8.0).round() * 8.0;
    let r = layout::nearest_free(r, &taken, sw, sh);
    move_to(w, state, id, r);
    let mut s = state.borrow_mut();
    s.cfg.widget_pos.insert(id.to_string(), (r.x / sw, r.y / sh));
    // Tara may have made it smaller to fit; it keeps that size now that it has its own spot
    s.cfg.card_sizes.insert(id.to_string(), w.of(id).get_card_size());
    s.cfg.widget_zoom.insert(id.to_string(), w.of(id).get_zoom());
    s.cfg.save();
}

/// The user is pulling a widget's corner and wants it `width` by `height`.
fn resize_to(w: &Wins, state: &Shared, id: &str, width: f32, height: f32) {
    let (sw, sh) = screen(w, state);
    let r = rect_of(w, id);
    let ui = w.of(id);
    let (size, zoom) = layout::pick_size(sizes_of(w, id), (width, height), (sw - r.x, sh - r.y));
    ui.set_card_size(size as i32);
    ui.set_zoom(zoom);
    put_window(w, state, id);
}

/// The widget being resized keeps its place. Any widget it grew into steps aside.
fn resize_end(w: &Wins, state: &Shared, id: &'static str) {
    let (sw, sh) = screen(w, state);
    let me = layout::nearest_free(rect_of(w, id), &[], sw, sh);
    move_to(w, state, id, me);
    let cfg = state.borrow().cfg.clone();
    let others: Vec<&'static str> = WIDGETS.iter().copied().filter(|o| *o != id && visible(&cfg, o)).collect();
    let (hit, clear): (Vec<&'static str>, Vec<&'static str>) =
        others.into_iter().partition(|o| layout::overlaps(&rect_of(w, o), &me));
    let mut taken: Vec<Rect> = clear.iter().map(|o| rect_of(w, o)).collect();
    taken.push(me);
    let mut placed = vec![(id, me)];
    for o in hit {
        let r = layout::nearest_free(rect_of(w, o), &taken, sw, sh);
        move_to(w, state, o, r);
        placed.push((o, r));
        taken.push(r);
    }
    let (size, zoom) = (w.of(id).get_card_size(), w.of(id).get_zoom());
    let mut s = state.borrow_mut();
    s.cfg.card_sizes.insert(id.to_string(), size);
    s.cfg.widget_zoom.insert(id.to_string(), zoom);
    for (o, r) in placed {
        s.cfg.widget_pos.insert(o.to_string(), (r.x / sw, r.y / sh));
    }
    s.cfg.save();
}

// ---------------- apps & groups ----------------

fn ingest(w: &Ui, state: &Shared, found: Vec<ScannedApp>, uses: HashMap<String, u32>) {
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
    refresh(w, state);
    show_screen_time(w, state);
    place_widgets(w, state);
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

/// The Most used card, in the order of the number it shows. Equal numbers keep the order of `by_use`.
fn most_used(s: &State) -> Vec<usize> {
    let mut v = by_use(s, |a| launches(&s.cfg, a) > 0);
    v.sort_by_key(|&i| std::cmp::Reverse(launches(&s.cfg, &s.apps[i])));
    v.truncate(8);
    v
}

fn favorite_indices(s: &State) -> Vec<usize> {
    s.cfg
        .favorites
        .iter()
        .filter_map(|n| s.apps.iter().position(|a| &a.name == n))
        .filter(|&i| !s.cfg.hidden.contains(&s.apps[i].name))
        .collect()
}

/// The most App folders there can be: three rows of two.
const MAX_FOLDERS: usize = 6;

/// The App folders to show. Skips a group that no longer exists, and anything past the limit.
fn folder_keys(cfg: &Config) -> Vec<String> {
    let groups = ordered_groups(cfg);
    let mut out: Vec<String> = Vec::new();
    for k in &cfg.folders {
        let known = match k.strip_prefix("g:") {
            Some(g) => groups.iter().any(|o| o == g),
            None => k == "foryou" || k == "fav",
        };
        if known && !out.contains(k) && out.len() < MAX_FOLDERS {
            out.push(k.clone());
        }
    }
    out
}

fn folder_name(cfg: &Config, key: &str) -> String {
    match key {
        "foryou" => "Suggestions".into(),
        "fav" => "Favorites".into(),
        k => display_name(cfg, k.strip_prefix("g:").unwrap_or(k)),
    }
}

/// The apps in a folder, best first. Hidden and uninstalled apps are never in it.
fn folder_apps(s: &State, key: &str) -> Vec<usize> {
    match key {
        "foryou" => by_use(s, |a| used(&s.cfg, a)),
        "fav" => favorite_indices(s), // the user's own order
        k => {
            let order = ordered_groups(&s.cfg);
            by_use(s, |a| k.strip_prefix("g:") == Some(&group_of(&s.cfg, a, &order)))
        }
    }
}

/// Switches a folder on (last in line) or off. At the limit, only off.
fn toggle_folder(cfg: &mut Config, key: &str) {
    cfg.folders = folder_keys(cfg);
    match cfg.folders.iter().position(|k| k == key) {
        Some(p) => drop(cfg.folders.remove(p)),
        None => {
            cfg.folders.push(key.to_string());
            cfg.folders = folder_keys(cfg); // drops one that is unknown or too many
        }
    }
}

fn delete_group(cfg: &mut Config, key: &str) -> bool {
    if !cfg.custom_groups.iter().any(|c| c == key) {
        return false;
    }
    cfg.custom_groups.retain(|c| c != key);
    cfg.overrides.retain(|_, v| v != key);
    cfg.group_order.retain(|o| o != key);
    cfg.folders.retain(|f| f.strip_prefix("g:") != Some(key));
    true
}

fn show_folders(w: &Wins, s: &State) {
    let cfg = &s.cfg;
    let keys = folder_keys(cfg);
    let apps: Vec<Vec<AppItem>> =
        keys.iter().map(|k| folder_apps(s, k).into_iter().take(7).map(|i| item(cfg, i, &s.apps[i])).collect()).collect();
    // left alone when nothing changed, so the keyboard stays where it is
    let have = w.folders.get().map(|ui| ui.get_folders()).unwrap_or_default();
    let unchanged = have.row_count() == keys.len()
        && have.iter().zip(keys.iter().zip(&apps)).all(|(h, (k, a))| h.key == k.as_str() && h.name == folder_name(cfg, k).as_str() && same(&h.apps, a));
    if let (Some(ui), false) = (w.folders.get(), unchanged) {
        ui.set_folders(model(
            keys.iter()
                .zip(apps)
                .map(|(k, a)| Folder { key: k.into(), name: folder_name(cfg, k).into(), apps: model(a) })
                .collect(),
        ));
    }

    // the picker in Settings. Tara's own groups are only offered when they have apps
    let groups = ordered_groups(cfg).into_iter().map(|g| format!("g:{g}"));
    let choices: Vec<FolderChoice> = ["foryou".to_string(), "fav".to_string()]
        .into_iter()
        .chain(groups)
        .map(|k| (keys.contains(&k), k))
        .filter(|(on, k)| {
            let own = k.strip_prefix("g:").is_none_or(|g| cfg.custom_groups.iter().any(|c| c == g));
            *on || own || !folder_apps(s, k).is_empty()
        })
        .map(|(on, k)| FolderChoice { name: folder_name(cfg, &k).into(), key: k.into(), on })
        .collect();
    let ui = &w.overlay;
    ui.set_folder_choices(model(choices));
    ui.set_folders_chosen(keys.len() as i32);
    ui.set_folders_most(MAX_FOLDERS as i32);
}

/// Rebuilds every list the UI shows from the apps and settings.
fn refresh(w: &Wins, state: &Shared) {
    let ui = &w.overlay;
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

    // widgets; each card shows as many as its size has room for
    let favs = favorite_indices(&s);
    w.of("favs").set_fav_count(favs.len() as i32);
    w.of("favs").set_favorites(model(favs.iter().take(15).map(|&i| item(cfg, i, &s.apps[i])).collect()));

    let top = most_used(&s);
    let most = top.iter().map(|&i| launches(cfg, &s.apps[i])).max().unwrap_or(1).max(1);
    w.of("used").set_used_rows(model(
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

    show_folders(w, &s);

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
    ui.set_tab_at(tabs.iter().position(|t| t.key == s.tab.as_str()).unwrap_or(0) as i32);
    ui.set_tabs(model(tabs));
    ui.set_tab_key(s.tab.clone().into());

    // drawer main column
    let view = match s.tab.as_str() {
        "customize" => 1,
        "settings" if query.is_empty() => 2,
        "about" if query.is_empty() => 3,
        _ => 0,
    };
    let (title, sub, empty, list): (String, String, &str, Vec<usize>) = if view == 1 {
        ("CUSTOMIZE".into(), String::new(), "", Vec::new())
    } else if view == 2 {
        ("SETTINGS".into(), String::new(), "", Vec::new())
    } else if view == 3 {
        ("ABOUT TARA".into(), String::new(), "", Vec::new())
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

fn save_and_refresh(w: &Ui, state: &Shared) {
    state.borrow().cfg.save();
    refresh(w, state);
    place_widgets(w, state);
}

fn select_tab(w: &Ui, state: &Shared, key: &str) {
    let ui = &w.overlay;
    state.borrow_mut().tab = key.to_string();
    ui.set_query(SharedString::new());
    ui.set_sel(0);
    refresh(w, state);
    ui.set_tab_serial(ui.get_tab_serial().wrapping_add(1));
    ui.invoke_focus_input();
}

fn open_drawer(w: &Ui, state: &Shared, tab: &str) {
    let ui = &w.overlay;
    // Alt+Space closes it when it's in front; so does a second click on the search bar
    if ui.get_drawer_open() && (tab == "" || (tab == "toggle" && platform::is_foreground(native_handle(ui)))) {
        close_drawer(w);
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
    ui.set_menu_open(false);
    w.menu_at.set(None);
    show_overlay(w, state);
    ui.set_drawer_open(true);
    select_tab(w, state, &key);
}

fn close_drawer(w: &Ui) {
    let ui = &w.overlay;
    // moving focus off a half-typed group name is what saves it
    ui.invoke_release_focus();
    ui.set_menu_open(false);
    ui.set_drawer_open(false);
    hide_overlay_when_idle(w);
}

/// A right-click on an app in a widget: the overlay shows the menu at that spot.
fn open_menu_for(w: &Ui, state: &Shared, id: &str, app: i32, x: f32, y: f32) {
    let found = {
        let s = state.borrow();
        s.apps.get(app as usize).map(|a| item(&s.cfg, app as usize, a))
    };
    let Some(found) = found else { return };
    let r = rect_of(w, id);
    let ui = &w.overlay;
    let (_, _, aw, ah) = state.borrow().area;
    let s = w.scale();
    ui.set_area_w(aw as f32 / s);
    ui.set_area_h(ah as f32 / s);
    // x and y are measured from the corner of the widget's window
    let keep_in = |v: f32, size: f32, room: f32| v.clamp(8.0, (room - size - 8.0).max(8.0));
    w.menu_at.set(Some((keep_in(r.x - PAD + x, ui.get_menu_w(), aw as f32 / s), keep_in(r.y - PAD + y, ui.get_menu_h(), ah as f32 / s))));
    ui.set_drawer_open(false);
    show_overlay(w, state);
    ui.set_menu_app(found);
    ui.set_menu_open(true);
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
        for f in cfg.folders.iter_mut().filter(|f| f.strip_prefix("g:") == Some(key)) {
            *f = format!("g:{text}");
        }
        Some(text.to_string())
    } else {
        cfg.renames.insert(key.to_string(), text.to_string());
        Some(key.to_string())
    }
}

fn wire_callbacks(w: &Ui, state: &Shared) {
    for (id, ui) in w.all() {
        wire_window(w, state, id, ui);
    }
}

fn wire_window(wins: &Ui, state: &Shared, id: &'static str, ui: &AppWindow) {
    macro_rules! on {
        ($setter:ident, |$w:ident, $st:ident $(, $arg:ident : $ty:ty)*| $body:block) => {{
            let weak = Rc::downgrade(wins);
            let $st = state.clone();
            ui.$setter(move |$($arg),*| {
                #[allow(unused_variables)]
                let Some($w) = weak.upgrade() else { return };
                #[allow(unused_variables)]
                let $st = &$st;
                $body
            });
        }};
    }

    on!(on_drag_begin, |w, st| {
        drag_begin(&w, id);
    });
    on!(on_drag_move, |w, st, dx: f32, dy: f32| {
        drag_move(&w, st, id, dx, dy);
    });
    on!(on_drag_end, |w, st| {
        drag_end(&w, st, id);
    });
    on!(on_resize_to, |w, st, width: f32, height: f32| {
        resize_to(&w, st, id, width, height);
    });
    on!(on_media_control, |w, _st, what: i32| {
        media::control(what);
    });
    on!(on_set_city, |w, st, i: i32| {
        let Some((name, ..)) = sun::CITIES.get(i as usize) else { return };
        st.borrow_mut().cfg.city = name.to_string();
        st.borrow().cfg.save();
        update_sun(&w, st);
    });
    on!(on_resize_end, |w, st| {
        resize_end(&w, st, id);
    });
    on!(on_menu_requested, |w, st, app: i32, x: f32, y: f32| {
        open_menu_for(&w, st, id, app, x, y);
    });
    on!(on_overlay_changed, |w, st| {
        if id == "overlay" && !w.overlay.get_drawer_open() && !w.overlay.get_menu_open() {
            hide_overlay_when_idle(&w);
        }
    });
    on!(on_intro_changed, |w, st| {
        if id != "overlay" {
            return;
        }
        let step = w.overlay.get_intro();
        if step >= 2 {
            for (_, ui) in w.widgets() {
                ui.set_arrived(true);
            }
        }
        if step >= 3 {
            hide_overlay_when_idle(&w);
        }
    });
    on!(on_query_edited, |w, st, _q: SharedString| {
        w.overlay.set_sel(0);
        refresh(&w, st);
        w.overlay.set_tab_serial(w.overlay.get_tab_serial().wrapping_add(1));
    });
    on!(on_open_drawer, |w, st, tab: SharedString| {
        open_drawer(&w, st, &tab);
    });
    on!(on_close_drawer, |w, st| {
        close_drawer(&w);
    });
    on!(on_select_tab, |w, st, key: SharedString| {
        select_tab(&w, st, &key);
    });
    on!(on_launch, |w, st, idx: i32| {
        let Some((app_id, name)) = st.borrow().apps.get(idx as usize).map(|a| (a.id.clone(), a.name.clone())) else { return };
        platform::launch(&app_id);
        st.borrow_mut().cfg.record_launch(&name);
        st.borrow().cfg.save();
        if w.is_shown("overlay") {
            close_drawer(&w);
        }
        // let the click finish before the lists under it are rebuilt
        let (weak, st) = (Rc::downgrade(&w), st.clone());
        slint::Timer::single_shot(Duration::from_millis(500), move || {
            if let Some(w) = weak.upgrade() {
                refresh(&w, &st);
                place_widgets(&w, &st);
            }
        });
    });
    on!(on_toggle_fav, |w, st, idx: i32| {
        {
            let mut s = st.borrow_mut();
            let Some(name) = s.apps.get(idx as usize).map(|a| a.name.clone()) else { return };
            if let Some(p) = s.cfg.favorites.iter().position(|f| f == &name) {
                s.cfg.favorites.remove(p);
            } else {
                s.cfg.favorites.push(name);
            }
        }
        save_and_refresh(&w, st);
    });
    on!(on_toggle_hidden, |w, st, idx: i32| {
        {
            let mut s = st.borrow_mut();
            let Some(name) = s.apps.get(idx as usize).map(|a| a.name.clone()) else { return };
            if let Some(p) = s.cfg.hidden.iter().position(|h| h == &name) {
                s.cfg.hidden.remove(p);
            } else {
                s.cfg.hidden.push(name);
            }
        }
        save_and_refresh(&w, st);
    });
    on!(on_move_app, |w, st, idx: i32, key: SharedString| {
        {
            let mut s = st.borrow_mut();
            let Some(name) = s.apps.get(idx as usize).map(|a| a.name.clone()) else { return };
            if !ordered_groups(&s.cfg).iter().any(|g| g == key.as_str()) {
                return;
            }
            s.cfg.overrides.insert(name, key.to_string());
        }
        save_and_refresh(&w, st);
    });
    on!(on_group_rename, |w, st, key: SharedString, text: SharedString| {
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
        let (weak, st) = (Rc::downgrade(&w), st.clone());
        slint::Timer::single_shot(Duration::ZERO, move || {
            if let Some(w) = weak.upgrade() {
                save_and_refresh(&w, &st);
            }
        });
    });
    on!(on_group_new, |w, st| {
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
        save_and_refresh(&w, st);
    });
    on!(on_group_delete, |w, st, key: SharedString| {
        if !delete_group(&mut st.borrow_mut().cfg, &key) {
            return;
        }
        widgets_changed(&w, st); // it may have been the last App folder
    });
    on!(on_group_move, |w, st, key: SharedString, dir: i32| {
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
        save_and_refresh(&w, st);
    });
    on!(on_prefs_live, |w, st| {
        // a slider is moving in Settings: preview on the widgets, save when it's let go
        let mut preview = st.borrow().cfg.clone();
        read_prefs(&w.overlay, &mut preview);
        for (_, ui) in w.widgets() {
            apply_prefs(ui, &preview);
        }
    });
    on!(on_prefs_changed, |w, st| {
        read_prefs(&w.overlay, &mut st.borrow_mut().cfg);
        let cfg = st.borrow().cfg.clone();
        for (_, ui) in w.widgets() {
            apply_prefs(ui, &cfg);
        }
        let clock = w.of("clock");
        clock.set_time_text(SharedString::new());
        update_clock(clock);
        save_and_refresh(&w, st);
    });
    on!(on_cal_shift, |w, st, by: i32| {
        let offset = {
            let mut s = st.borrow_mut();
            s.cal_offset = if by == 0 { 0 } else { (s.cal_offset + by).clamp(-1200, 1200) };
            s.cal_offset
        };
        update_calendar(w.of("cal"), offset);
    });
    on!(on_note_edited, |w, st, text: SharedString| {
        st.borrow_mut().cfg.note = text.to_string();
        save_soon(st);
    });
    on!(on_name_edited, |w, st, text: SharedString| {
        st.borrow_mut().cfg.prompt_name = text.to_string();
        for (_, ui) in w.all() {
            ui.global::<T>().set_prompt(prompt_of(&text));
        }
        save_soon(st);
    });
    on!(on_set_look, |w, st, i: i32| {
        let Some((name, _)) = look::LOOKS.get(i as usize) else { return };
        {
            let mut s = st.borrow_mut();
            s.cfg.set_look(name);
            s.cfg.save();
        }
        let cfg = st.borrow().cfg.clone();
        for (_, ui) in w.all() {
            apply_prefs(ui, &cfg);
        }
    w.overlay.set_look_index(i);
    });
    on!(on_set_icons, |w, st, v: i32| {
        for (_, ui) in w.all() {
            ui.global::<T>().set_icon_style(v);
        }
        st.borrow_mut().cfg.icon_style = v;
        st.borrow().cfg.save();
    });
    on!(on_set_motion, |w, st, v: i32| {
        for (_, ui) in w.all() {
            ui.global::<T>().set_motion(v);
        }
        st.borrow_mut().cfg.motion = v;
        st.borrow().cfg.save();
    });
    on!(on_toggle_widget, |w, st, widget: SharedString| {
        {
            let mut s = st.borrow_mut();
            if widget == "csage" {
                s.cfg.csage = !s.cfg.csage;
            } else if matches!(widget.as_str(), "now" | "arc" | "folders") {
                let on = &mut s.cfg.widgets_on;
                match on.iter().position(|o| o == widget.as_str()) {
                    Some(p) => drop(on.remove(p)),
                    None => on.push(widget.to_string()),
                }
            } else if let Some(p) = s.cfg.widgets_off.iter().position(|o| o == widget.as_str()) {
                s.cfg.widgets_off.remove(p);
            } else {
                s.cfg.widgets_off.push(widget.to_string());
            }
        }
        read_csage(&w, st);
        widgets_changed(&w, st);
    });
    on!(on_toggle_folder, |w, st, key: SharedString| {
        toggle_folder(&mut st.borrow_mut().cfg, &key);
        widgets_changed(&w, st);
    });
    on!(on_toggle_startup, |w, _st| {
        platform::set_starts_with_windows(!platform::starts_with_windows());
        // what Windows says now, so the switch never claims something that didn't work
        w.overlay.set_startup(platform::starts_with_windows());
    });
    on!(on_clear_screen_time, |w, st| {
        let cleared = st.borrow_mut().screen.clear();
        show_screen_time(&w, st);
        if !cleared {
            platform::message("Your screen time could not be deleted, because another program is using the file. Close that program and try again.");
        }
    });
    on!(on_reset_widgets, |w, st| {
        {
            let mut s = st.borrow_mut();
            s.cfg.widget_pos.clear();
            s.cfg.widget_zoom.clear();
            s.cfg.card_sizes.clear();
        }
        save_and_refresh(&w, st);
    });
    on!(on_replay, |w, st| {
        close_drawer(&w);
        for (_, ui) in w.widgets() {
            ui.set_arrived(false);
        }
        w.overlay.set_frame(0);
        w.menu_at.set(None);
        w.overlay.set_intro(1);
        show_overlay(&w, st);
    });
    on!(on_quit, |w, st| {
        st.borrow().cfg.save();
        st.borrow().screen.save();
        let _ = slint::quit_event_loop();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tara's state with these apps installed: name, and how often Windows says it was opened.
    fn state_of(cfg: Config, apps: &[(&str, u32)]) -> State {
        State {
            apps: apps
                .iter()
                .map(|(name, os_uses)| App {
                    name: name.to_string(),
                    id: String::new(),
                    auto_cat: 0,
                    tint: [0; 3],
                    image: Image::default(),
                    full: false,
                    tags: String::new(),
                    os_uses: *os_uses,
                })
                .collect(),
            cfg,
            scanned: true,
            tab: "all".into(),
            area: (0, 0, 0, 0),
            opened_at: Instant::now(),
            cal_offset: 0,
            groups: Rc::default(),
            screen: Default::default(),
            csage: Default::default(),
        }
    }

    fn in_folder(s: &State, key: &str) -> Vec<String> {
        folder_apps(s, key).into_iter().map(|i| s.apps[i].name.clone()).collect()
    }

    /// A group of the user's own with two apps in it, shown as a folder.
    fn with_lab() -> Config {
        let mut cfg = Config::default();
        cfg.custom_groups.push("Lab".into());
        for a in ["Mail", "Maps"] {
            cfg.overrides.insert(a.into(), "Lab".into());
        }
        cfg.folders = vec!["foryou".into(), "g:Lab".into()];
        cfg.widgets_on.push("folders".into());
        cfg
    }

    #[test]
    fn folders_are_off_until_switched_on() {
        assert!(!visible(&Config::default(), "folders"));
        let mut cfg = with_lab();
        assert!(visible(&cfg, "folders"));
        cfg.folders.clear(); // on, but none chosen
        assert!(!visible(&cfg, "folders"));
    }

    #[test]
    fn folders_follow_a_renamed_group() {
        let mut cfg = with_lab();
        rename_group(&mut cfg, "Lab", "Project").unwrap();
        assert_eq!(folder_keys(&cfg), ["foryou", "g:Project"]);
        assert_eq!(in_folder(&state_of(cfg, &[("Mail", 1), ("Maps", 5)]), "g:Project"), ["Maps", "Mail"]);
        // Tara's own groups keep their key and only change their name
        let mut cfg = Config { folders: vec!["g:Games".into()], ..Config::default() };
        rename_group(&mut cfg, "Games", "Fun").unwrap();
        assert_eq!((folder_keys(&cfg), folder_name(&cfg, "g:Games")), (vec!["g:Games".to_string()], "Fun".to_string()));
    }

    #[test]
    fn a_deleted_group_takes_its_folder_along() {
        let mut cfg = with_lab();
        assert!(delete_group(&mut cfg, "Lab"));
        assert_eq!(cfg.folders, ["foryou"]);
        // a new group of the same name is not put back on the desktop
        cfg.custom_groups.push("Lab".into());
        assert_eq!(folder_keys(&cfg), ["foryou"]);
        assert!(!delete_group(&mut cfg, "Games")); // one of Tara's own stays
    }

    #[test]
    fn hidden_and_uninstalled_apps_leave_their_folders() {
        let mut cfg = with_lab();
        cfg.favorites = vec!["Notes".into(), "Gone".into(), "Mail".into(), "Maps".into()];
        cfg.hidden.push("Maps".into());
        let s = state_of(cfg, &[("Mail", 1), ("Maps", 5), ("Notes", 9)]);
        assert_eq!(in_folder(&s, "g:Lab"), ["Mail"]);
        assert_eq!(in_folder(&s, "foryou"), ["Notes", "Mail"]);
        assert_eq!(in_folder(&s, "fav"), ["Notes", "Mail"]); // the user's order
        // an emptied folder stays where the user put it
        let s = state_of(with_lab(), &[("Notes", 9)]);
        assert!(in_folder(&s, "g:Lab").is_empty());
        assert_eq!(folder_keys(&s.cfg), ["foryou", "g:Lab"]);
    }

    #[test]
    fn there_is_a_limit_to_folders() {
        let mut cfg = Config::default();
        for g in categorize::all_names() {
            toggle_folder(&mut cfg, &format!("g:{g}"));
        }
        assert_eq!(cfg.folders.len(), MAX_FOLDERS);
        toggle_folder(&mut cfg, "foryou");
        assert_eq!(cfg.folders[0], "fav");
        toggle_folder(&mut cfg, "g:No such group");
        assert_eq!(cfg.folders.len(), MAX_FOLDERS - 1);
        // a file edited by hand
        cfg.folders = ["fav", "fav", "junk", "g:No such group", "foryou"].map(String::from).to_vec();
        assert_eq!(folder_keys(&cfg), ["fav", "foryou"]);
    }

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
    fn most_used_is_in_the_order_of_its_numbers() {
        // what Windows counted, what Tara counted just now
        let counts = [("Files", 1, 2), ("Mail", 6, 0), ("Maps", 4, 1), ("Notes", 0, 5), ("Unused", 0, 0), ("Web", 0, 4)];
        let mut cfg = Config::default();
        for (name, _, here) in counts.iter().filter(|c| c.2 > 0) {
            cfg.usage.insert(name.to_string(), (*here, config::now_secs()));
        }
        let s = state_of(cfg, &counts.map(|(name, os_uses, _)| (name, os_uses)));
        let shown: Vec<_> = most_used(&s).iter().map(|&i| (s.apps[i].name.as_str(), launches(&s.cfg, &s.apps[i]))).collect();
        // Notes and Maps both have 5; the one opened from Tara lately comes first
        assert_eq!(shown, [("Mail", 6), ("Notes", 5), ("Maps", 5), ("Web", 4), ("Files", 3)]);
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

    /// A made-up app icon: a shape on a coloured square, or the shape alone. Goes through the
    /// same clean-up as a real one.
    fn made_up_icon(kind: usize) -> (Image, bool, [u8; 3]) {
        const N: u32 = 128;
        let (top, bottom, plate) = [
            ([0x6a, 0x5c, 0xff], [0x35, 0x2a, 0xb8], true),
            ([0x48, 0xc7, 0x7e], [0x15, 0x7a, 0x4a], true),
            ([0xff, 0xa6, 0x3d], [0xe0, 0x5f, 0x12], true),
            ([0x4f, 0xb4, 0xff], [0x12, 0x62, 0xc9], true),
            ([0xff, 0xc8, 0x3a], [0xff, 0x8f, 0x2a], false),
            ([0xff, 0x6f, 0x9c], [0xc9, 0x2a, 0x66], true),
            ([0x3a, 0xd0, 0xc8], [0x14, 0x86, 0x94], false),
        ][kind % 7];
        let shape = |x: f32, y: f32| match kind % 7 {
            0 => (0.24..0.34).contains(&x.hypot(y)) || (x - 0.24).hypot(y + 0.24) < 0.09,
            1 => (x - 0.16).hypot(y - 0.16) < 0.42 && (x + 0.16).hypot(y + 0.16) < 0.42,
            2 => y < 0.28 && [(-0.2, 0.0), (0.0, -0.26), (0.2, -0.12)].iter().any(|(c, t)| (x - c).abs() < 0.07 && y > *t),
            3 => x.abs() * 1.35 + y.abs() < 0.36,
            4 => x.hypot(y) < 0.30 + 0.16 * (5.0 * x.atan2(-y)).cos(),
            5 => (x.abs() - 0.13).hypot(y + 0.08) < 0.17 || (y > -0.06 && x.abs() + y * 0.95 < 0.29),
            _ => x.abs().max(y.abs()) < 0.44 && x.abs() > 0.04 && y.abs() > 0.04,
        };
        let mut px = Vec::new();
        for i in 0..N * N {
            let (x, y) = ((i % N) as f32, (i / N) as f32);
            let hit = (0..16).filter(|k| shape((x + (k % 4) as f32 / 4.0) / N as f32 - 0.5, (y + (k / 4) as f32 / 4.0) / N as f32 - 0.5)).count();
            let (cover, f) = (hit as f32 / 16.0, y / N as f32);
            for c in 0..3 {
                let back = top[c] as f32 + (bottom[c] as f32 - top[c] as f32) * f;
                px.push((if plate { back + (255.0 - back) * cover } else { back * cover }) as u8);
            }
            px.push(if plate { 255 } else { (cover * 255.0) as u8 });
        }
        let p = icons::prepare(&platform::IconPixels { w: N, h: N, rgba_premul: px }).unwrap();
        (Image::from_rgba8_premultiplied(SharedPixelBuffer::clone_from_slice(&p.rgba_premul, p.w, p.h)), p.full, p.tint)
    }

    /// App folders in memory: no window and no graphics card, only made-up apps.
    /// With TARA_PICTURES=<folder> it also saves a picture of each look.
    #[test]
    fn folders_open_apps_and_the_drawer_and_drag_as_one() {
        use slint::platform::{PointerEventButton, WindowEvent::*};
        use slint::platform::software_renderer::{MinimalSoftwareWindow, PremultipliedRgbaColor, RepaintBufferType};
        use slint::platform::{Platform, WindowAdapter};
        struct Memory(Rc<MinimalSoftwareWindow>);
        impl Platform for Memory {
            fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
                Ok(self.0.clone())
            }
        }
        const SCALE: f32 = 2.0;
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        slint::platform::set_platform(Box::new(Memory(window.clone()))).unwrap();
        window.dispatch_event(ScaleFactorChanged { scale_factor: SCALE });
        let ui = AppWindow::new().unwrap();
        ui.set_mode("folders".into());
        ui.global::<T>().set_still(true);
        ui.show().unwrap();

        let names = ["Orbit", "Fern", "Tally", "Kite", "Comet", "Pebble", "Mosaic"];
        let folder = |name: &str, first: usize, count: usize| Folder {
            key: "fav".into(),
            name: name.into(),
            apps: model(
                (first..first + count)
                    .map(|i| {
                        let (icon, full, [r, g, b]) = made_up_icon(i);
                        AppItem { name: names[i % 7].into(), icon, full, tint: slint::Color::from_rgb_u8(r, g, b), id: i as i32, ..Default::default() }
                    })
                    .collect(),
            ),
        };
        let sets = [
            ("full-3-many-long", vec![folder("Suggestions", 0, 4), folder("Favorites", 4, 3), folder("Study", 1, 7), folder("Semester 6 project and lab work", 3, 5)]),
            ("one-two", vec![folder("Design", 5, 1), folder("Music", 2, 2)]),
            ("empty", vec![folder("New group", 0, 0)]),
        ];
        let size = || {
            let (w, h) = (ui.invoke_base_w(1) + 2.0 * PAD, ui.invoke_base_h(1) + 2.0 * PAD);
            window.set_size(slint::PhysicalSize::new((w * SCALE) as u32, (h * SCALE) as u32));
            slint::platform::update_timers_and_animations();
        };

        // what the clicks do, at points inside the glass (logical pixels)
        let log: Rc<RefCell<Vec<String>>> = Rc::default();
        let l = log.clone();
        ui.on_launch(move |id| l.borrow_mut().push(format!("open {id}")));
        let l = log.clone();
        ui.on_open_drawer(move |tab| l.borrow_mut().push(format!("drawer {tab}")));
        let l = log.clone();
        ui.on_menu_requested(move |id, _, _| l.borrow_mut().push(format!("menu {id}")));
        let l = log.clone();
        ui.on_drag_begin(move || l.borrow_mut().push("drag".into()));
        let l = log.clone();
        ui.on_drag_end(move || l.borrow_mut().push("drop".into()));
        let at = |x: f32, y: f32| slint::LogicalPosition::new(x + PAD, y + PAD);
        let click = |x, y, button| {
            window.dispatch_event(PointerMoved { position: at(x, y) });
            window.dispatch_event(PointerPressed { position: at(x, y), button });
            window.dispatch_event(PointerReleased { position: at(x, y), button });
        };
        ui.set_folders(model(sets[0].1.clone()));
        size();
        let (left, right) = (PointerEventButton::Left, PointerEventButton::Right);
        click(50.0, 50.0, left); // the first folder's first app
        click(50.0, 50.0, right);
        click(128.0, 128.0, left); // its fourth: four apps, so no small icons
        click(194.0 + 128.0, 128.0, left); // an empty spot
        click(128.0, 216.0 + 128.0, left); // the small icons of the third folder
        window.dispatch_event(PointerMoved { position: at(186.0, 90.0) }); // the gap between two folders
        window.dispatch_event(PointerPressed { position: at(186.0, 90.0), button: left });
        window.dispatch_event(PointerMoved { position: at(200.0, 110.0) });
        window.dispatch_event(PointerReleased { position: at(200.0, 110.0), button: left });
        assert_eq!(*log.borrow(), ["open 0", "menu 0", "open 3", "drawer fav", "drag", "drop"]);
        window.dispatch_event(PointerExited);

        // the small icons open their own group, whatever kind of folder it is
        log.borrow_mut().clear();
        let keyed = |key: &str, first| Folder { key: key.into(), ..folder(key, first, 7) };
        ui.set_folders(model(vec![keyed("foryou", 0), keyed("fav", 1), keyed("g:Study", 2)]));
        size();
        click(128.0, 128.0, left);
        click(194.0 + 128.0, 128.0, left);
        click(128.0, 216.0 + 128.0, left);
        assert_eq!(*log.borrow(), ["drawer foryou", "drawer fav", "drawer g:Study"]);
        window.dispatch_event(PointerExited);
        ui.set_folders(model(sets[0].1.clone()));
        size();

        // and the keyboard: Tab goes from icon to icon, Enter opens
        log.borrow_mut().clear();
        let key = |k: slint::SharedString| {
            window.dispatch_event(KeyPressed { text: k.clone() });
            window.dispatch_event(KeyReleased { text: k });
            slint::platform::update_timers_and_animations();
        };
        let (tab, enter) = (|| slint::platform::Key::Tab.into(), || slint::platform::Key::Return.into());
        window.dispatch_event(WindowActiveChanged(true));
        for _ in 0..2 {
            key(tab());
        }
        key(enter());
        for _ in 0..9 {
            key(tab()); // past the 4 and the 3 of the first folders, to "show all" of the third
        }
        key(enter());
        assert_eq!(*log.borrow(), ["open 1", "drawer fav"]);

        // The names have no glass behind them, only whatever wallpaper there is. On white, the
        // worst one, what touches the letters must still be dark enough to read them.
        let draw = || {
            let slint::PhysicalSize { width: pw, height: ph, .. } = window.size();
            let mut px = vec![PremultipliedRgbaColor::default(); (pw * ph) as usize];
            window.request_redraw();
            assert!(window.draw_if_needed(|r| {
                r.render(&mut px, pw as usize);
            }));
            (px, pw as usize)
        };
        let (px, pw) = draw();
        let rows = ((PAD + 186.0) * SCALE) as usize..((PAD + 202.0) * SCALE) as usize;
        let letter = |i: usize| px[i].red > 250;
        let (mut sum, mut n) = (0.0, 0.0);
        for i in rows.flat_map(|y| y * pw + 3..(y + 1) * pw - 3) {
            let clear = [i - 1, i, i + 1, i - pw, i + pw].iter().all(|&j| px[j].red < 8);
            let beside = [i - 3, i + 3, i - 3 * pw, i + 3 * pw].iter().any(|&j| letter(j));
            if clear && beside {
                let v = (255 - px[i].alpha) as f32 / 255.0; // white showing through
                sum += if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
                n += 1.0;
            }
        }
        let contrast = 1.05 / (sum / n + 0.05);
        assert!(n > 200.0 && contrast >= 4.5, "names on white: {contrast:.2} over {n} pixels");

        let Some(out) = std::env::var_os("TARA_PICTURES").map(std::path::PathBuf::from) else { return };
        let save = |name: &str, px: &[PremultipliedRgbaColor], pw: u32, back: &dyn Fn(u32, u32) -> [f32; 3]| {
            let rgb: Vec<u8> = px
                .iter()
                .enumerate()
                .flat_map(|(i, p)| {
                    let b = back(i as u32 % pw, i as u32 / pw);
                    let over = |c: u8, b: f32| (c as f32 + b * (255 - p.alpha) as f32 / 255.0).min(255.0) as u8;
                    [over(p.red, b[0]), over(p.green, b[1]), over(p.blue, b[2])]
                })
                .collect();
            image::save_buffer(out.join(format!("{name}.png")), &rgb, pw, px.len() as u32 / pw, image::ColorType::Rgb8).unwrap();
        };
        // the name of the icon that has the keyboard, and its ring
        let (px, pw) = draw();
        save("ember-keyboard", &px, pw as u32, &|_, _| [0.0; 3]);
        // every look on a light, a dark and a busy wallpaper, at 100% scaling
        window.dispatch_event(ScaleFactorChanged { scale_factor: 1.0 });
        ui.set_folders(model(sets[0].1[2..].to_vec()));
        window.set_size(slint::PhysicalSize::new(404, 236));
        for (id, l) in look::LOOKS.iter() {
            apply_prefs(&ui, &Config { look: id.to_string(), glass: l.glass, corners: l.corners, glow: l.glow, ..Config::default() });
            slint::platform::update_timers_and_animations();
            let (px, pw) = draw();
            save(&format!("names-{id}-light"), &px, pw as u32, &|_, _| [255.0; 3]);
            save(&format!("names-{id}-dark"), &px, pw as u32, &|_, _| [12.0; 3]);
            save(&format!("names-{id}-busy"), &px, pw as u32, &|x, y| {
                let k = (x / 5 * 7 + y / 4 * 13 + (x / 9) * (y / 7)) % 9;
                [[250.0, 250.0, 245.0], [30.0, 90.0, 40.0], [240.0, 190.0, 60.0]][(k % 3) as usize].map(|c: f32| c * (1.0 - k as f32 * 0.05))
            });
        }
        window.dispatch_event(ScaleFactorChanged { scale_factor: SCALE });
        for look in ["ember", "dawn", "paper"] {
            let l = look::by_name(look);
            let cfg = Config { look: look.into(), glass: l.glass, corners: l.corners, glow: l.glow, ..Config::default() };
            apply_prefs(&ui, &cfg);
            for (set, folders) in &sets {
                ui.set_folders(model(folders.clone()));
                size();
                let (px, pw) = draw();
                let (pw, ph) = (pw as u32, (px.len() / pw) as u32);
                let sky = |y: f32| {
                    let [a, b, c] = l.sky;
                    let (from, to) = if y < b.1 { (a, b) } else { (b, c) };
                    let f = (y - from.1) / (to.1 - from.1).max(0.001);
                    [16, 8, 0].map(|s| {
                        let (p, q) = ((from.0 >> s & 255) as f32, (to.0 >> s & 255) as f32);
                        p + (q - p) * f
                    })
                };
                save(&format!("{look}-{set}"), &px, pw, &|_, y| sky(y as f32 / ph as f32));
            }
        }
        // the picker in Settings
        ui.set_mode("overlay".into());
        ui.set_looks(model(look::LOOKS.iter().map(|(_, l)| look_info(l)).collect()));
        ui.set_area_w(1100.0);
        ui.set_area_h(700.0);
        ui.global::<T>().set_motion(2); // no opening animation
        ui.set_drawer_open(true);
        ui.set_drawer_go(true);
        ui.set_view(2);
        ui.set_drawer_title("SETTINGS".into());
        ui.set_show_folders(true);
        ui.set_folders_most(MAX_FOLDERS as i32);
        ui.set_folders_chosen(MAX_FOLDERS as i32);
        let names = ["Suggestions", "Favorites", "Study", "Semester 6 project and lab work", "Games", "Design", "Music", "Work", "New group"];
        ui.set_folder_choices(model(names.iter().enumerate().map(|(i, n)| FolderChoice { key: (*n).into(), name: (*n).into(), on: i < MAX_FOLDERS }).collect()));
        window.set_size(slint::PhysicalSize::new(1100 * SCALE as u32, 700 * SCALE as u32));
        for look in ["ember", "paper"] {
            let l = look::by_name(look);
            apply_prefs(&ui, &Config { look: look.into(), glass: l.glass, corners: l.corners, glow: l.glow, ..Config::default() });
            slint::platform::update_timers_and_animations();
            draw();
            let position = slint::LogicalPosition::new(700.0, 400.0);
            window.dispatch_event(PointerScrolled { position, delta_x: 0.0, delta_y: -560.0 });
            slint::platform::update_timers_and_animations();
            let (px, pw) = draw();
            save(&format!("settings-{look}"), &px, pw as u32, &|_, _| [40.0; 3]);
        }
    }

    #[test]
    fn screen_time_is_off_until_switched_on() {
        assert!(!visible(&Config::default(), "screen"));
        // someone who already had the widget keeps it
        let had: Config = serde_json::from_str(r#"{"widgets_off":["note"]}"#).unwrap();
        assert!(visible(&had, "screen"));
    }

    #[test]
    fn empty_and_duplicate_names_are_refused() {
        let mut cfg = Config::default();
        assert!(rename_group(&mut cfg, "Games", "   ").is_none());
        assert!(rename_group(&mut cfg, "Games", "study").is_none());
    }
}
