// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! The statistics and the keys on top of games and apps, drawn by the app
//! itself. They were a page of the browser engine until 1.6.1, which then
//! could never end: some 120 MB for a few numbers.
//!
//! One thread owns the windows and exists only while there is something to
//! show. Each window is as large as what it draws, lets every click through and
//! never takes the focus. `overlay::sync_hud` says what goes where.

mod layout;
#[cfg(windows)]
mod paint;
mod readout;
#[cfg(windows)]
mod window;

use std::collections::HashMap;

use core_model::SystemSnapshot;

use crate::keyboard::{KeyboardSettings, parse::Input};
use crate::overlay::OverlaySettings;

/// One monitor that gets the statistics, the keys or both.
#[derive(Debug, Clone, PartialEq)]
pub struct Spot {
    /// Empty when Windows told us of no monitor.
    pub key: String,
    /// Left, top, width and height, and the same without the taskbar.
    pub all: [i32; 4],
    pub work: [i32; 4],
    /// 1 at 96 dots per inch.
    pub scale: f64,
    pub statistics: bool,
    pub keys: bool,
}

/// The look of the app, as far as it is seen here.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Look {
    pub theme: String,
    /// "light", "dark" or "system".
    pub mode: String,
    pub motion: String,
}

/// Everything there is to show.
#[derive(Debug, Clone)]
pub struct Scene {
    pub spots: Vec<Spot>,
    pub statistics: OverlaySettings,
    pub keyboard: KeyboardSettings,
    pub letters: HashMap<u16, String>,
    pub look: Look,
    /// The latest of each, for a thread that starts with this.
    pub snapshot: Option<SystemSnapshot>,
    pub input: Input,
    pub voice: u8,
    pub away: Option<Vec<String>>,
}

pub enum Message {
    Scene(Box<Scene>),
    /// Settings of the keys that are being dragged and not saved yet.
    Preview(Box<KeyboardSettings>),
    Snapshot(Box<SystemSnapshot>),
    Input(Input),
    Voice(u8),
    /// Nobody is there; the monitors that stay as they are. `None`: somebody is.
    Away(Option<Vec<String>>),
}

/// Shows that, and nothing once there is no monitor in it.
pub fn show(scene: Scene) {
    #[cfg(windows)]
    window::show(scene);
    #[cfg(not(windows))]
    drop(scene);
}

/// Tells the windows, if there are any.
pub fn tell(message: Message) {
    #[cfg(windows)]
    window::tell(message);
    #[cfg(not(windows))]
    drop(message);
}

/// The left or top end of something `size` long at `percent` of its room.
fn start_at(from: i32, room: i32, size: i32, percent: u8) -> i32 {
    from + (f64::from(room - size) * f64::from(percent) / 100.0).round() as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_stays_inside_of_its_monitor() {
        assert_eq!(start_at(1920, 1080, 200, 0), 1920);
        assert_eq!(start_at(1920, 1080, 200, 100), 2800);
        assert_eq!(start_at(-100, 1000, 300, 50), 250);
    }
}
