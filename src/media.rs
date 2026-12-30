//! Real Windows "Now playing" via GSMTC (Global System Media Transport Controls).
//!
//! Event-driven: a background MTA thread owns the session manager, subscribes to
//! CurrentSessionChanged (manager) and MediaPropertiesChanged / PlaybackInfoChanged
//! / TimelinePropertiesChanged (session), and pushes a snapshot to the UI on each
//! event. No polling of the OS — the only per-second work is the existing gated UI
//! timer extrapolating the position while playing + in front (so it stops when Tara
//! is hidden, honouring M2).
//!
//! Privacy: in-memory only. Title/artist are set on UI properties and NEVER written
//! to disk or sent anywhere; the only stored preference is `np_hide_titles`. The
//! "Hide titles" toggle blanks the text on a shared screen.
//!
//! Controls (play/pause/skip/seek) drive the real session via Try*Async.
//!
//! ponytail: the bridge starts once and is never torn down — it's event-driven and
//!           ~0 cost while idle. Cover art is a title-hashed palette, not the real
//!           GSMTC thumbnail (decoding that stream is the upgrade path).
//!
//! UNVERIFIED AT RUNTIME: this env has no media session and no GUI. Confirmed to
//! COMPILE against windows 0.58; behaviour needs a real build with something playing.

#[cfg(windows)]
mod imp {
    use crate::{AppWindow, NpTrack, Theme};
    use slint::{Color, ComponentHandle};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Mutex;
    use windows::Foundation::{EventRegistrationToken, TypedEventHandler};
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSession as Session,
        GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as PlaybackStatus,
    };
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

    static STARTED: AtomicBool = AtomicBool::new(false);
    /// The current session, shared so UI-thread controls can drive it. GSMTC objects
    /// are agile (Send + Sync), so calling from the UI thread is fine.
    static SESSION: Mutex<Option<Session>> = Mutex::new(None);

    fn ticks_to_secs(t: i64) -> i32 {
        (t / 10_000_000) as i32 // TimeSpan is 100 ns ticks
    }

    /// Deterministic 3-colour cover + label from the title (no thumbnail decode).
    fn palette(title: &str) -> (Color, Color, Color, Color) {
        const P: [[(u8, u8, u8); 4]; 3] = [
            [(0x24, 0x34, 0x4f), (0xe9, 0xa8, 0x74), (0xf3, 0xd8, 0xa6), (0xff, 0x3d, 0x12)],
            [(0x2b, 0x6f, 0x8f), (0xd9, 0x54, 0x1e), (0xe9, 0xdf, 0xc4), (0xe9, 0xdf, 0xc4)],
            [(0x1b, 0x1d, 0x22), (0xff, 0x3d, 0x12), (0xec, 0xe5, 0xd4), (0xec, 0xe5, 0xd4)],
        ];
        let h = title.bytes().fold(0u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
        let p = P[(h as usize) % P.len()];
        let c = |i: usize| Color::from_rgb_u8(p[i].0, p[i].1, p[i].2);
        (c(0), c(1), c(2), c(3))
    }

    /// Read the session (off the UI thread) and marshal a snapshot onto the UI.
    fn push_snapshot(weak: &slint::Weak<AppWindow>, s: &Session) {
        let (title, artist) = match s.TryGetMediaPropertiesAsync().and_then(|op| op.get()) {
            Ok(p) => (
                p.Title().map(|h| h.to_string()).unwrap_or_default(),
                p.Artist().map(|h| h.to_string()).unwrap_or_default(),
            ),
            Err(_) => (String::new(), String::new()),
        };
        let playing = s
            .GetPlaybackInfo()
            .and_then(|i| i.PlaybackStatus())
            .map(|st| st == PlaybackStatus::Playing)
            .unwrap_or(false);
        // L3: measure from StartTime, not 0 — a live stream can report a non-zero
        // StartTime, so duration is EndTime - StartTime and position is relative to it.
        let (pos, dur) = match s.GetTimelineProperties() {
            Ok(tl) => {
                let start = tl.StartTime().map(|p| p.Duration).unwrap_or(0);
                let end = tl.EndTime().map(|p| p.Duration).unwrap_or(0);
                let now = tl.Position().map(|p| p.Duration).unwrap_or(0);
                (ticks_to_secs((now - start).max(0)), ticks_to_secs((end - start).max(0)))
            }
            Err(_) => (0, 0),
        };
        let _ = weak.upgrade_in_event_loop(move |ui| {
            let title = if title.is_empty() { "Nothing playing".to_string() } else { title };
            let dur = dur.max(0);
            let (c1, c2, c3, label) = palette(&title);
            ui.set_np_track(NpTrack {
                title: title.into(),
                artist: artist.into(),
                duration: dur,
                c1,
                c2,
                c3,
                label,
            });
            ui.set_np_pos(pos.clamp(0, if dur > 0 { dur } else { i32::MAX }));
            ui.global::<Theme>().set_np_playing(playing);
        });
    }

    fn push_idle(weak: &slint::Weak<AppWindow>) {
        let _ = weak.upgrade_in_event_loop(|ui| {
            let (c1, c2, c3, label) = palette("Nothing playing");
            ui.set_np_track(NpTrack {
                title: "Nothing playing".into(),
                artist: "".into(),
                duration: 0,
                c1,
                c2,
                c3,
                label,
            });
            ui.set_np_pos(0);
            ui.global::<Theme>().set_np_playing(false);
        });
    }

    /// Holds a session + its event tokens; dropping it unsubscribes.
    struct Subs {
        session: Session,
        media: EventRegistrationToken,
        playback: EventRegistrationToken,
        timeline: EventRegistrationToken,
    }
    impl Drop for Subs {
        fn drop(&mut self) {
            let _ = self.session.RemoveMediaPropertiesChanged(self.media);
            let _ = self.session.RemovePlaybackInfoChanged(self.playback);
            let _ = self.session.RemoveTimelinePropertiesChanged(self.timeline);
        }
    }

    /// Point at the current session: drop old subscriptions, subscribe the new one,
    /// push an immediate snapshot. Runs on the bridge thread.
    fn rebuild(mgr: &Manager, weak: &slint::Weak<AppWindow>, holder: &mut Option<Subs>) {
        *holder = None; // unsubscribe the previous session
        let session = match mgr.GetCurrentSession() {
            Ok(s) => s,
            Err(_) => {
                *SESSION.lock().unwrap() = None;
                push_idle(weak);
                return;
            }
        };
        *SESSION.lock().unwrap() = Some(session.clone());

        // All three session events just re-read and push — redundant pushes are cheap.
        // Inlined (not a shared helper) because each event has a different Args type;
        // one closure can't satisfy all three TypedEventHandler<Session, Args>.
        macro_rules! handler {
            () => {{
                let w = weak.clone();
                TypedEventHandler::new(move |s: &Option<Session>, _| {
                    if let Some(s) = s {
                        push_snapshot(&w, s);
                    }
                    Ok(())
                })
            }};
        }
        let media = match session.MediaPropertiesChanged(&handler!()) {
            Ok(t) => t,
            Err(_) => return,
        };
        let playback = match session.PlaybackInfoChanged(&handler!()) {
            Ok(t) => t,
            Err(_) => return,
        };
        let timeline = match session.TimelinePropertiesChanged(&handler!()) {
            Ok(t) => t,
            Err(_) => return,
        };
        push_snapshot(weak, &session);
        *holder = Some(Subs { session, media, playback, timeline });
    }

    pub fn start(weak: slint::Weak<AppWindow>) {
        if STARTED.swap(true, Ordering::SeqCst) {
            return; // start-once
        }
        std::thread::spawn(move || {
            // WinRT activation needs an initialised apartment; MTA so events arrive
            // on RPC threadpool threads with no message pump of our own.
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            }
            let mgr = match Manager::RequestAsync().and_then(|op| op.get()) {
                Ok(m) => m,
                Err(_) => return,
            };
            // CurrentSessionChanged signals this thread to rebuild (keeps all the
            // COM subscription work + token lifetimes on one thread).
            let (tx, rx) = std::sync::mpsc::channel::<()>();
            let _cur = mgr.CurrentSessionChanged(&TypedEventHandler::<Manager, _>::new(
                move |_m: &Option<Manager>, _| {
                    let _ = tx.send(());
                    Ok(())
                },
            ));
            let mut holder: Option<Subs> = None;
            rebuild(&mgr, &weak, &mut holder);
            // `rx` only closes if every sender drops, but `tx` lives inside the
            // CurrentSessionChanged handler the manager holds for the whole process,
            // so this loop never ends: mgr / _cur / holder live as long as the thread
            // (i.e. the process). There is deliberately no teardown path.
            while rx.recv().is_ok() {
                rebuild(&mgr, &weak, &mut holder);
            }
        });
    }

    /// True once the real bridge is running — callbacks route to the session then.
    pub fn active() -> bool {
        STARTED.load(Ordering::SeqCst)
    }

    /// Push one fresh snapshot of the current session (used on the reveal edge so a
    /// position/state that went stale while hidden corrects immediately, instead of
    /// waiting for the next GSMTC event). Reads off a short-lived thread so the async
    /// media-properties fetch never blocks the UI thread.
    pub fn refresh(weak: slint::Weak<AppWindow>) {
        let Some(s) = SESSION.lock().unwrap().clone() else {
            return;
        };
        std::thread::spawn(move || {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            }
            push_snapshot(&weak, &s);
        });
    }

    fn with_session(f: impl FnOnce(&Session)) {
        if let Some(s) = SESSION.lock().unwrap().as_ref() {
            f(s);
        }
    }

    pub fn toggle() {
        with_session(|s| {
            let _ = s.TryTogglePlayPauseAsync();
        });
    }
    pub fn next() {
        with_session(|s| {
            let _ = s.TrySkipNextAsync();
        });
    }
    pub fn prev() {
        with_session(|s| {
            let _ = s.TrySkipPreviousAsync();
        });
    }
    /// Seek to `frac` (0..1) of a `dur_secs`-long track.
    pub fn seek(frac: f32, dur_secs: i32) {
        if dur_secs <= 0 {
            return;
        }
        with_session(|s| {
            let ticks = (frac.clamp(0.0, 1.0) as f64 * dur_secs as f64 * 10_000_000.0) as i64;
            let _ = s.TryChangePlaybackPositionAsync(ticks);
        });
    }
}

#[cfg(windows)]
pub use imp::{active, next, prev, refresh, seek, start, toggle};

// Non-Windows: GSMTC doesn't exist, so the bridge is inert and the widget keeps its
// sample data.
#[cfg(not(windows))]
pub fn start(_weak: slint::Weak<crate::AppWindow>) {}
#[cfg(not(windows))]
pub fn active() -> bool {
    false
}
#[cfg(not(windows))]
pub fn refresh(_weak: slint::Weak<crate::AppWindow>) {}
#[cfg(not(windows))]
pub fn toggle() {}
#[cfg(not(windows))]
pub fn next() {}
#[cfg(not(windows))]
pub fn prev() {}
#[cfg(not(windows))]
pub fn seek(_frac: f32, _dur_secs: i32) {}
