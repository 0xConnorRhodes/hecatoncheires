//! Media auto-pause: while a recording runs, pause media that is
//! currently playing, and resume it when the recording ends, only
//! when this recording is what paused it. Media the user paused
//! themselves is never resumed. Controlled by the declared config
//! key `media.auto_pause`.
//!
//! The state logic is platform-independent and unit tested. The
//! platform backends sit behind [`MediaControl`]: Linux talks to
//! MPRIS players through playerctl. A backend that cannot report or
//! change playback state is a documented no-op: recording proceeds
//! exactly as without the feature.

use std::sync::Mutex;

/// Playback state a backend can report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackState {
    Playing,
    NotPlaying,
    /// The backend cannot tell (or there is no backend here).
    Unknown,
}

/// Platform media control. Implementations must be cheap to call
/// and must never block recording for long.
pub trait MediaControl: Send + Sync {
    fn playback_state(&self) -> PlaybackState;
    fn pause(&self);
    fn resume(&self);
}

/// Tracks whether the current recording paused the media, so resume
/// only ever undoes our own pause.
#[derive(Debug, Default)]
pub struct MediaPauseSession {
    we_paused: Mutex<bool>,
}

impl MediaPauseSession {
    pub fn new() -> Self {
        Self {
            we_paused: Mutex::new(false),
        }
    }

    /// Call when a recording starts. Pauses only when media is
    /// playing right now; remembers whether we did it.
    pub fn on_recording_start(&self, control: &dyn MediaControl, enabled: bool) {
        let mut we_paused = self.we_paused.lock().unwrap();
        *we_paused = false;
        if !enabled {
            return;
        }
        if control.playback_state() == PlaybackState::Playing {
            control.pause();
            *we_paused = true;
        }
    }

    /// Call when a recording ends or is cancelled. Resumes only
    /// when this session paused the media.
    pub fn on_recording_end(&self, control: &dyn MediaControl) {
        let mut we_paused = self.we_paused.lock().unwrap();
        if *we_paused {
            control.resume();
            *we_paused = false;
        }
    }

    pub fn we_paused(&self) -> bool {
        *self.we_paused.lock().unwrap()
    }
}

/// The process-wide media pause controller the recording actions
/// call into.
pub static MEDIA_PAUSE: std::sync::LazyLock<MediaPause> =
    std::sync::LazyLock::new(MediaPause::new);

/// The process-wide session and backend, wired by the app.
pub struct MediaPause {
    pub session: MediaPauseSession,
    control: Box<dyn MediaControl>,
}

impl MediaPause {
    pub fn new() -> Self {
        Self {
            session: MediaPauseSession::new(),
            control: platform_control(),
        }
    }

    pub fn on_recording_start(&self, enabled: bool) {
        self.session.on_recording_start(self.control.as_ref(), enabled);
    }

    pub fn on_recording_end(&self) {
        self.session.on_recording_end(self.control.as_ref());
    }
}

impl Default for MediaPause {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(target_os = "linux")]
fn platform_control() -> Box<dyn MediaControl> {
    Box::new(PlayerctlControl)
}

#[cfg(not(target_os = "linux"))]
fn platform_control() -> Box<dyn MediaControl> {
    Box::new(NoopControl)
}

/// A backend that reports Unknown and does nothing. Used on
/// platforms without an implemented backend in this build: the
/// feature is then a documented no-op.
pub struct NoopControl;

impl MediaControl for NoopControl {
    fn playback_state(&self) -> PlaybackState {
        PlaybackState::Unknown
    }
    fn pause(&self) {}
    fn resume(&self) {}
}

/// Linux backend: MPRIS through the `playerctl` command-line tool,
/// the standard MPRIS client. When playerctl (or any MPRIS player)
/// is absent, state reports Unknown and pause/resume do nothing:
/// the documented no-op for that machine.
///
/// The macOS MediaRemote backend and the Windows media transport
/// backend are not implemented in this build; on those platforms
/// `platform_control` returns [`NoopControl`] and the feature is a
/// documented no-op behind this same trait. The session state logic
/// above is platform-independent and fully tested, so a backend
/// only has to report state honestly and act on pause/resume.
#[cfg(target_os = "linux")]
pub struct PlayerctlControl;

#[cfg(target_os = "linux")]
impl PlayerctlControl {
    fn run(args: &[&str]) -> Option<String> {
        let out = std::process::Command::new("playerctl")
            .args(args)
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
    }
}

#[cfg(target_os = "linux")]
impl MediaControl for PlayerctlControl {
    fn playback_state(&self) -> PlaybackState {
        match Self::run(&["status"]).as_deref() {
            Some("Playing") => PlaybackState::Playing,
            Some(_) => PlaybackState::NotPlaying,
            None => PlaybackState::Unknown,
        }
    }

    fn pause(&self) {
        let _ = Self::run(&["pause"]);
    }

    fn resume(&self) {
        let _ = Self::run(&["play"]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct FakeControl {
        state: PlaybackState,
        pauses: AtomicUsize,
        resumes: AtomicUsize,
    }

    impl FakeControl {
        fn new(state: PlaybackState) -> Self {
            Self {
                state,
                pauses: AtomicUsize::new(0),
                resumes: AtomicUsize::new(0),
            }
        }
    }

    impl MediaControl for FakeControl {
        fn playback_state(&self) -> PlaybackState {
            self.state
        }
        fn pause(&self) {
            self.pauses.fetch_add(1, Ordering::SeqCst);
        }
        fn resume(&self) {
            self.resumes.fetch_add(1, Ordering::SeqCst);
        }
    }

    #[test]
    fn pauses_only_when_playing() {
        let control = FakeControl::new(PlaybackState::Playing);
        let session = MediaPauseSession::new();
        session.on_recording_start(&control, true);
        assert_eq!(control.pauses.load(Ordering::SeqCst), 1);
        assert!(session.we_paused());

        let control = FakeControl::new(PlaybackState::NotPlaying);
        let session = MediaPauseSession::new();
        session.on_recording_start(&control, true);
        assert_eq!(control.pauses.load(Ordering::SeqCst), 0);
        assert!(!session.we_paused());
    }

    #[test]
    fn resumes_only_when_we_paused() {
        let control = FakeControl::new(PlaybackState::Playing);
        let session = MediaPauseSession::new();
        session.on_recording_start(&control, true);
        session.on_recording_end(&control);
        assert_eq!(control.resumes.load(Ordering::SeqCst), 1);

        // Media the user paused themselves: we never paused, so the
        // end of a recording must not resume it.
        let control = FakeControl::new(PlaybackState::NotPlaying);
        let session = MediaPauseSession::new();
        session.on_recording_start(&control, true);
        session.on_recording_end(&control);
        assert_eq!(control.resumes.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn disabled_never_pauses() {
        let control = FakeControl::new(PlaybackState::Playing);
        let session = MediaPauseSession::new();
        session.on_recording_start(&control, false);
        assert_eq!(control.pauses.load(Ordering::SeqCst), 0);
        session.on_recording_end(&control);
        assert_eq!(control.resumes.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn unknown_state_never_pauses() {
        let control = FakeControl::new(PlaybackState::Unknown);
        let session = MediaPauseSession::new();
        session.on_recording_start(&control, true);
        assert_eq!(control.pauses.load(Ordering::SeqCst), 0);
    }
}
