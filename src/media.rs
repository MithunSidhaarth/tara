//! "Now playing", from Windows' own media controls (the same source as the volume flyout).
//!
//! Nothing here polls: Windows calls us when the track, the position or play/pause changes.
//! Titles are only ever put on the card. They are never saved or sent anywhere, and while
//! the card is off nothing is read.
//!
//! ponytail: once started, the thread lives as long as Tara (it sleeps between events).

/// A short name for the app playing, from the id Windows gives. Empty when it isn't readable.
#[cfg_attr(not(windows), allow(dead_code))]
fn source_name(id: &str) -> String {
    let id = id.to_lowercase();
    let known = [
        ("spotify", "spotify"),
        ("chrome", "chrome"),
        ("msedge", "edge"),
        ("firefox", "firefox"),
        ("308046b0af4a39cb", "firefox"),
        ("brave", "brave"),
        ("zunemusic", "media player"),
        ("vlc", "vlc"),
    ];
    if let Some((_, name)) = known.iter().find(|(k, _)| id.contains(k)) {
        return name.to_string();
    }
    let last = id.rsplit(['!', '\\', '/']).next().unwrap_or("");
    let name = last.strip_suffix(".exe").unwrap_or(last);
    // ids like "app" or a long code say nothing to a person
    if name == "app" || name.len() > 18 { String::new() } else { name.to_string() }
}

#[cfg(windows)]
mod imp {
    use crate::{AppWindow, NowPlaying};
    use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
    use std::sync::{Mutex, MutexGuard};
    use slint::{Image, Rgba8Pixel, SharedPixelBuffer};
    use windows::Foundation::{EventRegistrationToken, TypedEventHandler};
    use windows::Graphics::Imaging::{
        BitmapAlphaMode, BitmapDecoder, BitmapInterpolationMode, BitmapPixelFormat, BitmapTransform, ColorManagementMode,
        ExifOrientationMode,
    };
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSession as Session, GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as PlaybackStatus,
    };
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

    static STARTED: AtomicBool = AtomicBool::new(false);
    /// The card is showing. While false, no title is read.
    static ON: AtomicBool = AtomicBool::new(false);
    static SESSION: Mutex<Option<Session>> = Mutex::new(None);

    fn session() -> MutexGuard<'static, Option<Session>> {
        SESSION.lock().unwrap_or_else(|e| e.into_inner())
    }

    const TICKS: i64 = 10_000_000; // Windows counts time in tenths of a microsecond

    fn read(s: &Session) -> NowPlaying {
        let mut np = NowPlaying::default();
        if let Ok(p) = s.TryGetMediaPropertiesAsync().and_then(|op| op.get()) {
            np.title = p.Title().map(|h| h.to_string()).unwrap_or_default().trim().into();
            np.artist = p.Artist().map(|h| h.to_string()).unwrap_or_default().into();
            np.album = p.AlbumTitle().map(|h| h.to_string()).unwrap_or_default().into();
        }
        np.source = super::source_name(&s.SourceAppUserModelId().map(|h| h.to_string()).unwrap_or_default()).into();
        np.playing = s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).is_ok_and(|st| st == PlaybackStatus::Playing);
        if let Ok(t) = s.GetTimelineProperties() {
            let start = t.StartTime().map_or(0, |p| p.Duration);
            let len = t.EndTime().map_or(0, |p| p.Duration) - start;
            let mut pos = t.Position().map_or(0, |p| p.Duration) - start;
            // the position is from when the app last reported it, which can be minutes ago
            if let (true, Ok(at)) = (np.playing, t.LastUpdatedTime()) {
                const FROM_1601_TO_1970: i64 = 11_644_473_600;
                let now = (crate::config::now_secs() as i64 + FROM_1601_TO_1970) * TICKS;
                if at.UniversalTime > 0 {
                    pos += (now - at.UniversalTime).max(0);
                }
            }
            np.len = (len / TICKS).clamp(0, i32::MAX as i64) as i32;
            np.pos = (pos / TICKS).clamp(0, np.len as i64) as i32;
        }
        np
    }

    type Cover = SharedPixelBuffer<Rgba8Pixel>;

    /// The cover picture, decoded and made small by Windows.
    fn cover(s: &Session) -> windows::core::Result<Cover> {
        const SIDE: f32 = 256.0;
        let picture = s.TryGetMediaPropertiesAsync()?.get()?.Thumbnail()?.OpenReadAsync()?.get()?;
        let decoder = BitmapDecoder::CreateAsync(&picture)?.get()?;
        let (w, h) = (decoder.PixelWidth()?.max(1), decoder.PixelHeight()?.max(1));
        let shrink = (SIDE / w.max(h) as f32).min(1.0);
        let small = |v: u32| ((v as f32 * shrink) as u32).max(1);
        let (w, h) = (small(w), small(h));
        let to = BitmapTransform::new()?;
        to.SetScaledWidth(w)?;
        to.SetScaledHeight(h)?;
        to.SetInterpolationMode(BitmapInterpolationMode::Fant)?;
        let pixels = decoder
            .GetPixelDataTransformedAsync(
                BitmapPixelFormat::Rgba8,
                BitmapAlphaMode::Straight,
                &to,
                ExifOrientationMode::IgnoreExifOrientation,
                ColorManagementMode::DoNotColorManage,
            )?
            .get()?
            .DetachPixelData()?;
        if pixels.len() != (w * h * 4) as usize {
            return Err(windows::core::Error::empty());
        }
        Ok(Cover::clone_from_slice(&pixels, w, h))
    }

    /// `art`: None keeps the cover that is up, Some(None) takes it away.
    fn show(ui: &slint::Weak<AppWindow>, np: NowPlaying, art: Option<Option<Cover>>) {
        let _ = ui.upgrade_in_event_loop(move |ui| {
            // it may have been switched off while this was on its way
            let on = ON.load(SeqCst);
            ui.set_now_playing(if on { np } else { NowPlaying::default() });
            if let Some(art) = if on { art } else { Some(None) } {
                ui.set_now_art(art.map(Image::from_rgba8).unwrap_or_default());
            }
        });
    }

    fn push(ui: &slint::Weak<AppWindow>, s: &Session, new_track: bool) {
        if ON.load(SeqCst) {
            show(ui, read(s), new_track.then(|| cover(s).ok()));
        }
    }

    /// Dropping it stops the events.
    struct Listening {
        session: Session,
        media: Option<EventRegistrationToken>,
        playback: Option<EventRegistrationToken>,
        timeline: Option<EventRegistrationToken>,
    }

    impl Drop for Listening {
        fn drop(&mut self) {
            if let Some(t) = self.media {
                let _ = self.session.RemoveMediaPropertiesChanged(t);
            }
            if let Some(t) = self.playback {
                let _ = self.session.RemovePlaybackInfoChanged(t);
            }
            if let Some(t) = self.timeline {
                let _ = self.session.RemoveTimelinePropertiesChanged(t);
            }
        }
    }

    fn listen(mgr: &Manager, ui: &slint::Weak<AppWindow>) -> Option<Listening> {
        let current = mgr.GetCurrentSession().ok();
        *session() = current.clone();
        let Some(s) = current else {
            show(ui, NowPlaying::default(), Some(None));
            return None;
        };
        // a macro, because each event has its own argument type
        macro_rules! handler {
            ($new_track:expr) => {{
                let ui = ui.clone();
                TypedEventHandler::new(move |s: &Option<Session>, _| {
                    if let Some(s) = s {
                        push(&ui, s, $new_track);
                    }
                    Ok(())
                })
            }};
        }
        let l = Listening {
            media: s.MediaPropertiesChanged(&handler!(true)).ok(),
            playback: s.PlaybackInfoChanged(&handler!(false)).ok(),
            timeline: s.TimelinePropertiesChanged(&handler!(false)).ok(),
            session: s,
        };
        push(ui, &l.session, true);
        Some(l)
    }

    /// Starts or stops filling the card. Safe to call again with the same value.
    pub fn set_on(ui: slint::Weak<AppWindow>, on: bool) {
        if ON.swap(on, SeqCst) == on {
            return;
        }
        if !on {
            show(&ui, NowPlaying::default(), Some(None));
            return;
        }
        let first = !STARTED.swap(true, SeqCst);
        std::thread::spawn(move || {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            }
            if !first {
                let s = session().clone();
                if let Some(s) = s {
                    push(&ui, &s, true);
                }
                return;
            }
            let Ok(mgr) = Manager::RequestAsync().and_then(|op| op.get()) else {
                STARTED.store(false, SeqCst); // switching the card off and on tries again
                return;
            };
            let (tx, rx) = std::sync::mpsc::channel::<()>();
            let _token = mgr.CurrentSessionChanged(&TypedEventHandler::<Manager, _>::new(move |_: &Option<Manager>, _| {
                let _ = tx.send(());
                Ok(())
            }));
            let mut _held = listen(&mgr, &ui);
            while rx.recv().is_ok() {
                _held = None; // stop the old session's events first
                _held = listen(&mgr, &ui);
            }
        });
    }

    /// -1 back, 0 play or pause, 1 next
    pub fn control(what: i32) {
        if let Some(s) = session().as_ref() {
            let _ = match what {
                -1 => s.TrySkipPreviousAsync(),
                1 => s.TrySkipNextAsync(),
                _ => s.TryTogglePlayPauseAsync(),
            };
        }
    }
}

#[cfg(windows)]
pub use imp::{control, set_on};

#[cfg(not(windows))]
pub fn set_on(_ui: slint::Weak<crate::AppWindow>, _on: bool) {}
#[cfg(not(windows))]
pub fn control(_what: i32) {}

#[cfg(test)]
mod tests {
    use super::source_name;

    #[test]
    fn sources_read_like_names() {
        assert_eq!(source_name("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"), "spotify");
        assert_eq!(source_name("MSEdge"), "edge");
        assert_eq!(source_name(r"C:\Apps\foobar2000.exe"), "foobar2000");
        assert_eq!(source_name("Some.Thing_8wekyb3d8bbwe!App"), "");
    }
}
