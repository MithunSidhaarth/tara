// Tara — a frosted-glass app drawer that lives on your Windows desktop.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod backdrop;
mod categorize;
mod clock;
mod config;
mod contrast;
mod csage;
mod handoff;
mod look;
mod startup;
mod sysinfo;
mod media;
mod platform;
mod search;
mod sky;

use config::Config;
use slint::{ComponentHandle, Image, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::time::Duration;

slint::include_modules!();

/// One app as Tara keeps it.
struct App {
    name: String,
    id: String,
    auto_cat: usize,
    tint: [u8; 3],
    image: Image,
    tags: String,
    /// launches Windows has recorded for it (UserAssist)
    os_uses: u32,
}

struct State {
    apps: Vec<App>,
    cfg: Config,
    scanned: bool,
    welcome_waiting: bool,
    cz_query: String,
    area_w: u32,
    /// index into the Now-playing sample tracks (until GSMTC lands)
    np_i: usize,
    /// Focus timer: the set length (minutes) and when the current run ends. The
    /// countdown is always computed from `focus_end`, so it stays correct across
    /// being hidden (it only ticks while running AND in front).
    focus_set_min: i32,
    focus_end: Option<std::time::Instant>,
    /// Month glance: day offset from today while browsing (0 = today). Session state.
    month_off: i32,
    /// Clock planning ruler: planned minute-of-day (None = live). Session state.
    clk_scrub: Option<i32>,
    /// Clock analog: last unwrapped hand angles [here-h, here-m, there-h, there-m] in
    /// degrees, so hands roll forward across the 59→00 wrap. NaN = not yet set.
    clk_ang: [f32; 4],
}

/// Sample tracks for the Now-playing widget, shown until the real Windows media
/// session (GSMTC) is wired. Labelled "Sample" in the artist line.
fn np_sample_tracks() -> Vec<NpTrack> {
    use slint::Color;
    let c = |r, g, b| Color::from_rgb_u8(r, g, b);
    vec![
        NpTrack {
            title: "Blue Hour".into(),
            artist: "Nila Reddy · Sample".into(),
            duration: 214,
            c1: c(0x24, 0x34, 0x4f),
            c2: c(0xe9, 0xa8, 0x74),
            c3: c(0xf3, 0xd8, 0xa6),
            label: c(0xff, 0x3d, 0x12),
        },
        NpTrack {
            title: "Tide Table".into(),
            artist: "Kavya Rao · Sample".into(),
            duration: 187,
            c1: c(0x2b, 0x6f, 0x8f),
            c2: c(0xd9, 0x54, 0x1e),
            c3: c(0xe9, 0xdf, 0xc4),
            label: c(0xe9, 0xdf, 0xc4),
        },
        NpTrack {
            title: "Last Tram".into(),
            artist: "Arjun Menon · Sample".into(),
            duration: 243,
            c1: c(0x1b, 0x1d, 0x22),
            c2: c(0xff, 0x3d, 0x12),
            c3: c(0xec, 0xe5, 0xd4),
            label: c(0xec, 0xe5, 0xd4),
        },
    ]
}

static HWND: AtomicIsize = AtomicIsize::new(0);
static IN_FRONT: AtomicBool = AtomicBool::new(false);

struct ScannedApp {
    name: String,
    id: String,
    tint: [u8; 3],
    icon: Option<SharedPixelBuffer<Rgba8Pixel>>,
}

struct CloudBufs {
    far: sky::CloudLayer,
    near: sky::CloudLayer,
}

fn bg_index(s: &str) -> i32 {
    match s {
        "wallpaper" => 1,
        "live" => 2,
        _ => 0,
    }
}

fn main() -> Result<(), slint::PlatformError> {
    platform::init_process();
    let cfg = Config::load();
    let live = cfg.background == "live";

    // Skia (Direct3D) on Windows is the smoothest. The see-through "Live desktop" mode
    // needs per-pixel transparency, which the OpenGL renderer handles reliably.
    let renderer = if live || !cfg!(windows) { "femtovg" } else { "skia" };
    let _ = slint::BackendSelector::new().renderer_name(renderer.into()).select();

    let ui = AppWindow::new()?;
    let screen = platform::screen_size();
    let area = platform::work_area();

    {
        let t = ui.global::<Theme>();
        // Honour the OS "Show animations" setting: if the user asked Windows for
        // reduced motion, run as Motion Off for this session (not persisted, and the
        // user can still change it in Look). Accessibility wins over the app default.
        let motion = if platform::reduced_motion() { 2 } else { cfg.motion };
        t.set_motion(motion);
        // Mirror to the widget kit (Theme-free): reduced = Motion Off. Freezes every
        // widget animation in one place.
        ui.global::<WidgetMotion>().set_reduced(motion == 2);
        t.set_icon_style(cfg.icon_style);
        t.set_overlay(cfg.mode == "overlay");
        t.set_startup(cfg.startup);
        t.set_bg(bg_index(&cfg.background));
        t.set_stars(ModelRc::new(VecModel::from(
            sky::stars(140).into_iter().map(|(x, y, s, p)| StarDot { x, y, s, p }).collect::<Vec<_>>(),
        )));
    }
    ui.set_layout(cfg.layout);
    // About screen: the version always tracks the built binary.
    ui.set_version(env!("CARGO_PKG_VERSION").into());
    ui.set_focus_mode(cfg.focus);
    ui.set_widgets_on(cfg.widgets);
    ui.set_np_hide_titles(cfg.np_hide_titles);
    ui.global::<Theme>().set_cs_hide_names(cfg.csage_hide_names);
    ui.set_look_index(apply_look(&ui, &cfg.look));
    // Picker previews, sourced from look.rs so they can't drift from the looks themselves.
    {
        use slint::Color;
        let c = |v: u32| Color::from_rgb_u8((v >> 16) as u8, (v >> 8) as u8, v as u8);
        let looks = look::PICKER.iter().map(|(id, lk, _)| {
            let (name, blurb) = look::title(id);
            LookInfo {
                name: name.into(),
                blurb: blurb.into(),
                sky1: c(lk.sky[0].0),
                sky2: c(lk.sky[1].0),
                sky3: c(lk.sky[2].0),
                sky_mid: lk.sky[1].1,
                g1: c(lk.g1),
                g2: c(lk.g2),
                g3: c(lk.g3),
                rim: c(lk.rim.0).with_alpha(lk.rim.1 as f32),
            }
        });
        ui.set_looks(model(looks.collect()));
    }
    ui.set_np_track(np_sample_tracks()[0].clone());
    ui.set_np_pos(0);
    {
        // Day arc: the sun/moon arc window comes from sky.rs (single source), and the
        // clock starts at the real local hour.
        let t = ui.global::<Theme>();
        t.set_sun_rise(sky::SUN_UP.0);
        t.set_sun_set(sky::SUN_UP.1);
        t.set_moon_rise(sky::MOON_UP.0);
        t.set_moon_set(sky::MOON_UP.1);
        let h = local_hour();
        t.set_real_hour(h);
        t.set_day_hour(h);
        // Focus timer defaults: 25 min, ready.
        t.set_focus_disp(25.0);
        t.set_focus_remaining(25 * 60);
        t.set_focus_running(false);
        t.set_focus_done(false);
        t.set_focus_status("Ready".into());
    }
    // Start the real media bridge only if Now playing is one of the shown widgets. It
    // replaces the sample track with the live system session, event-driven.
    if cfg.widgets && cfg.widgets_list.iter().any(|w| w.kind == "now_playing") {
        media::start(ui.as_weak());
    }
    ui.set_status("Finding your apps…".into());
    ui.window().set_position(slint::PhysicalPosition::new(area.0, area.1));
    ui.window().set_size(slint::PhysicalSize::new(area.2, area.3));

    let state = Rc::new(RefCell::new(State {
        apps: Vec::new(),
        cfg,
        scanned: false,
        welcome_waiting: false,
        cz_query: String::new(),
        area_w: area.2,
        np_i: 0,
        focus_set_min: 25,
        focus_end: None,
        month_off: 0,
        clk_scrub: None,
        clk_ang: [f32::NAN; 4],
    }));

    // Wallpaper frost, prepared once off the UI thread (used by the Wallpaper background).
    {
        let weak = ui.as_weak();
        std::thread::spawn(move || {
            let bd = backdrop::build(platform::wallpaper_path(), screen, area);
            let _ = weak.upgrade_in_event_loop(move |ui| {
                let t = ui.global::<Theme>();
                t.set_wall(Image::from_rgba8(bd.sharp));
                t.set_wall_frost(Image::from_rgba8(bd.frost));
                t.set_wall_frost_w(bd.frost_w as f32);
                refresh_frost(&ui);
            });
        });
    }

    // Clouds for the Sky background, also generated once off the UI thread.
    {
        let weak = ui.as_weak();
        let (tx, rx) = std::sync::mpsc::channel::<CloudBufs>();
        std::thread::spawn(move || {
            let far = sky::clouds(2048, 480, 9, 0.42, 11);
            let near = sky::clouds(2048, 620, 5, 0.48, 23);
            let _ = tx.send(CloudBufs { far, near });
        });
        poll(Duration::from_millis(120), move || {
            let Ok(c) = rx.try_recv() else { return false };
            if let Some(ui) = weak.upgrade() {
                let t = ui.global::<Theme>();
                t.set_cloud_far(Image::from_rgba8_premultiplied(c.far.body));
                t.set_cloud_far_light(Image::from_rgba8_premultiplied(c.far.light));
                t.set_cloud_near(Image::from_rgba8_premultiplied(c.near.body));
                t.set_cloud_near_light(Image::from_rgba8_premultiplied(c.near.light));
            }
            true
        });
    }

    // App list and Windows' own usage history, off the UI thread too.
    {
        let weak = ui.as_weak();
        let state = state.clone();
        let (tx, rx) = std::sync::mpsc::channel::<(Vec<ScannedApp>, HashMap<String, u32>)>();
        std::thread::spawn(move || {
            let uses = platform::usage_counts();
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

    // Sky: colours follow the clock (checked every minute), clouds drift (10 steps a second).
    update_sky(&ui, &state);
    countdown_update(&ui, &state);
    month_update(&ui, &state);
    clock_update(&ui, &state);
    system_update(&ui, &state);
    csage_update(&ui, &state);
    widgets_rebuild(&ui, &state);
    {
        let weak = ui.as_weak();
        let state = state.clone();
        let t = slint::Timer::default();
        t.start(slint::TimerMode::Repeated, Duration::from_secs(60), move || {
            // Don't recompute the sky while the drawer is behind other windows /
            // hidden; the reveal edge below refreshes it when it next comes front.
            if !IN_FRONT.load(Ordering::SeqCst) {
                return;
            }
            if let Some(ui) = weak.upgrade() {
                update_sky(&ui, &state);
                // Clock minute roll: 60 s cadence (may lag the true :00 by <60 s;
                // the reveal edge corrects it). HH:MM only, so no seconds needed.
                clock_update(&ui, &state);
            }
        });
        std::mem::forget(t);
    }
    {
        let weak = ui.as_weak();
        let state = state.clone();
        // Tracks the front/behind edge so we repaint once on reveal, not forever.
        let mut was_front = false;
        // 100ms sub-counter so the Now-playing position advances once a second.
        let mut np_sub = 0;
        // Second sub-counter for the Countdown recompute (rest rule: only while in front).
        let mut cd_sub = 0;
        // Last-seen local date, so the Month glance redraws when the day rolls over.
        let mut last_date = chrono::Local::now().date_naive();
        let t = slint::Timer::default();
        t.start(slint::TimerMode::Repeated, Duration::from_millis(100), move || {
            // ponytail: gate on IN_FRONT, not true occlusion. In desktop mode this
            // also freezes the clouds whenever Tara isn't the front window (even on a
            // bare desktop); the win is no 10 fps full-screen repaint while covered.
            // Upgrade path: real occlusion detection if desktop-mode live clouds matter.
            if !IN_FRONT.load(Ordering::SeqCst) {
                was_front = false;
                return;
            }
            let Some(ui) = weak.upgrade() else { return };
            let th = ui.global::<Theme>();
            // Just came to the front: refresh the sky once so colour/clouds aren't
            // stale after sitting behind (covers the gated 60 s timer too).
            if !was_front {
                was_front = true;
                if th.get_bg() == 0 {
                    update_sky(&ui, &state);
                }
                // L4: pull one fresh media snapshot so the Now-playing position/state
                // that froze while hidden corrects at once, not at the next GSMTC event.
                if media::active() {
                    media::refresh(ui.as_weak());
                }
                // Countdown + Month froze while hidden; correct them on reveal.
                countdown_update(&ui, &state);
                month_update(&ui, &state);
                // Clock corrects to the real minute; System re-reads battery/disk
                // (reveal is the only time the System glance reads — no polling).
                clock_update(&ui, &state);
                system_update(&ui, &state);
                // csage re-reads its cache on reveal too (same no-poll rule as System).
                csage_update(&ui, &state);
                // Rebuild the widget stack on reveal (also recomputes the region for
                // any window resize that happened while hidden).
                widgets_rebuild(&ui, &state);
            }
            if th.get_bg() == 0 && th.get_motion() != 2 {
                th.set_tick(th.get_tick() + 0.1);
            }
            // Now-playing record: advance the spin + position only while playing
            // (and in front — guaranteed here). No separate timer; honours M2.
            if th.get_np_playing() {
                if th.get_motion() != 2 {
                    th.set_spin((th.get_spin() + 20.0).rem_euclid(360.0));
                }
                np_sub += 1;
                if np_sub >= 10 {
                    np_sub = 0;
                    let dur = ui.get_np_track().duration;
                    let next = ui.get_np_pos() + 1;
                    ui.set_np_pos(if dur > 0 && next >= dur { 0 } else { next });
                }
            }
            // Focus timer: unwind while running. Computed from the stored end instant,
            // so it is correct after being hidden (this timer is already IN_FRONT-gated,
            // so it ticks only while running AND in front). Idle = no extra timer.
            if th.get_focus_running() {
                let end = state.borrow().focus_end;
                if let Some(end) = end {
                    let now = std::time::Instant::now();
                    let rem = if end > now { (end - now).as_secs_f32() } else { 0.0 };
                    if rem <= 0.0 {
                        th.set_focus_running(false);
                        th.set_focus_done(true);
                        th.set_focus_remaining(0);
                        th.set_focus_disp(0.0);
                        th.set_focus_status(SharedString::from(format!("Done {}", clock_hhmm())));
                        state.borrow_mut().focus_end = None;
                    } else {
                        th.set_focus_remaining(rem.ceil() as i32);
                        th.set_focus_disp(rem / 60.0);
                    }
                }
            }
            // Countdown: recompute once a second while in front (minutes/hours resolution,
            // so a per-second pass is plenty; digits only roll when a value actually changes).
            cd_sub += 1;
            if cd_sub >= 10 {
                cd_sub = 0;
                countdown_update(&ui, &state);
                // Day rollover while open & in front: redraw the Month glance.
                let d = chrono::Local::now().date_naive();
                if d != last_date {
                    last_date = d;
                    month_update(&ui, &state);
                }
            }
        });
        std::mem::forget(t);
    }

    wire_callbacks(&ui, &state);

    {
        let weak = ui.as_weak();
        let overlay = state.borrow().cfg.mode == "overlay";
        slint::Timer::single_shot(Duration::from_millis(80), move || {
            if let Some(ui) = weak.upgrade() {
                let h = native_handle(&ui);
                HWND.store(h, Ordering::SeqCst);
                if h != 0 {
                    platform::configure_window(h, !overlay);
                }
                if overlay {
                    IN_FRONT.store(true, Ordering::SeqCst);
                    ui.global::<Theme>().set_front(true);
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

fn toggle_front(ui: AppWindow) {
    let h = HWND.load(Ordering::SeqCst);
    let overlay = ui.global::<Theme>().get_overlay();
    if IN_FRONT.load(Ordering::SeqCst) {
        go_back(&ui);
    } else {
        IN_FRONT.store(true, Ordering::SeqCst);
        ui.global::<Theme>().set_front(true);
        if overlay {
            let _ = ui.show();
        }
        platform::bring_front(h);
        ui.invoke_focus_search();
    }
}

fn go_back(ui: &AppWindow) {
    IN_FRONT.store(false, Ordering::SeqCst);
    // The Alt+Space hint only rides the launch→recede moment; clear it as Tara leaves so it
    // never lingers on the next summon.
    ui.set_show_altspace_hint(false);
    ui.global::<Theme>().set_front(false);
    if ui.global::<Theme>().get_overlay() {
        let _ = ui.hide();
    } else {
        platform::send_back(HWND.load(Ordering::SeqCst));
    }
}

// ---------------- backgrounds ----------------

fn local_hour() -> f32 {
    use chrono::Timelike;
    // Dev/QA override: TARA_HOUR=14.5 forces the sky phase so the screenshot harness can
    // shoot dawn/day/dusk/night in one pass. Unset in normal use → real local time.
    if let Ok(v) = std::env::var("TARA_HOUR") {
        if let Ok(h) = v.trim().parse::<f32>() {
            return h.rem_euclid(24.0);
        }
    }
    let now = chrono::Local::now();
    now.hour() as f32 + now.minute() as f32 / 60.0
}

/// "HH:MM" of the current local time (Focus timer "Done …").
fn clock_hhmm() -> String {
    use chrono::Timelike;
    let n = chrono::Local::now();
    format!("{:02}:{:02}", n.hour(), n.minute())
}

/// "HH:MM" `secs` from now (Focus timer "Ends …").
fn ends_hhmm(secs: i32) -> String {
    use chrono::Timelike;
    let n = chrono::Local::now() + chrono::Duration::seconds(secs as i64);
    format!("{:02}:{:02}", n.hour(), n.minute())
}

/// Baked glass-pane stops by phase — wallpaper-INDEPENDENT so dark text never lands
/// on a dark wallpaper-tinted pane (the contrast fix). Sky mode picks the time-of-day
/// phase; wallpaper / live desktop use a neutral dark that stays legible over any image.
fn pane_stops(bg: i32, hour: f32) -> (slint::Color, slint::Color) {
    use slint::Color;
    let c = |v: u32| Color::from_rgb_u8((v >> 16) as u8, (v >> 8) as u8, v as u8);
    let (a, b) = if bg != 0 {
        contrast::PANE_BUSY // wallpaper / live: neutral dark
    } else {
        let h = hour.rem_euclid(24.0);
        if h < 5.5 || h >= 20.0 {
            contrast::PANE_NIGHT
        } else if h < 8.0 {
            contrast::PANE_DAWN
        } else if h < 17.0 {
            contrast::PANE_DAY
        } else {
            contrast::PANE_DUSK
        }
    };
    (c(a), c(b))
}

/// FrostPane scrim tint + shadow x-sign for the current phase (mirrors `pane_stops`).
/// Wallpaper / live desktop use the night tint. Sun side: dawn/day cast shadows left
/// (-1), dusk/night right (+1), so the shadow follows the light.
fn pane_scrim(bg: i32, hour: f32) -> (slint::Color, f32) {
    use slint::Color;
    let c = |v: u32| Color::from_rgb_u8((v >> 16) as u8, (v >> 8) as u8, v as u8);
    let (tint, sign) = if bg != 0 {
        (contrast::TINT_NIGHT, 1.0)
    } else {
        let h = hour.rem_euclid(24.0);
        if h < 5.5 || h >= 20.0 {
            (contrast::TINT_NIGHT, 1.0)
        } else if h < 8.0 {
            (contrast::TINT_DAWN, -1.0)
        } else if h < 17.0 {
            (contrast::TINT_DAY, -1.0)
        } else {
            (contrast::TINT_DUSK, 1.0)
        }
    };
    (c(tint), sign)
}

/// Push the active look's tokens into the Look Slint global and return its picker index.
/// Dawn (the dynamic, clock-following default) keeps RC2's pure-white text and leaves
/// `fixed` false; Ember/Terminal set their flat-glass + text tokens and `fixed` true, so
/// FrostPane draws a gradient and Theme.text/muted follow the look. Accents beyond the
/// panes are not re-themed yet (flagged follow-up).
fn apply_look(ui: &AppWindow, name: &str) -> i32 {
    use slint::{Brush, Color};
    let c = |v: u32| Color::from_rgb_u8((v >> 16) as u8, (v >> 8) as u8, v as u8);
    let ca = |v: u32, a: f64| {
        Color::from_argb_u8(
            (a * 255.0).round().clamp(0.0, 255.0) as u8,
            (v >> 16) as u8,
            (v >> 8) as u8,
            v as u8,
        )
    };
    let (index, lk, fixed) = look::by_name(name);
    let g = ui.global::<Look>();
    g.set_fixed(fixed);
    // Decorative tokens are read in every look (fixed or not). `lk` is DAWN for dynamic
    // Dawn, so these reproduce its exact v0.1.0 values there and re-theme the fixed looks.
    g.set_bloom(ca(lk.bloom.0, lk.bloom.1));
    g.set_track(ca(lk.track.0, lk.track.1));
    g.set_chip(ca(lk.chip.0, lk.chip.1));
    g.set_paper(c(lk.paper));
    g.set_paper2(c(lk.paper2));
    g.set_ink(c(lk.ink));
    // Settings panel: always the palette's own values, in dynamic Dawn too, because the
    // functional accent (#ff3d12) is too dark on frost.
    g.set_acc(c(lk.accent));
    g.set_label_font(lk.label_font.into());
    g.set_label_weight(lk.label_weight());
    g.set_tab_size(lk.tab_size());
    g.set_prompt(lk.prompt.into());
    g.set_acct(c(lk.accent_small));
    g.set_on_acc(c(lk.on_accent));
    g.set_sel(ca(lk.sel().0, lk.sel().1));
    g.set_cell_sel(ca(lk.cell_sel().0, lk.cell_sel().1));
    g.set_hov(ca(lk.hov().0, lk.hov().1));
    g.set_line(ca(lk.line().0, lk.line().1));
    let light = fixed && lk.light;
    g.set_light(light);
    g.set_wash(if light { c(lk.text) } else { c(0xffffff) });
    g.set_warn(c(if light { look::WARN_LIGHT } else { look::WARN_DARK }));
    if fixed {
        g.set_g1(c(lk.g1));
        g.set_g2(c(lk.g2));
        g.set_g3(c(lk.g3));
        g.set_rim(ca(lk.rim.0, lk.rim.1));
        g.set_edge(ca(lk.edge.0, lk.edge.1));
        g.set_text(Brush::SolidColor(c(lk.text)));
        g.set_text_2(Brush::SolidColor(c(lk.text_2)));
        g.set_dim(Brush::SolidColor(c(lk.dim)));
        // the look's accent drives both the functional accent and the focus ring
        g.set_accent(c(lk.accent));
        g.set_focus(c(lk.accent));
        g.set_accent_small(c(lk.accent_small));
        g.set_panel_radius(lk.panel_radius);
        g.set_cell_radius(lk.cell_radius);
    } else {
        // dynamic Dawn: RC2 values unchanged (gradient/panel-radius stay unused while !fixed)
        g.set_text(Brush::SolidColor(Color::from_rgb_u8(255, 255, 255)));
        g.set_text_2(Brush::SolidColor(Color::from_argb_u8(0xcc, 255, 255, 255)));
        // same as text-2: the palette's dim is under 4.5:1 on frost over a white wallpaper
        g.set_dim(Brush::SolidColor(Color::from_argb_u8(0xcc, 255, 255, 255)));
        g.set_accent(Color::from_rgb_u8(0xff, 0x3d, 0x12));
        g.set_accent_small(Color::from_rgb_u8(0xff, 0x3d, 0x12));
        g.set_focus(Color::from_rgb_u8(0x59, 0xd0, 0xff));
    }
    index
}

/// "Wed 12 Feb 2026" for the countdown's date line.
fn fmt_cd_date(d: chrono::NaiveDate) -> String {
    format!("{}", d.format("%a %d %b %Y"))
}

/// The honest "in N days/weeks/months" line for a future date.
fn cd_words(target: chrono::NaiveDate, today: chrono::NaiveDate) -> String {
    let n = (target - today).num_days();
    if n == 1 {
        "Tomorrow".into()
    } else if n < 14 {
        format!("In {n} days")
    } else if n < 60 {
        if n % 7 == 0 {
            format!("In {} weeks", n / 7)
        } else {
            format!("In about {} weeks", (n as f64 / 7.0).round() as i64)
        }
    } else if n < 730 {
        format!("In about {} months", (n as f64 / 30.44).round() as i64)
    } else {
        format!("In about {} years", (n as f64 / 365.25).round() as i64)
    }
}

/// Recompute the Countdown widget from the stored date. Called at startup, on save,
/// and on the in-front gated timer (so it rests while hidden; recomputes on reveal).
fn countdown_update(ui: &AppWindow, state: &Rc<RefCell<State>>) {
    use chrono::{Local, NaiveDate};
    let th = ui.global::<Theme>();
    let (name, date_str) = {
        let c = &state.borrow().cfg;
        (c.countdown_name.clone(), c.countdown_date.clone())
    };
    th.set_cd_raw_name(SharedString::from(name.clone()));
    th.set_cd_raw_date(SharedString::from(date_str.clone()));
    th.set_cd_name(SharedString::from(if name.is_empty() {
        "No date yet".to_string()
    } else {
        name
    }));
    let set_days = |d: i32| {
        th.set_cd_dh(if d >= 100 { d / 100 } else { -1 });
        th.set_cd_dt((d / 10) % 10);
        th.set_cd_du(d % 10);
    };
    let Ok(target) = NaiveDate::parse_from_str(&date_str, "%Y-%m-%d") else {
        th.set_cd_mode(0);
        set_days(0);
        th.set_cd_dh(-1);
        th.set_cd_dt(-1);
        th.set_cd_du(-1);
        th.set_cd_ht(-1);
        th.set_cd_hu(-1);
        th.set_cd_mt(-1);
        th.set_cd_mu(-1);
        th.set_cd_date_label("Set a date".into());
        th.set_cd_words("Pick a date to start".into());
        th.set_cd_foot("Press Edit to pick a date".into());
        th.set_cd_unit("".into());
        th.set_cd_dim_hm(true);
        return;
    };
    let now = Local::now();
    let today = now.date_naive();
    th.set_cd_date_label(SharedString::from(fmt_cd_date(target)));
    if target > today {
        let target_dt = target.and_hms_opt(0, 0, 0).unwrap();
        let mins = (target_dt - now.naive_local()).num_minutes().max(0);
        let days = (mins / (24 * 60)) as i32;
        let hours = ((mins % (24 * 60)) / 60) as i32;
        let m = (mins % 60) as i32;
        th.set_cd_mode(1);
        set_days(days.min(999));
        th.set_cd_ht(hours / 10);
        th.set_cd_hu(hours % 10);
        th.set_cd_mt(m / 10);
        th.set_cd_mu(m % 10);
        th.set_cd_unit(SharedString::from(if days == 1 { "day" } else { "days" }));
        th.set_cd_dim_hm(false);
        th.set_cd_words(SharedString::from(cd_words(target, today)));
        th.set_cd_foot("To midnight, local time".into());
    } else if target == today {
        th.set_cd_mode(2);
        set_days(0);
        th.set_cd_ht(0);
        th.set_cd_hu(0);
        th.set_cd_mt(0);
        th.set_cd_mu(0);
        th.set_cd_unit("today".into());
        th.set_cd_dim_hm(true);
        th.set_cd_words("It's today".into());
        th.set_cd_foot("It's today".into());
    } else {
        let days = (today - target).num_days() as i32;
        th.set_cd_mode(3);
        set_days(days.min(999));
        th.set_cd_ht(-1);
        th.set_cd_hu(-1);
        th.set_cd_mt(-1);
        th.set_cd_mu(-1);
        th.set_cd_unit("days ago".into());
        th.set_cd_dim_hm(true);
        th.set_cd_words(SharedString::from(if days == 1 {
            "Yesterday".to_string()
        } else {
            format!("{days} days ago")
        }));
        th.set_cd_foot("This date has passed".into());
    }
}

/// Recompute the Month glance from today + the browse offset. Facts only — no calendar.
/// Builds the 7x6 Monday-first grid as a model. Called at startup, on reveal, on the
/// next/prev/today buttons, and when the day rolls over while in front.
fn month_update(ui: &AppWindow, state: &Rc<RefCell<State>>) {
    use chrono::{Datelike, Local, NaiveDate};
    fn days_in_month(y: i32, m: u32) -> u32 {
        let (ny, nm) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
        NaiveDate::from_ymd_opt(ny, nm, 1).unwrap().pred_opt().unwrap().day()
    }
    let off = state.borrow().month_off;
    let today = Local::now().date_naive();
    let sel = today + chrono::Duration::days(off as i64);
    let th = ui.global::<Theme>();
    th.set_mg_day(sel.day() as i32);
    th.set_mg_weekday(SharedString::from(sel.format("%A").to_string()));
    th.set_mg_month_title(SharedString::from(sel.format("%B %Y").to_string()));
    th.set_mg_ticket_month(SharedString::from(sel.format("%b %Y").to_string()));
    th.set_mg_week(sel.iso_week().week() as i32);
    th.set_mg_doy(sel.ordinal() as i32);
    let diy = NaiveDate::from_ymd_opt(sel.year(), 12, 31).unwrap().ordinal() as i32;
    th.set_mg_diy(diy);
    th.set_mg_left(diy - sel.ordinal() as i32);
    th.set_mg_year(sel.year());
    th.set_mg_browsing(off != 0);
    // 7x6 grid, Monday-first. ponytail: week starts Monday; the Windows first-day
    // setting is a later platform read (flagged to Designer).
    let first = NaiveDate::from_ymd_opt(sel.year(), sel.month(), 1).unwrap();
    let lead = first.weekday().num_days_from_monday() as i32;
    let ndays = days_in_month(sel.year(), sel.month()) as i32;
    let same_month = sel.year() == today.year() && sel.month() == today.month();
    let mut cells: Vec<MonthCell> = Vec::with_capacity(42);
    for i in 0..42 {
        let k = i - lead + 1;
        if k < 1 || k > ndays {
            cells.push(MonthCell { d: 0, now: false, sel: false });
        } else {
            cells.push(MonthCell {
                d: k,
                now: same_month && k == today.day() as i32,
                sel: k == sel.day() as i32,
            });
        }
    }
    th.set_mg_cells(ModelRc::new(VecModel::from(cells)));
}

/// Height a slot occupies by size (roundtable: S 132, M 168, L 360).
fn widget_slot_h(size: u8) -> f32 {
    match size {
        0 => 132.0,
        1 => 168.0,
        _ => 360.0,
    }
}

/// Rebuild the widget stack from config: keep the list in order, cap to what fits the
/// region height, and set the geometry the host + grid read. Called at startup, on
/// reveal, and after a toggle/size change — never on a timer.
fn widgets_rebuild(ui: &AppWindow, state: &Rc<RefCell<State>>) {
    const GAP: f32 = 16.0;
    let (on, list) = {
        let c = &state.borrow().cfg;
        (c.widgets, c.widgets_list.clone())
    };
    // Region height budget from the window (falls back to the default drawer height).
    let scale = ui.window().scale_factor().max(0.1);
    let win_h = ui.window().size().height as f32 / scale;
    let region_h = (win_h - 190.0).max(132.0);

    let mut tiles: Vec<WidgetTile> = Vec::new();
    let mut kind_size = [-1i32; 9];
    let mut used = 0.0f32;
    let mut any_wide = false;
    if on {
        for s in &list {
            let h = widget_slot_h(s.size);
            let need = if tiles.is_empty() { h } else { used + GAP + h };
            if need > region_h {
                continue; // doesn't fit — dropped; the picker disables toggling more
            }
            used = need;
            if s.size > 0 {
                any_wide = true;
            }
            let k = config::widget_kind_index(&s.kind);
            if (0..9).contains(&k) {
                kind_size[k as usize] = s.size as i32;
            }
            tiles.push(WidgetTile {
                kind: k,
                size: s.size as i32,
            });
        }
    }
    let stack_w = if tiles.is_empty() {
        0.0
    } else if any_wide {
        392.0
    } else {
        132.0
    };
    // "full" = even a small (132) widget can't be added on top of what's kept.
    let full = on && {
        let need = if tiles.is_empty() { 132.0 } else { used + GAP + 132.0 };
        need > region_h
    };

    // Position of each kind in the saved order, for dimming the ↑/↓ reorder arrows
    // at the ends (index = kind, value = slot index in widgets_list, -1 = off).
    let mut kind_pos = [-1i32; 9];
    for (i, s) in list.iter().enumerate() {
        let k = config::widget_kind_index(&s.kind);
        if (0..9).contains(&k) {
            kind_pos[k as usize] = i as i32;
        }
    }
    let on_count = if on { list.len() as i32 } else { 0 };

    ui.set_widgets_list(ModelRc::new(VecModel::from(tiles)));
    ui.set_widget_kind_size(ModelRc::new(VecModel::from(kind_size.to_vec())));
    ui.set_widget_kind_pos(ModelRc::new(VecModel::from(kind_pos.to_vec())));
    ui.set_widget_on_count(on_count);
    ui.set_widget_stack_w(stack_w);
    ui.set_widget_stack_h(used);
    ui.set_widget_region_w(if stack_w > 0.0 { stack_w + 48.0 } else { 0.0 });
    ui.set_widgets_full(full);
}

/// Recompute the Clock widget: local time always, plus a manually-set second zone
/// (fixed UTC offset — no tz database, no DST shifts). Called at startup, on reveal,
/// each minute while in front, and after an edit. Pure offset math lives in `clock`.
fn clock_update(ui: &AppWindow, state: &Rc<RefCell<State>>) {
    use chrono::{Duration, Local, Offset, Timelike};
    let (zone, name, offset, analog, scrub) = {
        let c = &state.borrow().cfg;
        (
            c.clock_zone,
            c.clock_name.clone(),
            c.clock_offset,
            c.clock_analog,
            state.borrow().clk_scrub,
        )
    };
    let th = ui.global::<Theme>();
    th.set_ck_analog(analog);
    let now = Local::now();
    let here_off = now.offset().fix().local_minus_utc() / 60; // minutes from UTC
    let here_now = now.hour() as i32 * 60 + now.minute() as i32;
    // Shown HERE time: the planned minute while scrubbing, else live. Planning stays
    // within today's 0..1440, so here never crosses its own calendar day.
    let here_shown = scrub.unwrap_or(here_now);
    th.set_ck_here_hh(here_shown / 60);
    th.set_ck_here_mm(here_shown % 60);
    th.set_ck_here_date(SharedString::from(now.format("%a %-d %b").to_string()));
    th.set_ck_here_off(SharedString::from(clock::fmt_offset(here_off)));
    th.set_ck_cur_frac(here_shown as f32 / 1440.0);

    th.set_ck_has_zone(zone);
    th.set_ck_raw_name(SharedString::from(name.clone()));
    th.set_ck_raw_off(SharedString::from(if zone {
        clock::fmt_offset(offset).trim_start_matches("UTC").to_string()
    } else {
        String::new()
    }));

    // Unwrap hand angles so 59→00 rolls forward, not back 354°. NaN = first set.
    let set_ang = |st: &Rc<RefCell<State>>, idx: usize, target: f32| -> f32 {
        let prev = st.borrow().clk_ang[idx];
        let v = if prev.is_nan() {
            target
        } else {
            prev + (((target - prev) % 360.0) + 540.0) % 360.0 - 180.0
        };
        st.borrow_mut().clk_ang[idx] = v;
        v
    };
    let hand_angles = |m: i32| ((m % 720) as f32 * 0.5, (m % 60) as f32 * 6.0);

    let (hh_a, mh_a) = hand_angles(here_shown);
    th.set_ck_here_hh_ang(set_ang(state, 0, hh_a));
    th.set_ck_here_mh_ang(set_ang(state, 1, mh_a));

    if !zone {
        th.set_ck_plan_text(SharedString::from("Add a second zone to plan across both"));
        return;
    }

    let delta = offset - here_off; // there is `delta` minutes ahead of here
    let there_raw = here_shown + delta;
    let there_cross = there_raw.div_euclid(1440); // -1 yesterday, 0 same, +1 tomorrow
    let there_shown = there_raw.rem_euclid(1440);
    th.set_ck_there_hh(there_shown / 60);
    th.set_ck_there_mm(there_shown % 60);
    th.set_ck_there_name(SharedString::from(if name.trim().is_empty() {
        clock::fmt_offset(offset)
    } else {
        name.clone()
    }));
    let (t_hh_a, t_mh_a) = hand_angles(there_shown);
    th.set_ck_there_hh_ang(set_ang(state, 2, t_hh_a));
    th.set_ck_there_mh_ang(set_ang(state, 3, t_mh_a));

    let there_date = now.date_naive() + Duration::days(there_cross as i64);
    let day_word = match there_cross {
        1 => " · tomorrow",
        -1 => " · yesterday",
        _ => "",
    };
    th.set_ck_there_date(SharedString::from(format!(
        "{}{}",
        there_date.format("%a %-d %b"),
        day_word
    )));
    th.set_ck_there_off(SharedString::from(clock::fmt_offset(offset)));
    th.set_ck_there_day(clock::is_day((there_shown / 60) as u32));
    th.set_ck_diff_words(SharedString::from(clock::diff_words(delta)));

    // S caption uses the LIVE weekday + difference (a constant relationship).
    let live_cross = (here_now + delta).div_euclid(1440);
    let live_there_date = now.date_naive() + Duration::days(live_cross as i64);
    th.set_ck_scap(SharedString::from(format!(
        "{} · {}",
        live_there_date.format("%a"),
        clock::fmt_diff(delta)
    )));

    // There's night bands on the here-axis: there's day window 06:00–18:00 maps to
    // here-minutes [360 − delta, 1080 − delta].
    let bands = clock::night_bands(360 - delta, 1080 - delta);
    let (n1, n2) = (bands.first().copied(), bands.get(1).copied());
    th.set_ck_there_n1x(n1.map_or(0.0, |b| b.0));
    th.set_ck_there_n1w(n1.map_or(0.0, |b| b.1));
    th.set_ck_there_n2x(n2.map_or(0.0, |b| b.0));
    th.set_ck_there_n2w(n2.map_or(0.0, |b| b.1));

    // Footer: the plan sentence while scrubbing, else the live relationship.
    let plan = if scrub.is_some() {
        format!(
            "Planned: {:02}:{:02} here is {:02}:{:02} there",
            here_shown / 60,
            here_shown % 60,
            there_shown / 60,
            there_shown % 60
        )
    } else {
        let disp = if name.trim().is_empty() {
            clock::fmt_offset(offset)
        } else {
            name
        };
        format!("{} is {}", disp, clock::diff_words(delta))
    };
    th.set_ck_plan_text(SharedString::from(plan));
}

/// Read battery + fixed-disk free space ONCE and publish it to the System glance.
/// Called only on reveal + startup — no polling, no timers (see src/sysinfo.rs).
fn system_update(ui: &AppWindow, _state: &Rc<RefCell<State>>) {
    use chrono::{Local, Timelike};
    let info = sysinfo::read();
    let th = ui.global::<Theme>();
    let now = Local::now();
    th.set_sys_read_at(SharedString::from(format!("{:02}:{:02}", now.hour(), now.minute())));

    let na = |title: &str| SysCell {
        kind: 2,
        title: title.into(),
        big: "—".into(),
        unit: "".into(),
        sub: "Couldn't read".into(),
        low: false,
        frac: 0.0,
    };

    let mut cells: Vec<SysCell> = Vec::new();
    if let Some(b) = &info.battery {
        let low = sysinfo::battery_low(b.pct, b.status);
        let sub = match b.status {
            sysinfo::BatStatus::Charging => "Charging".to_string(),
            sysinfo::BatStatus::Full => "Plugged in · full".to_string(),
            sysinfo::BatStatus::Discharging => match b.minutes_left {
                Some(m) => format!("{}{} left", if low { "Low · " } else { "" }, sysinfo::hm(m)),
                None => "On battery".to_string(),
            },
        };
        cells.push(SysCell {
            kind: 0,
            title: "Battery".into(),
            big: b.pct.to_string().into(),
            unit: "%".into(),
            sub: sub.into(),
            low,
            frac: b.pct as f32 / 100.0,
        });
    }
    for d in &info.drives {
        let (fv, fu) = sysinfo::gb_label(d.free_gib);
        let (sv, su) = sysinfo::gb_label(d.size_gib);
        let low = sysinfo::disk_low(d.free_gib, d.size_gib);
        let used = if d.size_gib > 0.0 {
            (1.0 - d.free_gib / d.size_gib) as f32
        } else {
            0.0
        };
        let where_ = if d.label.trim().is_empty() {
            d.letter.clone()
        } else {
            format!("{} ({})", d.label, d.letter)
        };
        cells.push(SysCell {
            kind: 1,
            title: format!("Free on {where_}").into(),
            big: fv.into(),
            unit: fu.into(),
            sub: format!("{}of {} {}", if low { "Low · " } else { "" }, sv, su).into(),
            low,
            frac: used,
        });
    }

    let hero0 = cells.first().cloned().unwrap_or_else(|| na("Battery"));
    let hero1 = cells.get(1).cloned().unwrap_or_else(|| na("Disk"));
    th.set_sys_hero0(hero0);
    th.set_sys_hero1(hero1);
    // L layout drive list: every drive (kind 1), or a "couldn't read" row if none.
    let list: Vec<SysCell> = cells.iter().filter(|c| c.kind == 1).cloned().collect();
    let list = if list.is_empty() { vec![na("Disk")] } else { list };
    th.set_sys_list(ModelRc::new(VecModel::from(list)));
}

/// Read the csage account-usage cache ONCE and publish it to the Claude-usage widget.
/// Called only on reveal + startup — no polling, no subprocess, no network (see
/// src/csage.rs). Does nothing (and never opens the file) unless the widget is on, so a
/// clean install reads nothing. The account display NAME is decided here: the user's
/// label, or "Account N" when hide-names is on (default) or no label is set — the email
/// in the cache is never read.
fn csage_update(ui: &AppWindow, state: &Rc<RefCell<State>>) {
    let th = ui.global::<Theme>();
    let (on, hide, labels) = {
        let s = state.borrow();
        let on = s.cfg.widgets && s.cfg.widgets_list.iter().any(|w| w.kind == "claude_usage");
        (on, s.cfg.csage_hide_names, s.cfg.csage_labels.clone())
    };
    if !on {
        th.set_cs_found(false);
        th.set_cs_accounts(ModelRc::new(VecModel::from(Vec::<CsageAcct>::new())));
        return;
    }
    let snap = csage::read();
    let now = chrono::Utc::now().timestamp();
    let bar = |l: &Option<csage::Limit>| -> (f32, SharedString, SharedString) {
        match l {
            Some(l) => {
                let (frac, pct, left) = csage::describe(l, now);
                (frac, pct.into(), left.into())
            }
            None => (0.0, "?".into(), "".into()),
        }
    };
    let rows: Vec<CsageAcct> = snap
        .accounts
        .iter()
        .map(|a| {
            // the user's label, unless hide-names is on or there's no label → "Account N"
            let label = labels.get(&a.slot.to_string()).cloned().unwrap_or_default();
            let name = if !hide && !label.trim().is_empty() {
                label.clone()
            } else {
                format!("Account {}", a.slot)
            };
            let (h5f, h5p, _) = bar(&a.five_hour);
            let (wkf, wkp, wkl) = bar(&a.week);
            CsageAcct {
                slot: a.slot,
                label: label.into(),
                name: name.into(),
                h5_frac: h5f,
                h5_pct: h5p,
                wk_frac: wkf,
                wk_pct: wkp,
                wk_left: wkl,
                problem: a.problem.clone().into(),
            }
        })
        .collect();
    th.set_cs_found(!rows.is_empty());
    th.set_cs_accounts(ModelRc::new(VecModel::from(rows)));
}

fn update_sky(ui: &AppWindow, state: &Rc<RefCell<State>>) {
    let hour = local_hour();
    let s = sky::at(hour);
    let t = ui.global::<Theme>();
    // Contrast fix: refresh the widget pane stops for the current phase.
    let (pb1, pb2) = pane_stops(t.get_bg(), hour);
    t.set_pane_bk1(pb1);
    t.set_pane_bk2(pb2);
    // The shared frosted material (FrostPane): phase scrim tint + sun-side shadow.
    let (scrim, sign) = pane_scrim(t.get_bg(), hour);
    let fm = ui.global::<FrostMat>();
    fm.set_scrim(scrim);
    fm.set_shadow_sign(sign);
    // Day arc clock: advance real-hour, and keep day-hour on it unless the user is scrubbing.
    t.set_real_hour(hour);
    if !t.get_day_scrubbing() {
        t.set_day_hour(hour);
    }
    t.set_sky_top(sky::color(s.top));
    t.set_sky_mid(sky::color(s.mid));
    t.set_sky_bottom(sky::color(s.bottom));
    t.set_cloud_color(sky::color(s.cloud));
    t.set_cloud_shade(sky::color(s.cloud_shade));
    t.set_night(s.night);
    t.set_sun_on(s.sun.is_some());
    let (sx, sy) = s.sun.unwrap_or((0.5, 0.0));
    t.set_sun_x(sx);
    t.set_sun_y(sy);
    t.set_moon_on(s.moon.is_some());
    let (mx, my) = s.moon.unwrap_or((0.5, 0.0));
    t.set_moon_x(mx);
    t.set_moon_y(my);
    let w = (state.borrow().area_w / 10).max(32);
    let h = (w * 9 / 16).max(18);
    t.set_sky_frost(Image::from_rgba8(sky::frost(&s, w, h)));
    t.set_sky_frost_w(w as f32);
    refresh_frost(ui);
}

/// Points the glass panels at the frost picture for the current background.
fn refresh_frost(ui: &AppWindow) {
    let t = ui.global::<Theme>();
    let logical_w = ui.window().size().width as f32 / ui.window().scale_factor().max(0.5);
    let logical_w = logical_w.max(320.0);
    match t.get_bg() {
        0 => {
            t.set_frost(t.get_sky_frost());
            t.set_frost_ratio(t.get_sky_frost_w() / logical_w);
        }
        1 => {
            t.set_frost(t.get_wall_frost());
            t.set_frost_ratio(t.get_wall_frost_w() / logical_w);
        }
        _ => {
            t.set_frost(Image::default());
        }
    }
    // FrostPane draws the same patch folders do (one material); mirror it.
    let fm = ui.global::<FrostMat>();
    fm.set_patch(t.get_frost());
    fm.set_ratio(t.get_frost_ratio());
}

// ---------------- welcome ----------------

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

// ---------------- apps & groups ----------------

fn ingest(ui: &AppWindow, state: &Rc<RefCell<State>>, found: Vec<ScannedApp>, uses: HashMap<String, u32>) {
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
            apps.push(App { name: f.name, id: f.id, auto_cat, tint: f.tint, image, tags, os_uses });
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

/// Every group name (built-in and the user's own), in the user's order.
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

fn used(cfg: &Config, a: &App) -> bool {
    a.os_uses > 0 || cfg.usage.contains_key(&a.name) || cfg.favorites.contains(&a.name)
}

fn rank_weight(cfg: &Config, a: &App) -> f32 {
    cfg.frecency(&a.name) + (a.os_uses as f32).ln_1p() * 0.6
}

fn item(cfg: &Config, i: usize, a: &App) -> AppItem {
    AppItem {
        name: a.name.clone().into(),
        icon: a.image.clone(),
        tint: slint::Color::from_rgb_u8(a.tint[0], a.tint[1], a.tint[2]),
        id: i as i32,
        fav: cfg.favorites.contains(&a.name),
        hidden: cfg.hidden.contains(&a.name),
    }
}

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}

/// Rebuilds every list the UI shows from the apps and settings.
fn rebuild(ui: &AppWindow, state: &Rc<RefCell<State>>) {
    let s = state.borrow();
    let cfg = &s.cfg;
    let order = ordered_groups(cfg);
    let used_count = s.apps.iter().filter(|a| used(cfg, a)).count();
    let focus_on = cfg.focus && used_count >= 8;
    let shown = |a: &App| !cfg.hidden.contains(&a.name) && (!focus_on || used(cfg, a));

    let mut groups: Vec<Group> = Vec::new();
    let mut push = |groups: &mut Vec<Group>, name: String, apps: Vec<AppItem>| {
        if apps.is_empty() {
            return;
        }
        let index = groups.len() as i32;
        groups.push(Group { name: name.into(), count: apps.len() as i32, apps: model(apps), index });
    };

    // Favorites first, in the order they were starred.
    let favs: Vec<AppItem> = cfg
        .favorites
        .iter()
        .filter_map(|n| s.apps.iter().position(|a| &a.name == n))
        .filter(|&i| !cfg.hidden.contains(&s.apps[i].name))
        .map(|i| item(cfg, i, &s.apps[i]))
        .collect();
    push(&mut groups, "Favorites".into(), favs);
    for g in &order {
        let mut apps: Vec<(usize, &App)> = s.apps.iter().enumerate().filter(|(_, a)| shown(a) && &group_of(cfg, a, &order) == g).collect();
        if focus_on {
            apps.sort_by(|x, y| rank_weight(cfg, y.1).partial_cmp(&rank_weight(cfg, x.1)).unwrap_or(std::cmp::Ordering::Equal));
        }
        push(&mut groups, display_name(cfg, g), apps.into_iter().map(|(i, a)| item(cfg, i, a)).collect());
    }
    if focus_on {
        let rest: Vec<AppItem> = s
            .apps
            .iter()
            .enumerate()
            .filter(|(_, a)| !cfg.hidden.contains(&a.name) && !used(cfg, a))
            .map(|(i, a)| item(cfg, i, a))
            .collect();
        push(&mut groups, "Everything else".into(), rest);
    }

    let first = |g: &Group, n: usize| -> Group {
        let apps: Vec<AppItem> = g.apps.iter().take(n).collect();
        Group { name: g.name.clone(), apps: model(apps), count: g.count, index: g.index }
    };

    // Most used: Tara's own launches plus Windows' history.
    let mut ranked: Vec<(usize, f32)> = s
        .apps
        .iter()
        .enumerate()
        .filter(|(_, a)| !cfg.hidden.contains(&a.name))
        .map(|(i, a)| (i, rank_weight(cfg, a)))
        .filter(|(_, w)| *w > 0.0)
        .collect();
    ranked.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    let mut picks: Vec<usize> = ranked.iter().map(|(i, _)| *i).collect();
    if picks.len() < 12 {
        for g in &order {
            if let Some((i, _)) = s.apps.iter().enumerate().find(|(i, a)| shown(a) && &group_of(cfg, a, &order) == g && !picks.contains(i)) {
                picks.push(i);
            }
        }
    }
    let for_you: Vec<AppItem> = picks.iter().take(12).map(|&i| item(cfg, i, &s.apps[i])).collect();
    let next_up = Group { name: "Most used".into(), count: 5, apps: model(for_you.iter().take(5).cloned().collect()), index: -1 };

    let lib: Vec<Group> = groups.iter().take(12).map(|g| first(g, 4)).collect();
    let left: Vec<Group> = groups.iter().take(4).map(|g| first(g, 5)).collect();
    let mut right: Vec<Group> = vec![next_up];
    right.extend(groups.iter().skip(4).take(3).map(|g| first(g, 5)));

    // Customize sheet
    let cz_groups: Vec<GroupRow> = order
        .iter()
        .enumerate()
        .map(|(gi, g)| GroupRow {
            name: display_name(cfg, g).into(),
            count: s.apps.iter().filter(|a| !cfg.hidden.contains(&a.name) && &group_of(cfg, a, &order) == g).count() as i32,
            custom: cfg.custom_groups.contains(g),
            index: gi as i32,
        })
        .collect();
    let q = s.cz_query.trim().to_lowercase();
    let cz_apps: Vec<AppRow> = s
        .apps
        .iter()
        .enumerate()
        .filter(|(_, a)| q.is_empty() || a.name.to_lowercase().contains(&q))
        .map(|(i, a)| AppRow { app: item(cfg, i, a), group: display_name(cfg, &group_of(cfg, a, &order)).into(), used: used(cfg, a) })
        .collect();

    ui.set_lib_groups(model(lib));
    ui.set_shelf_left(model(left));
    ui.set_shelf_right(model(right));
    ui.set_for_you(model(for_you));
    ui.set_groups(model(groups));
    ui.set_cat_names(model(order.iter().map(|g| SharedString::from(display_name(cfg, g))).collect()));
    ui.set_cz_groups(model(cz_groups));
    ui.set_cz_apps(model(cz_apps));
    ui.set_cz_note(
        if cfg.focus && !focus_on {
            "Not enough history yet, so everything is shown. Star apps or open a few from Tara.".into()
        } else if focus_on {
            format!("Showing the {used_count} apps you use. The rest are in Everything else and in search.").into()
        } else {
            "Showing every app.".into()
        },
    );
}

fn run_search(ui: &AppWindow, state: &Rc<RefCell<State>>, q: &str) {
    let s = state.borrow();
    let idx: Vec<usize> = (0..s.apps.len()).filter(|&i| !s.cfg.hidden.contains(&s.apps[i].name)).collect();
    let items: Vec<search::Searchable> = idx
        .iter()
        .map(|&i| {
            let a = &s.apps[i];
            search::Searchable { name: &a.name, tags: &a.tags, frecency: rank_weight(&s.cfg, a) }
        })
        .collect();
    let hits: Vec<AppItem> = search::rank(q, &items, 8).into_iter().map(|k| item(&s.cfg, idx[k], &s.apps[idx[k]])).collect();
    ui.set_results(model(hits));
}

fn save_and_rebuild(ui: &AppWindow, state: &Rc<RefCell<State>>) {
    state.borrow().cfg.save();
    rebuild(ui, state);
}

fn restart() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::process::Command::new(exe).spawn();
    }
    let _ = slint::quit_event_loop();
}

fn wire_callbacks(ui: &AppWindow, state: &Rc<RefCell<State>>) {
    macro_rules! on {
        ($setter:ident, |$ui:ident, $st:ident $(, $arg:ident : $ty:ty)*| $body:block) => {{
            let weak = ui.as_weak();
            #[allow(unused_variables)]
            let $st = state.clone();
            ui.$setter(move |$($arg),*| {
                #[allow(unused_variables)]
                let Some($ui) = weak.upgrade() else { return };
                $body
            });
        }};
    }

    on!(on_query_edited, |ui, st, q: SharedString| {
        run_search(&ui, &st, &q);
    });
    on!(on_launch, |ui, st, idx: i32| {
        let (id, name) = {
            let s = st.borrow();
            match s.apps.get(idx as usize) {
                Some(a) => (a.id.clone(), a.name.clone()),
                None => return,
            }
        };
        platform::launch(&id);
        let show_hint = {
            let mut s = st.borrow_mut();
            s.cfg.record_launch(&name);
            // First few launches: show the "Alt + Space brings Tara back" hint while Tara
            // recedes, so a new user learns how to re-summon it. No timer, no extra reads.
            let show = s.cfg.note_altspace_hint();
            s.cfg.save();
            show
        };
        if show_hint {
            ui.set_show_altspace_hint(true);
        }
        let weak2 = ui.as_weak();
        let st2 = st.clone();
        slint::Timer::single_shot(Duration::from_millis(700), move || {
            if let Some(ui) = weak2.upgrade() {
                rebuild(&ui, &st2);
                go_back(&ui);
            }
        });
    });
    on!(on_handoff, |ui, st, q: SharedString| {
        // Read the chosen browser (may be None) and hand off. The typed text is
        // passed straight to handoff and never logged or stored.
        let browser = st.borrow().cfg.browser.clone();
        handoff::perform(q.as_str(), browser.as_deref().map(std::path::Path::new));
    });
    on!(on_set_layout, |ui, st, l: i32| {
        ui.set_layout(l);
        st.borrow_mut().cfg.layout = l;
        st.borrow().cfg.save();
    });
    on!(on_set_look, |ui, st, i: i32| {
        let name = look::name_of(i);
        {
            let mut s = st.borrow_mut();
            s.cfg.look = name.to_string();
            s.cfg.save();
        }
        ui.set_look_index(apply_look(&ui, name));
    });
    on!(on_set_icons, |ui, st, v: i32| {
        ui.global::<Theme>().set_icon_style(v);
        st.borrow_mut().cfg.icon_style = v;
        st.borrow().cfg.save();
    });
    on!(on_set_motion, |ui, st, v: i32| {
        ui.global::<Theme>().set_motion(v);
        ui.global::<WidgetMotion>().set_reduced(v == 2);
        st.borrow_mut().cfg.motion = v;
        st.borrow().cfg.save();
    });
    on!(on_set_background, |ui, st, v: i32| {
        let name = ["sky", "wallpaper", "live"][v.clamp(0, 2) as usize].to_string();
        let was_live = st.borrow().cfg.background == "live";
        st.borrow_mut().cfg.background = name;
        st.borrow().cfg.save();
        if was_live || v == 2 {
            // switching in or out of see-through needs a fresh window
            restart();
        } else {
            ui.global::<Theme>().set_bg(v);
            refresh_frost(&ui);
        }
    });
    on!(on_set_focus, |ui, st, v: bool| {
        st.borrow_mut().cfg.focus = v;
        ui.set_focus_mode(v);
        save_and_rebuild(&ui, &st);
    });
    on!(on_set_widgets, |ui, st, v: bool| {
        st.borrow_mut().cfg.widgets = v;
        ui.set_widgets_on(v);
        st.borrow().cfg.save();
        widgets_rebuild(&ui, &st);
        if v && st.borrow().cfg.widgets_list.iter().any(|w| w.kind == "now_playing") {
            media::start(ui.as_weak());
        }
    });
    on!(on_set_startup, |ui, st, v: bool| {
        // Write/remove the HKCU Run entry, and only persist/show the new value if the
        // OS write actually succeeded — otherwise the toggle would read "on" with no
        // Run entry behind it. On failure we keep the previous value and say so.
        let previous = st.borrow().cfg.startup;
        let ok = match std::env::current_exe() {
            Ok(exe) => startup::set_enabled(v, &exe),
            Err(_) => false,
        };
        if !ok {
            eprintln!(
                "Tara: 'Start with Windows' left unchanged — the Windows registry write did not succeed."
            );
        }
        let resolved = startup::resolved_state(previous, v, ok);
        st.borrow_mut().cfg.startup = resolved;
        ui.global::<Theme>().set_startup(resolved);
        st.borrow().cfg.save();
    });
    on!(on_set_start_hidden, |ui, st, v: bool| {
        // "Start hidden" reuses overlay mode (hidden until the hotkey). Applies on
        // the next launch; we store it and mirror it in the Settings control.
        st.borrow_mut().cfg.mode = if v { "overlay".into() } else { "desktop".into() };
        ui.global::<Theme>().set_overlay(v);
        st.borrow().cfg.save();
    });
    on!(on_toggle_widget, |ui, st, kind: i32, on: bool| {
        let name = config::widget_kind_name(kind);
        {
            let mut s = st.borrow_mut();
            if on {
                if !s.cfg.widgets_list.iter().any(|w| w.kind == name) {
                    s.cfg.widgets_list.push(config::WidgetSlot {
                        kind: name.clone(),
                        size: 1,
                    });
                }
            } else {
                s.cfg.widgets_list.retain(|w| w.kind != name);
            }
            s.cfg.save();
        }
        widgets_rebuild(&ui, &st);
        if on && kind == 1 {
            media::start(ui.as_weak());
        }
    });
    on!(on_set_slot_size, |ui, st, kind: i32, size: i32| {
        let name = config::widget_kind_name(kind);
        {
            let mut s = st.borrow_mut();
            let sz = size.clamp(0, 2) as u8;
            for w in s.cfg.widgets_list.iter_mut() {
                if w.kind == name {
                    w.size = sz;
                }
            }
            s.cfg.save();
        }
        widgets_rebuild(&ui, &st);
    });
    on!(on_move_widget, |ui, st, kind: i32, delta: i32| {
        let name = config::widget_kind_name(kind);
        {
            let mut s = st.borrow_mut();
            if s.cfg.move_widget(&name, delta) {
                s.cfg.save();
            }
        }
        widgets_rebuild(&ui, &st);
    });
    on!(on_np_set_hide_titles, |ui, st, v: bool| {
        st.borrow_mut().cfg.np_hide_titles = v;
        ui.set_np_hide_titles(v);
        st.borrow().cfg.save();
    });
    on!(on_focus_set, |ui, st, f: f32| {
        // Dial release / keyboard: set the focus length. Not persisted (a timer is
        // session state, not a preference).
        let m = f.max(0.0).min(60.0);
        {
            let mut s = st.borrow_mut();
            s.focus_set_min = m.round() as i32;
            s.focus_end = None;
        }
        let th = ui.global::<Theme>();
        th.set_focus_running(false);
        th.set_focus_done(false);
        th.set_focus_disp(m);
        th.set_focus_remaining((m * 60.0).round() as i32);
        th.set_focus_status(SharedString::from(if m <= 0.0 { "Set a time" } else { "Ready" }));
    });
    on!(on_focus_toggle, |ui, st| {
        let th = ui.global::<Theme>();
        if th.get_focus_running() {
            th.set_focus_running(false);
            st.borrow_mut().focus_end = None;
            th.set_focus_status("Paused".into());
            return;
        }
        let secs = if th.get_focus_done() {
            st.borrow().focus_set_min * 60
        } else {
            th.get_focus_remaining()
        };
        if secs <= 0 {
            return;
        }
        let end = std::time::Instant::now() + std::time::Duration::from_secs(secs as u64);
        st.borrow_mut().focus_end = Some(end);
        th.set_focus_running(true);
        th.set_focus_done(false);
        th.set_focus_remaining(secs);
        th.set_focus_disp(secs as f32 / 60.0);
        th.set_focus_status(SharedString::from(format!("Ends {}", ends_hhmm(secs))));
    });
    on!(on_focus_reset, |ui, st| {
        let m = st.borrow().focus_set_min;
        st.borrow_mut().focus_end = None;
        let th = ui.global::<Theme>();
        th.set_focus_running(false);
        th.set_focus_done(false);
        th.set_focus_remaining(m * 60);
        th.set_focus_disp(m as f32);
        th.set_focus_status("Ready".into());
    });
    on!(on_cd_save, |ui, st, name: SharedString, date: SharedString| {
        // Typed target date: validate (chrono) before persisting. Empty = clear the date.
        // An invalid non-empty date keeps the old one, so a typo never wipes a good date.
        let date = date.trim().to_string();
        let valid = date.is_empty()
            || chrono::NaiveDate::parse_from_str(&date, "%Y-%m-%d").is_ok();
        {
            let mut s = st.borrow_mut();
            s.cfg.countdown_name = name.trim().to_string();
            if valid {
                s.cfg.countdown_date = date;
            }
            s.cfg.save();
        }
        countdown_update(&ui, &st);
    });
    on!(on_mg_next, |ui, st| {
        st.borrow_mut().month_off += 1;
        month_update(&ui, &st);
    });
    on!(on_mg_prev, |ui, st| {
        st.borrow_mut().month_off -= 1;
        month_update(&ui, &st);
    });
    on!(on_mg_today, |ui, st| {
        st.borrow_mut().month_off = 0;
        month_update(&ui, &st);
    });
    on!(on_ck_save, |ui, st, name: SharedString, off: SharedString| {
        // Typed UTC offset: validate before persisting. A bad offset keeps the old
        // zone (so a typo never clears a good one) but still saves the label.
        let parsed = clock::parse_offset(off.as_str());
        {
            let mut s = st.borrow_mut();
            s.cfg.clock_name = name.trim().to_string();
            if let Some(min) = parsed {
                s.cfg.clock_offset = min;
                s.cfg.clock_zone = true;
            }
            s.cfg.save();
        }
        clock_update(&ui, &st);
    });
    on!(on_ck_remove, |ui, st| {
        {
            let mut s = st.borrow_mut();
            s.cfg.clock_zone = false;
            s.cfg.clock_name.clear();
            s.cfg.save();
        }
        clock_update(&ui, &st);
    });
    on!(on_ck_scrub, |ui, st, f: f32| {
        // 1:1 drag: plan to this fraction of the day (clamped to 00:00–23:45).
        let m = ((f * 1440.0).round() as i32).clamp(0, 1425);
        st.borrow_mut().clk_scrub = Some(m);
        ui.global::<Theme>().set_ck_scrubbing(true);
        clock_update(&ui, &st);
    });
    on!(on_ck_scrub_end, |ui, st, f: f32| {
        // Release: spring to the nearest 15 minutes and keep the plan.
        let raw = (f * 1440.0).round() as i32;
        let m = ((raw as f32 / 15.0).round() as i32 * 15).clamp(0, 1425);
        st.borrow_mut().clk_scrub = Some(m);
        ui.global::<Theme>().set_ck_scrubbing(false);
        clock_update(&ui, &st);
    });
    on!(on_ck_now, |ui, st| {
        st.borrow_mut().clk_scrub = None;
        ui.global::<Theme>().set_ck_scrubbing(false);
        clock_update(&ui, &st);
    });
    on!(on_ck_set_analog, |ui, st, on: bool| {
        {
            let mut s = st.borrow_mut();
            s.cfg.clock_analog = on;
            s.cfg.save();
        }
        clock_update(&ui, &st);
    });
    on!(on_cs_set_hide_names, |ui, st, hide: bool| {
        {
            let mut s = st.borrow_mut();
            s.cfg.csage_hide_names = hide;
            s.cfg.save();
        }
        ui.global::<Theme>().set_cs_hide_names(hide);
        csage_update(&ui, &st);
    });
    on!(on_cs_set_label, |ui, st, slot: i32, label: SharedString| {
        // The user's own label for a slot. Trim + cap the length; an empty label clears
        // the entry (falls back to "Account N"). Slot must be a positive number.
        if slot <= 0 {
            return;
        }
        let label: String = label.trim().chars().take(40).collect();
        {
            let mut s = st.borrow_mut();
            if label.is_empty() {
                s.cfg.csage_labels.remove(&slot.to_string());
            } else {
                s.cfg.csage_labels.insert(slot.to_string(), label);
            }
            s.cfg.save();
        }
        csage_update(&ui, &st);
    });
    on!(on_np_toggle, |ui, st| {
        // Real session: let the OS flip the state; the event updates np-playing.
        if media::active() {
            media::toggle();
            return;
        }
        let th = ui.global::<Theme>();
        th.set_np_playing(!th.get_np_playing());
    });
    on!(on_np_next, |ui, st| {
        if media::active() {
            media::next();
            return;
        }
        let tracks = np_sample_tracks();
        let i = {
            let mut s = st.borrow_mut();
            s.np_i = (s.np_i + 1) % tracks.len();
            s.np_i
        };
        ui.set_np_track(tracks[i].clone());
        ui.set_np_pos(0);
    });
    on!(on_np_prev, |ui, st| {
        if media::active() {
            media::prev();
            return;
        }
        // within the first ~4s, "previous" restarts the track; otherwise go back one
        if ui.get_np_pos() > 4 {
            ui.set_np_pos(0);
            return;
        }
        let tracks = np_sample_tracks();
        let i = {
            let mut s = st.borrow_mut();
            s.np_i = (s.np_i + tracks.len() - 1) % tracks.len();
            s.np_i
        };
        ui.set_np_track(tracks[i].clone());
        ui.set_np_pos(0);
    });
    on!(on_np_seek, |ui, st, f: f32| {
        let dur = ui.get_np_track().duration;
        if media::active() {
            media::seek(f, dur);
            return;
        }
        let p = (f.clamp(0.0, 1.0) * dur as f32).round() as i32;
        ui.set_np_pos(p);
    });
    on!(on_replay, |ui, st| {
        let was = st.borrow().cfg.welcome;
        st.borrow_mut().cfg.welcome = true;
        start_welcome(&ui, &st);
        st.borrow_mut().cfg.welcome = was;
    });
    on!(on_to_desktop, |ui, st| {
        go_back(&ui);
    });
    ui.on_quit(|| {
        let _ = slint::quit_event_loop();
    });
    on!(on_move_app, |ui, st, idx: i32, gi: i32| {
        {
            let mut s = st.borrow_mut();
            let order = ordered_groups(&s.cfg);
            let Some(g) = order.get(gi as usize).cloned() else { return };
            let Some(name) = s.apps.get(idx as usize).map(|a| a.name.clone()) else { return };
            s.cfg.overrides.insert(name, g);
        }
        save_and_rebuild(&ui, &st);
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
        save_and_rebuild(&ui, &st);
        let q = ui.get_query();
        run_search(&ui, &st, &q);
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
        save_and_rebuild(&ui, &st);
    });
    on!(on_cz_search, |ui, st, q: SharedString| {
        st.borrow_mut().cz_query = q.to_string();
        rebuild(&ui, &st);
    });
    on!(on_group_rename, |ui, st, gi: i32, text: SharedString| {
        let text = text.trim().to_string();
        if text.is_empty() {
            return;
        }
        {
            let mut s = st.borrow_mut();
            let order = ordered_groups(&s.cfg);
            let Some(g) = order.get(gi as usize).cloned() else { return };
            if s.cfg.custom_groups.contains(&g) {
                if order.contains(&text) {
                    return;
                }
                for c in s.cfg.custom_groups.iter_mut().filter(|c| **c == g) {
                    *c = text.clone();
                }
                for v in s.cfg.overrides.values_mut().filter(|v| **v == g) {
                    *v = text.clone();
                }
                for o in s.cfg.group_order.iter_mut().filter(|o| **o == g) {
                    *o = text.clone();
                }
            } else {
                s.cfg.renames.insert(g, text);
            }
        }
        save_and_rebuild(&ui, &st);
    });
    on!(on_group_new, |ui, st| {
        {
            let mut s = st.borrow_mut();
            let order = ordered_groups(&s.cfg);
            let mut n = 1;
            let name = loop {
                let c = if n == 1 { "New group".to_string() } else { format!("New group {n}") };
                if !order.contains(&c) {
                    break c;
                }
                n += 1;
            };
            s.cfg.group_order = order;
            s.cfg.group_order.insert(0, name.clone());
            s.cfg.custom_groups.push(name);
        }
        save_and_rebuild(&ui, &st);
    });
    on!(on_group_delete, |ui, st, gi: i32| {
        {
            let mut s = st.borrow_mut();
            let order = ordered_groups(&s.cfg);
            let Some(g) = order.get(gi as usize).cloned() else { return };
            if !s.cfg.custom_groups.contains(&g) {
                return;
            }
            s.cfg.custom_groups.retain(|c| c != &g);
            s.cfg.overrides.retain(|_, v| v != &g);
            s.cfg.group_order.retain(|o| o != &g);
        }
        save_and_rebuild(&ui, &st);
    });
    on!(on_group_move, |ui, st, gi: i32, dir: i32| {
        {
            let mut s = st.borrow_mut();
            let mut order = ordered_groups(&s.cfg);
            let (a, b) = (gi, gi + dir);
            if a < 0 || b < 0 || a as usize >= order.len() || b as usize >= order.len() {
                return;
            }
            order.swap(a as usize, b as usize);
            s.cfg.group_order = order;
        }
        save_and_rebuild(&ui, &st);
    });
}
