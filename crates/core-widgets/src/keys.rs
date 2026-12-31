// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! The widgets' shortcuts over programs that run as administrator.
//!
//! The widgets answer Alt+Tab, the Windows key and a few more, and never run
//! as administrator. While a window of a program that does is in front,
//! Windows shows them no keys, and Alt+Tab would open its own switcher. The
//! app can help while it runs as administrator itself: a small process of its
//! own hears from Windows which window comes to the front, and only while such
//! a window is there it looks at the keys and hands the shortcuts over, in full
//! screen only Alt+Tab. Everywhere else it has no keyboard hook and sleeps.
//!
//! It is a process and not a thread of the app because the app reads raw input
//! for the keyboard overlay. Windows calls no keyboard hook at all while a
//! window of a process is in front that reads raw input and has installed the
//! latest hook. So this process must never register raw input, and the app
//! must never install a keyboard hook.
//!
//! What is typed stays with the program, see [`filter`]. Nothing about keys is
//! logged or kept.
//!
//! The programs talk through messages only, described here and in
//! `vendor/smooth/crates/platform/src/above.rs`:
//!
//! - The widgets have a message window of the class `SmoothShellKeys`, titled
//!   with their data folder, while they answer keys. Its user data says which
//!   ones, see [`filter::Wants::from_bits`].
//! - A key is the message `SmoothShellKey` to it ([`Passed`]). The answer says
//!   whether Windows gets to see the key. The widgets act on it only when the
//!   message `SmoothShellKeyTaken` with its number follows. It is sent if the
//!   answer came in time; otherwise the key goes to Windows, and the widgets
//!   forget it. So one press is never taken by both, however busy the PC is.
//! - The helper has a message window of the class [`HELPER`] and the app one of
//!   the class [`KEEPER`]. Ordinary programs may send them one message,
//!   `UtilityWidgetKeysAsk`: with 0 they look again whether help is needed,
//!   with a window the helper brings that to the front. Windows doesn't let the
//!   widgets do so over such a program. The helper does it only right after it
//!   has handed a key over, and only for visible windows of the desktop.
//!
//! A forged key can therefore do no more than a pressed one does, and a forged
//! request no more than bring a window to the front in the moment after a
//! shortcut.

pub mod filter;

#[cfg(windows)]
mod imp;
#[cfg(windows)]
mod keeper;
#[cfg(windows)]
mod win;

use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Class of the helper's message window.
pub const HELPER: &str = "UtilityWidgetKeys";
/// Class of the app's message window.
pub const KEEPER: &str = "UtilityWidgetKeysStart";
/// Starts the app as the helper. Of no use to anybody but the app.
pub const SWITCH: &str = "--widget-keys";

/// Starts the helper whenever the widgets want keys, if the app runs as
/// administrator. Otherwise it could see no more keys than the widgets do, and
/// there is nothing to do. On a 32-bit Windows a key does not fit into the two
/// numbers of the message, so there the shortcuts stop at such programs.
pub fn start(program: PathBuf, data: PathBuf) {
    #[cfg(windows)]
    if cfg!(target_pointer_width = "64") && core_system::elevation::is_elevated() {
        let _ = std::thread::Builder::new()
            .name("widget-keys".to_owned())
            .spawn(move || keeper::run(program, data));
    }
    #[cfg(not(windows))]
    drop((program, data));
}

/// The whole life of the helper process. The exit code: 0 when it was no
/// longer needed, 1 when it couldn't help.
pub fn help(program: PathBuf, data: PathBuf) -> i32 {
    #[cfg(windows)]
    {
        let helped = core_system::elevation::is_elevated() && imp::run(&program, &data).is_some();
        i32::from(!helped)
    }
    #[cfg(not(windows))]
    {
        drop((program, data));
        1
    }
}

/// How often the helper may fail before it is left alone for a while.
const FAILURES: usize = 3;
const WHILE: Duration = Duration::from_secs(600);

/// Keeps a helper that crashes from being started over and over.
#[derive(Debug, Default)]
#[cfg_attr(not(windows), allow(dead_code))]
struct Restarts(Vec<Instant>);

#[cfg_attr(not(windows), allow(dead_code))]
impl Restarts {
    fn failed(&mut self, now: Instant) {
        self.0.push(now);
    }

    fn may_start(&mut self, now: Instant) -> bool {
        self.0.retain(|time| now.duration_since(*time) < WHILE);
        self.0.len() < FAILURES
    }
}

/// How long a key may wait. If a hook takes longer than Windows allows, the
/// key goes on without it, and a hook that does so often is dropped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))]
struct Limits {
    /// For the answer of the widgets, in milliseconds. Their thread for keys
    /// does nothing else, so usually it takes less than one.
    patience: u32,
    /// From here on Windows may have given up waiting for us.
    late: u32,
}

#[cfg_attr(not(windows), allow(dead_code))]
impl Limits {
    /// `timeout` is `LowLevelHooksTimeout`, if it is set. Windows waits 300 ms
    /// without it and never longer than a second.
    fn new(timeout: Option<u32>) -> Self {
        let timeout = timeout
            .filter(|time| *time > 0)
            .unwrap_or(300)
            .clamp(50, 1000);
        Self {
            patience: (timeout / 2).min(200),
            late: timeout / 5 * 4,
        }
    }

    /// Longer than ten seconds is no waiting, but a clock that is wrong.
    fn is_late(self, waited: u32) -> bool {
        (self.late..10_000).contains(&waited)
    }
}

/// A key on its way to the widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Passed {
    pub key: u8,
    pub down: bool,
    pub again: bool,
    /// Sent by a program, not by hand.
    pub injected: bool,
    pub held: filter::Held,
    /// When it was pressed, by the clock of Windows.
    pub time: u32,
    /// Counted up, to name it when it is confirmed.
    pub number: u32,
}

impl Passed {
    /// The two numbers of the message.
    pub fn pack(self) -> (usize, isize) {
        let flags = [
            self.down,
            self.again,
            self.injected,
            self.held.win,
            self.held.alt,
            self.held.shift,
            self.held.ctrl,
        ];
        let flags = flags
            .into_iter()
            .enumerate()
            .fold(0, |bits, (at, on)| bits | usize::from(on) << (8 + at));
        let times = u64::from(self.number) << 32 | u64::from(self.time);
        (usize::from(self.key) | flags, times as isize)
    }
}

/// What the widgets answer to a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Answer {
    /// They have taken it, and Windows is not to see it.
    pub swallow: bool,
    /// Windows is to see a key without a meaning first, so that letting go of
    /// Win or Alt doesn't open a menu.
    pub mask: bool,
}

impl Answer {
    /// `None`: they didn't take part.
    pub fn from_bits(bits: usize) -> Option<Self> {
        (bits & 1 != 0).then_some(Self {
            swallow: bits & 2 != 0,
            mask: bits & 4 != 0,
        })
    }
}

/// Whether a window fills the screen like a game or a video. Those with a
/// title bar or an edge to resize them by are ordinary ones, even when they
/// are maximised over the place of a hidden taskbar.
#[cfg_attr(not(windows), allow(dead_code))]
fn is_full_screen(
    window: [i32; 4],
    screen: [i32; 4],
    framed: bool,
    popup: bool,
    maximised: bool,
) -> bool {
    let covers = window[0] <= screen[0]
        && window[1] <= screen[1]
        && window[2] >= screen[2]
        && window[3] >= screen[3];
    covers && (!framed || popup && !maximised)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(target_pointer_width = "64")]
    fn a_key_as_two_numbers() {
        // The same numbers as in the test of vendor/smooth, platform/src/above.rs.
        let tab = Passed {
            key: 0x09,
            down: true,
            again: false,
            injected: false,
            held: filter::Held {
                alt: true,
                shift: true,
                ..Default::default()
            },
            time: 0x8000_0001,
            number: 7,
        };
        assert_eq!(tab.pack(), (0x3109, 0x7_8000_0001));
        let all = Passed {
            key: 0xFE,
            down: true,
            again: true,
            injected: true,
            held: filter::Held {
                win: true,
                alt: true,
                shift: true,
                ctrl: true,
            },
            time: u32::MAX,
            number: u32::MAX,
        };
        assert_eq!(all.pack(), (0x7FFE, -1));
    }

    #[test]
    fn a_key_never_waits_longer_than_windows_does() {
        let usual = Limits::new(None);
        assert_eq!((usual.patience, usual.late), (150, 240));
        assert!(!usual.is_late(0) && !usual.is_late(239) && usual.is_late(240));
        assert!(!usual.is_late(u32::MAX - 5), "pressed in the future");
        assert_eq!(Limits::new(Some(0)), usual);
        for timeout in [1, 100, 300, 5000, u32::MAX] {
            let limits = Limits::new(Some(timeout));
            assert!(limits.patience < limits.late && limits.late < 1000);
            assert!(timeout < 50 || limits.late < timeout);
        }
    }

    #[test]
    fn a_helper_that_crashes_is_left_alone_for_a_while() {
        let mut restarts = Restarts::default();
        let start = Instant::now();
        for i in 0..FAILURES as u64 {
            assert!(restarts.may_start(start));
            restarts.failed(start + Duration::from_secs(i));
        }
        assert!(!restarts.may_start(start + Duration::from_secs(60)));
        assert!(restarts.may_start(start + WHILE + Duration::from_secs(1)));
    }

    #[test]
    fn the_answer_of_the_widgets() {
        let answer = |swallow, mask| Some(Answer { swallow, mask });
        assert_eq!(Answer::from_bits(0), None, "nobody there");
        assert_eq!(Answer::from_bits(6), None);
        assert_eq!(Answer::from_bits(1), answer(false, false));
        assert_eq!(Answer::from_bits(3), answer(true, false));
        assert_eq!(Answer::from_bits(5), answer(false, true));
    }

    #[test]
    fn games_and_videos_are_full_screen_and_maximised_windows_are_not() {
        let screen = [0, 0, 1920, 1080];
        let game = |window| is_full_screen(window, screen, false, true, false);
        assert!(game(screen) && game([-2, -2, 1922, 1082]));
        assert!(!game([0, 0, 1920, 1040]) && !game([1, 0, 1920, 1080]));
        // Maximised while the taskbar is hidden.
        let maximised = [-8, -8, 1928, 1088];
        assert!(!is_full_screen(maximised, screen, true, true, true));
        // A frame nobody sees, on a window that covers all.
        assert!(is_full_screen(screen, screen, true, true, false));
        assert!(!is_full_screen(screen, screen, true, false, false));
    }
}
