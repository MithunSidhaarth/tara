// Tara — a frosted-glass app drawer that lives on your Windows desktop.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod backdrop;
mod categorize;
mod config;
mod platform;
mod search;

use config::Config;
use slint::{Color, ComponentHandle, Image, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::time::Duration;

slint::include_modules!();

/// One app as Tara keeps it.
struct App {
    name: String,
    id: String,
    cat: usize,
    tint: [u8; 3],
    image: Image,
    tags: String,
}

struct State {
    apps: Vec<App>,
    cfg: Config,
    scanned: bool,
    welcome_waiting: bool,
}

static HWND: AtomicIsize = AtomicIsize::new(0);
static IN_FRONT: AtomicBool = AtomicBool::new(false);

/// Sent from the scanning thread to the UI thread.
struct ScannedApp {
    name: String,
    id: String,
    tint: [u8; 3],
    icon: Option<SharedPixelBuffer<Rgba8Pixel>>,
}

fn main() -> Result<(), slint::PlatformError> {
    platform::init_process();
    let cfg = Config::load();
    let ui = AppWindow::new()?;
    let (sw, sh) = platform::screen_size();
    let overlay = cfg.mode == "overlay";

    {
        let t = ui.global::<Theme>();
        t.set_motion(cfg.motion);
        t.set_icon_style(cfg.icon_style);
        t.set_overlay(overlay);
    }
    ui.set_layout(cfg.layout);
    ui.set_cat_names(ModelRc::new(VecModel::from(
        categorize::all_names().into_iter().map(SharedString::from).collect::<Vec<_>>(),
    )));
    ui.set_status("Finding your apps…".into());
    ui.window().set_position(slint::PhysicalPosition::new(0, 0));
    ui.window().set_size(slint::PhysicalSize::new(sw, sh));

    let state = Rc::new(RefCell::new(State { apps: Vec::new(), cfg, scanned: false, welcome_waiting: false }));

    // Wallpaper and frost, prepared once off the UI thread.
    {
        let weak = ui.as_weak();
        std::thread::spawn(move || {
            let bd = backdrop::build(platform::wallpaper_path(), sw, sh);
            let _ = weak.upgrade_in_event_loop(move |ui| {
                let t = ui.global::<Theme>();
                let logical_w = sw as f32 / ui.window().scale_factor().max(0.5);
                t.set_frost_ratio(bd.frost_w as f32 / logical_w);
                t.set_wall(Image::from_rgba8(bd.sharp));
                t.set_frost(Image::from_rgba8(bd.frost));
            });
        });
    }

    // App list, also off the UI thread. The welcome animation plays meanwhile.
    {
        let weak = ui.as_weak();
        let wake = ui.as_weak();
        let state = state.clone();
        let (tx, rx) = std::sync::mpsc::channel::<Vec<ScannedApp>>();
        std::thread::spawn(move || {
            let found = platform::scan_apps()
                .into_iter()
                .map(|r| {
                    let tint = r.icon.as_ref().map(backdrop::tint_of).unwrap_or_else(|| backdrop::tint_from_name(&r.name));
                    let icon = r.icon.map(|p| {
                        let mut b = SharedPixelBuffer::<Rgba8Pixel>::new(p.w, p.h);
                        b.make_mut_bytes().copy_from_slice(&p.rgba_premul);
                        b
                    });
                    ScannedApp { name: r.name, id: r.id, tint, icon }
                })
                .collect();
            let _ = tx.send(found);
            let _ = wake.upgrade_in_event_loop(|_| {});
        });
        // Poll for the result on the UI thread (images must be created there).
        let timer = Rc::new(slint::Timer::default());
        let t2 = timer.clone();
        timer.start(slint::TimerMode::Repeated, Duration::from_millis(60), move || {
            if let Ok(found) = rx.try_recv() {
                t2.stop();
                if let Some(ui) = weak.upgrade() {
                    ingest(&ui, &state, found);
                }
            }
        });
        std::mem::forget(timer);
    }

    wire_callbacks(&ui, &state);

    // Window placement and the global hotkey need the native window: do it once it exists.
    {
        let weak = ui.as_weak();
        slint::Timer::single_shot(Duration::from_millis(80), move || {
            if let Some(ui) = weak.upgrade() {
                let h = native_handle(&ui);
                HWND.store(h, Ordering::SeqCst);
                if h != 0 {
                    platform::configure_window(h, !overlay);
                }
                if overlay {
                    IN_FRONT.store(true, Ordering::SeqCst);
                    platform::bring_front(h);
                }
            }
        });
    }
    {
        let weak = ui.as_weak();
        platform::spawn_hotkey(move || {
            let _ = weak.upgrade_in_event_loop(toggle_front);
        });
    }

    start_welcome(&ui, &state);
    ui.show()?;
    slint::run_event_loop_until_quit()
}

fn native_handle(ui: &AppWindow) -> isize {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let wh = ui.window().window_handle();
    match wh.window_handle().map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Win32(w)) => w.hwnd.get(),
        _ => 0,
    }
}

/// Alt+Space: bring Tara forward with the search focused, or send it back.
fn toggle_front(ui: AppWindow) {
    let h = HWND.load(Ordering::SeqCst);
    let overlay = ui.global::<Theme>().get_overlay();
    if IN_FRONT.load(Ordering::SeqCst) {
        go_back(&ui);
    } else {
        IN_FRONT.store(true, Ordering::SeqCst);
        if overlay {
            let _ = ui.show();
        }
        platform::bring_front(h);
        ui.invoke_focus_search();
    }
}

fn go_back(ui: &AppWindow) {
    IN_FRONT.store(false, Ordering::SeqCst);
    if ui.global::<Theme>().get_overlay() {
        let _ = ui.hide();
    } else {
        platform::send_back(HWND.load(Ordering::SeqCst));
    }
}

fn motion_scale(motion: i32) -> Option<f32> {
    match motion {
        2 => None,
        1 => Some(0.7),
        _ => Some(1.0),
    }
}

/// 0 black → 1 light trails → 2 star → 3 wordmark → 4 star docks, apps cascade in → 5 done.
fn start_welcome(ui: &AppWindow, state: &Rc<RefCell<State>>) {
    let (play, motion) = {
        let s = state.borrow();
        (s.cfg.welcome, s.cfg.motion)
    };
    let Some(k) = motion_scale(motion).filter(|_| play) else {
        ui.set_welcome(5);
        return;
    };
    ui.set_welcome(0);
    let at = |ms: f32| Duration::from_millis((ms * k) as u64);
    let step = |ui: &AppWindow, when: Duration, phase: i32| {
        let weak = ui.as_weak();
        slint::Timer::single_shot(when, move || {
            if let Some(ui) = weak.upgrade() {
                if ui.get_welcome() < phase {
                    ui.set_welcome(phase);
                }
            }
        });
    };
    step(ui, at(60.0), 1);
    step(ui, at(820.0), 2);
    step(ui, at(1400.0), 3);
    // Phase 4 reveals the apps, so wait for the scan if it is still running.
    {
        let weak = ui.as_weak();
        let state = state.clone();
        slint::Timer::single_shot(at(2500.0), move || {
            if let Some(ui) = weak.upgrade() {
                if state.borrow().scanned {
                    finish_welcome(&ui, k);
                } else {
                    state.borrow_mut().welcome_waiting = true;
                }
            }
        });
    }
}

fn finish_welcome(ui: &AppWindow, k: f32) {
    if ui.get_welcome() < 4 {
        ui.set_welcome(4);
    }
    let weak = ui.as_weak();
    slint::Timer::single_shot(Duration::from_millis((900.0 * k) as u64), move || {
        if let Some(ui) = weak.upgrade() {
            ui.set_welcome(5);
            ui.invoke_focus_search();
        }
    });
}

fn ingest(ui: &AppWindow, state: &Rc<RefCell<State>>, found: Vec<ScannedApp>) {
    {
        let mut s = state.borrow_mut();
        let mut seen = std::collections::HashSet::new();
        let mut apps = Vec::new();
        for f in found {
            if !seen.insert(f.name.to_lowercase()) || s.cfg.hidden.contains(&f.name) {
                continue;
            }
            let cat = categorize::categorise(&f.name, &s.cfg.overrides);
            let image = f.icon.map(Image::from_rgba8_premultiplied).unwrap_or_default();
            let tags = format!("{} {}", f.name.to_lowercase(), categorize::intents(cat));
            apps.push(App { name: f.name, id: f.id, cat, tint: f.tint, image, tags });
        }
        apps.sort_by_key(|a| a.name.to_lowercase());
        s.apps = apps;
        s.scanned = true;
    }
    rebuild(ui, state);
    let n = state.borrow().apps.len();
    ui.set_status(if n == 0 { "No apps found".into() } else { SharedString::new() });
    let waiting = std::mem::replace(&mut state.borrow_mut().welcome_waiting, false);
    if waiting {
        let k = motion_scale(state.borrow().cfg.motion).unwrap_or(0.0);
        finish_welcome(ui, k);
    }
}

fn item(i: usize, a: &App) -> AppItem {
    AppItem {
        name: a.name.clone().into(),
        icon: a.image.clone(),
        tint: Color::from_rgb_u8(a.tint[0], a.tint[1], a.tint[2]),
        id: i as i32,
    }
}

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}

/// Rebuilds every list the UI shows from the current apps and settings.
fn rebuild(ui: &AppWindow, state: &Rc<RefCell<State>>) {
    let s = state.borrow();
    let names = categorize::all_names();
    let mut groups: Vec<Group> = Vec::new();
    for (ci, name) in names.iter().enumerate() {
        let apps: Vec<AppItem> = s.apps.iter().enumerate().filter(|(_, a)| a.cat == ci).map(|(i, a)| item(i, a)).collect();
        if apps.is_empty() {
            continue;
        }
        let index = groups.len() as i32;
        groups.push(Group { name: name.into(), count: apps.len() as i32, apps: model(apps), index });
    }
    let first = |g: &Group, n: usize| -> Group {
        use slint::Model;
        let apps: Vec<AppItem> = g.apps.iter().take(n).collect();
        Group { name: g.name.clone(), apps: model(apps), count: g.count, index: g.index }
    };

    // Frequently and recently opened apps; before there is any history, one from each group.
    let mut ranked: Vec<(usize, f32)> = s.apps.iter().enumerate().map(|(i, a)| (i, s.cfg.frecency(&a.name))).filter(|(_, f)| *f > 0.0).collect();
    ranked.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    let mut picks: Vec<usize> = ranked.iter().map(|(i, _)| *i).collect();
    for ci in 0..names.len() {
        if let Some((i, _)) = s.apps.iter().enumerate().find(|(i, a)| a.cat == ci && !picks.contains(i)) {
            picks.push(i);
        }
    }
    let for_you: Vec<AppItem> = picks.iter().take(12).map(|&i| item(i, &s.apps[i])).collect();
    let next_up = Group { name: "Next up".into(), count: 5, apps: model(for_you.iter().take(5).cloned().collect()), index: -1 };

    let lib: Vec<Group> = groups.iter().take(8).map(|g| first(g, 4)).collect();
    let left: Vec<Group> = groups.iter().take(4).map(|g| first(g, 5)).collect();
    let mut right: Vec<Group> = vec![next_up];
    right.extend(groups.iter().skip(4).take(3).map(|g| first(g, 5)));

    ui.set_lib_groups(model(lib));
    ui.set_shelf_left(model(left));
    ui.set_shelf_right(model(right));
    ui.set_for_you(model(for_you));
    ui.set_groups(model(groups));
}

fn run_search(ui: &AppWindow, state: &Rc<RefCell<State>>, q: &str) {
    let s = state.borrow();
    let items: Vec<search::Searchable> = s
        .apps
        .iter()
        .map(|a| search::Searchable { name: &a.name, tags: &a.tags, frecency: s.cfg.frecency(&a.name) })
        .collect();
    let hits: Vec<AppItem> = search::rank(q, &items, 8).into_iter().map(|i| item(i, &s.apps[i])).collect();
    ui.set_results(model(hits));
}

fn wire_callbacks(ui: &AppWindow, state: &Rc<RefCell<State>>) {
    {
        let weak = ui.as_weak();
        let state = state.clone();
        ui.on_query_edited(move |q| {
            if let Some(ui) = weak.upgrade() {
                run_search(&ui, &state, &q);
            }
        });
    }
    {
        let weak = ui.as_weak();
        let state = state.clone();
        ui.on_launch(move |idx| {
            let Some(ui) = weak.upgrade() else { return };
            let (id, name) = {
                let s = state.borrow();
                match s.apps.get(idx as usize) {
                    Some(a) => (a.id.clone(), a.name.clone()),
                    None => return,
                }
            };
            platform::launch(&id);
            {
                let mut s = state.borrow_mut();
                s.cfg.record_launch(&name);
                s.cfg.save();
            }
            // Let the bloom play, then step aside for the app.
            let weak2 = ui.as_weak();
            let state2 = state.clone();
            slint::Timer::single_shot(Duration::from_millis(700), move || {
                if let Some(ui) = weak2.upgrade() {
                    rebuild(&ui, &state2);
                    go_back(&ui);
                }
            });
        });
    }
    {
        let weak = ui.as_weak();
        let state = state.clone();
        ui.on_set_layout(move |l| {
            if let Some(ui) = weak.upgrade() {
                ui.set_layout(l);
                let mut s = state.borrow_mut();
                s.cfg.layout = l;
                s.cfg.save();
            }
        });
    }
    {
        let weak = ui.as_weak();
        let state = state.clone();
        ui.on_set_icons(move |v| {
            if let Some(ui) = weak.upgrade() {
                ui.global::<Theme>().set_icon_style(v);
                let mut s = state.borrow_mut();
                s.cfg.icon_style = v;
                s.cfg.save();
            }
        });
    }
    {
        let weak = ui.as_weak();
        let state = state.clone();
        ui.on_set_motion(move |v| {
            if let Some(ui) = weak.upgrade() {
                ui.global::<Theme>().set_motion(v);
                let mut s = state.borrow_mut();
                s.cfg.motion = v;
                s.cfg.save();
            }
        });
    }
    {
        let weak = ui.as_weak();
        let state = state.clone();
        ui.on_replay(move || {
            if let Some(ui) = weak.upgrade() {
                let was = state.borrow().cfg.welcome;
                state.borrow_mut().cfg.welcome = true;
                start_welcome(&ui, &state);
                state.borrow_mut().cfg.welcome = was;
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.on_to_desktop(move || {
            if let Some(ui) = weak.upgrade() {
                go_back(&ui);
            }
        });
    }
    ui.on_quit(|| {
        let _ = slint::quit_event_loop();
    });
    {
        let weak = ui.as_weak();
        let state = state.clone();
        ui.on_move_app(move |idx, cat| {
            let Some(ui) = weak.upgrade() else { return };
            {
                let mut s = state.borrow_mut();
                let names = categorize::all_names();
                let Some(cat_name) = names.get(cat as usize).cloned() else { return };
                let Some(app) = s.apps.get_mut(idx as usize) else { return };
                app.cat = cat as usize;
                app.tags = format!("{} {}", app.name.to_lowercase(), categorize::intents(cat as usize));
                let name = app.name.clone();
                s.cfg.overrides.insert(name, cat_name);
                s.cfg.save();
            }
            rebuild(&ui, &state);
        });
    }
    {
        let weak = ui.as_weak();
        let state = state.clone();
        ui.on_hide_app(move |idx| {
            let Some(ui) = weak.upgrade() else { return };
            {
                let mut s = state.borrow_mut();
                if (idx as usize) < s.apps.len() {
                    let app = s.apps.remove(idx as usize);
                    s.cfg.hidden.push(app.name);
                    s.cfg.save();
                }
            }
            rebuild(&ui, &state);
            let q = ui.get_query();
            run_search(&ui, &state, &q);
        });
    }
}
