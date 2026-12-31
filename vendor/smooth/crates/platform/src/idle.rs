//! Utility: tells when nobody has touched a key or the mouse for so long, and when somebody does again.
use crate::util::last_input;
use crate::Post;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::Duration;
use windows::Win32::System::SystemInformation::GetTickCount;

/// Since the last key press or mouse move, in milliseconds.
pub fn idle() -> u32 {
    unsafe { GetTickCount() }.wrapping_sub(last_input())
}
/// Does a program need the display to stay on? That is how players tell Windows that a film is running.
pub fn watching() -> bool {
    use windows::Win32::System::Power::{CallNtPowerInformation, SystemExecutionState, ES_DISPLAY_REQUIRED};
    let mut state = 0u32;
    let done = unsafe { CallNtPowerInformation(SystemExecutionState, None, 0, Some(&mut state as *mut _ as _), 4) };
    done.is_ok() && state & ES_DISPLAY_REQUIRED.0 != 0
}
/// Programs that play films but say nothing of it to Windows but that the display has to stay on.
const FILMS: [&str; 12] = ["vlc.exe", "mpv.exe", "mpvnet.exe", "mpc-hc.exe", "mpc-hc64.exe", "mpc-be.exe", "mpc-be64.exe", "potplayer.exe", "potplayer64.exe", "potplayermini.exe", "potplayermini64.exe", "smplayer.exe"];
/// Of these nobody watches anything.
const SONGS: [&str; 11] = ["spotify", "applemusic", "itunes", "foobar2000", "musicbee", "winamp", "aimp", "tidal", "deezer", "amazon music", "youtube music"];
/// Is somebody likely to look at a film, given that some program keeps the display on (`on`)? A call, a wallpaper that moves or a
/// download keep it on as well. `playing`: who says that it plays something, `open`: the programs with a window that can be seen.
pub fn film<'a>(on: bool, playing: impl Iterator<Item = &'a str>, open: impl Iterator<Item = &'a str>) -> bool {
    let file = |p: &str| p.rsplit(['\\', '/']).next().unwrap_or(p).to_lowercase();
    let mut playing = playing.map(str::to_lowercase);
    on && (playing.any(|p| !SONGS.iter().any(|s| p.contains(s))) || open.map(file).any(|f| FILMS.contains(&f.as_str())))
}
/// Is that idle, with `after` seconds to wait, and when is it time to look again?
pub fn next(after: u32, awake: bool, idle: u32) -> (bool, Duration) {
    let limit = after.saturating_mul(1000);
    if idle < limit {
        return (false, Duration::from_millis((limit - idle + 15) as u64));
    }
    // Somebody who comes back should not have to wait. While the display is off there is nothing to see.
    (true, Duration::from_millis(if awake { 60 } else { 1000 }))
}

/// A thread that looks, for as long as this is kept.
pub struct Watch(Sender<(u32, bool)>);
impl Watch {
    /// `after`: seconds. `awake`: the display is on and nobody is locked out.
    pub fn new(after: u32, awake: bool, post: Post<bool>) -> Self {
        let (to, from) = channel();
        crate::util::thread("idle", move || {
            let (mut after, mut awake, mut was) = (after, awake, false);
            loop {
                let (now, wait) = next(after, awake, idle());
                if now != was {
                    was = now;
                    post(now);
                }
                match from.recv_timeout(wait) {
                    Ok(n) => (after, awake) = n,
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
        });
        Watch(to)
    }
    pub fn tell(&self, after: u32, awake: bool) {
        let _ = self.0.send((after, awake));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_looks_no_more_often_than_it_has_to() {
        assert_eq!(next(30, true, 0), (false, Duration::from_millis(30_015)));
        assert_eq!(next(30, true, 29_000), (false, Duration::from_millis(1015)));
        assert!(next(30, true, 30_000).0 && next(30, true, 30_000).1 < Duration::from_millis(100), "and is back at once");
        assert!(next(30, false, 99_000).1 >= Duration::from_secs(1));
    }

    #[test]
    fn a_call_or_a_song_is_no_film() {
        let of = |on, playing: &[&str], open: &[&str]| film(on, playing.iter().copied(), open.iter().copied());
        assert!(of(true, &["MSEdge"], &[r"C:\Edge\msedge.exe"]));
        assert!(of(true, &[], &[r"C:\Pot\PotPlayerMini64.exe"]));
        assert!(!of(true, &[], &[r"C:\Discord\Discord.exe"]), "a call keeps the display on");
        assert!(!of(true, &["Spotify.exe"], &[r"C:\Discord\Discord.exe"]));
        assert!(!of(false, &["MSEdge"], &[]), "music in a tab nobody looks at");
    }
    /// A player says it like this.
    #[test]
    fn a_film_is_noticed() {
        use windows::Win32::System::Power::{SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED};
        unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_DISPLAY_REQUIRED) };
        assert!(watching());
        unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
    }
}
