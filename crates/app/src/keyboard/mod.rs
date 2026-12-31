// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Keyboard overlay: the chosen keys and the mouse on top of games and apps,
//! lighting up as they are pressed. It is drawn by the app itself (see `hud`),
//! as the performance overlay is.
//!
//! Privacy: it is off by default, because it shows what somebody types. Only
//! the state of the keys that are shown leaves the input thread, and it goes
//! to the overlay (and to the app's window while the Keyboard page is
//! open) and nowhere else. Nothing is logged, stored, counted, put into
//! telemetry or written to the audit log.

#[cfg(windows)]
mod input;
pub mod parse;
pub mod screens;
pub mod voice;
#[cfg(windows)]
pub mod watch;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

use core_system::displays;
use serde::{Deserialize, Deserializer, Serialize};
use tauri::{AppHandle, Emitter};

use crate::{hud, overlay};

pub const SETTINGS_EVENT: &str = "keyboard://settings";
pub const INPUT_EVENT: &str = "keyboard://input";
/// Monitors came, went or changed: ask again where to draw.
pub const SCREENS_EVENT: &str = "keyboard://screens";
/// The call changed: 0 none to 4 deafened.
pub const VOICE_EVENT: &str = "keyboard://voice";

/// Sizes in percent; 100 is what was called "standard".
const SIZE_RANGE: std::ops::RangeInclusive<u16> = 50..=250;
const SIDES: &[&str] = &["left", "right"];
const STYLES: &[&str] = &["glass", "outline"];
const COLORS: &[&str] = &["accent", "white", "green", "cyan", "yellow"];
const LEGENDS: &[&str] = &["symbols", "names"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct KeyboardSettings {
    /// Whether the keys are on the screen.
    pub enabled: bool,
    /// Scan codes of the keys shown (see `parse::KEYS`).
    pub keys: Vec<u16>,
    pub mouse: bool,
    /// Mouse buttons 4 and 5.
    pub side_buttons: bool,
    pub wheel: bool,
    /// Position as a percentage of the screen (0 = left/top).
    pub x: u8,
    pub y: u8,
    /// Size of the keys in percent, and of the mouse too while `same_size`.
    #[serde(deserialize_with = "size")]
    pub size: u16,
    pub same_size: bool,
    #[serde(deserialize_with = "size")]
    pub mouse_size: u16,
    /// Which side of the keys the mouse stands on: "left" or "right".
    pub mouse_side: String,
    /// The mouse has a place of its own, `mouse_x` and `mouse_y`.
    pub separate: bool,
    pub mouse_x: u8,
    pub mouse_y: u8,
    /// Keys of the monitors to draw on (see `screens`): none is the main one,
    /// "all" is every one. A monitor that is unplugged stays listed.
    pub monitors: Vec<String>,
    /// Draw on the monitor the pointer is on instead.
    pub follow_mouse: bool,
    /// Fade out while nobody uses the PC (see `crate::idle`).
    pub hide_idle: bool,
    /// A dot among the keys shows the microphone in a call (see `voice`).
    pub voice_dot: bool,
    /// Opacity of the glass, 0-100.
    pub opacity: u8,
    pub style: String,
    /// Colour of a pressed key.
    pub pressed_color: String,
    /// Symbols or names on keys such as Shift and Tab.
    pub legends: String,
}

/// A size in percent. Older files say "small", "standard" or "large".
fn size<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u16, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Saved {
        Percent(u16),
        Name(String),
    }
    Ok(match Saved::deserialize(deserializer)? {
        Saved::Percent(percent) => percent,
        Saved::Name(name) => match name.as_str() {
            // Keys of 30, 38 and 48 pixels, 38 being 100 %.
            "small" => 79,
            "large" => 126,
            _ => 100,
        },
    })
}

impl Default for KeyboardSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            // The left half: Esc 1-5, Tab Q-T, Caps A-G, Shift Z-B, Ctrl, Alt, Space.
            keys: vec![
                0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x0F, 0x10, 0x11, 0x12, 0x13, 0x14, 0x3A, 0x1E,
                0x1F, 0x20, 0x21, 0x22, 0x2A, 0x2C, 0x2D, 0x2E, 0x2F, 0x30, 0x1D, 0x38, 0x39,
            ],
            mouse: true,
            side_buttons: true,
            wheel: true,
            x: 2,
            y: 96,
            size: 100,
            same_size: true,
            mouse_size: 100,
            mouse_side: "right".to_owned(),
            separate: false,
            mouse_x: 98,
            mouse_y: 96,
            monitors: Vec::new(),
            follow_mouse: false,
            hide_idle: false,
            voice_dot: true,
            opacity: 55,
            style: "glass".to_owned(),
            pressed_color: "accent".to_owned(),
            legends: "symbols".to_owned(),
        }
    }
}

impl KeyboardSettings {
    /// Rejects anything the UI could never send.
    pub fn validate(&self) -> Result<(), String> {
        let check = |field: &str, value: &str, allowed: &[&str]| {
            if allowed.contains(&value) {
                Ok(())
            } else {
                Err(format!("invalid {field}: {value}"))
            }
        };
        check("mouse side", &self.mouse_side, SIDES)?;
        if !SIZE_RANGE.contains(&self.size) || !SIZE_RANGE.contains(&self.mouse_size) {
            return Err("sizes go from 50 to 250 percent".to_owned());
        }
        if !screens::valid(&self.monitors) {
            return Err("unknown monitor".to_owned());
        }
        check("style", &self.style, STYLES)?;
        check("pressed colour", &self.pressed_color, COLORS)?;
        check("key legends", &self.legends, LEGENDS)?;
        for (at, code) in self.keys.iter().enumerate() {
            if !parse::KEYS.contains(code) {
                return Err(format!("unknown key: {code}"));
            }
            if self.keys[..at].contains(code) {
                return Err(format!("key listed twice: {code}"));
            }
        }
        let percents = [self.x, self.y, self.mouse_x, self.mouse_y, self.opacity];
        if percents.iter().any(|value| *value > 100) {
            return Err("position and opacity are percentages".to_owned());
        }
        Ok(())
    }

    /// The keys and buttons that are drawn, and so the only ones listened for.
    pub fn shown(&self) -> Vec<u16> {
        let mut shown = self.keys.clone();
        if self.mouse {
            shown.extend([parse::MOUSE_LEFT, parse::MOUSE_RIGHT]);
            if self.wheel {
                shown.extend([parse::MOUSE_MIDDLE, parse::WHEEL_UP, parse::WHEEL_DOWN]);
            }
            if self.side_buttons {
                shown.extend([parse::MOUSE_X1, parse::MOUSE_X2]);
            }
        }
        shown
    }
}

/// Who is told about key presses.
#[derive(Default)]
struct Sinks {
    /// The keys are switched on.
    hud: AtomicBool,
    /// The app's window: the Keyboard page is open and can be seen.
    page: AtomicBool,
    /// What was last said, for a window that opens later: a lock key may
    /// have been on for hours.
    last: Mutex<parse::Input>,
    /// What the widgets last said about the call.
    voice: AtomicU8,
}

impl Sinks {
    fn send(&self, app: &AppHandle, input: &parse::Input) {
        *self.last.lock().unwrap() = parse::Input {
            tapped: Vec::new(),
            ..input.clone()
        };
        if self.hud.load(Ordering::Relaxed) {
            hud::tell(hud::Message::Input(input.clone()));
        }
        if self.page.load(Ordering::Relaxed) {
            let _ = app.emit_to("main", INPUT_EVENT, input);
        }
    }

    fn say_voice(&self, app: &AppHandle, state: u8) {
        self.voice.store(state, Ordering::Relaxed);
        hud::tell(hud::Message::Voice(state));
        if self.page.load(Ordering::Relaxed) {
            let _ = app.emit_to("main", VOICE_EVENT, state);
        }
    }
}

#[derive(Default)]
struct Running {
    shown: Vec<u16>,
    #[cfg(windows)]
    listener: Option<input::Listener>,
    /// Only while the dot is wanted: switched on, with the keys on screen.
    #[cfg(windows)]
    voice: Option<voice::Listener>,
}

/// Keyboard overlay settings (`keyboard-overlay.json` in the data folder) and
/// the listening thread, which exists only while somebody is looking.
pub struct KeyboardStore {
    path: PathBuf,
    current: Mutex<KeyboardSettings>,
    sinks: Arc<Sinks>,
    running: Mutex<Running>,
}

impl KeyboardStore {
    pub fn load(data_dir: &std::path::Path) -> Self {
        let path = data_dir.join("keyboard-overlay.json");
        let current: KeyboardSettings = crate::store::read_settings(&path);
        let current = match current.validate() {
            Ok(()) => current,
            Err(_) => KeyboardSettings::default(),
        };
        Self {
            path,
            current: Mutex::new(current),
            sinks: Arc::default(),
            running: Mutex::default(),
        }
    }

    pub fn get(&self) -> KeyboardSettings {
        self.current.lock().unwrap().clone()
    }

    fn set(&self, settings: KeyboardSettings) -> Result<(), String> {
        settings.validate()?;
        crate::store::write(&self.path, &settings).map_err(|error| error.to_string())?;
        *self.current.lock().unwrap() = settings;
        Ok(())
    }

    /// What is held now and what the call says, for windows that open later.
    pub fn now(&self) -> (parse::Input, u8) {
        let input = self.sinks.last.lock().unwrap().clone();
        (input, self.sinks.voice.load(Ordering::Relaxed))
    }

    /// Whether the keys are on the screen or their page is open.
    pub fn watched(&self) -> bool {
        self.get().enabled || self.sinks.page.load(Ordering::Relaxed)
    }

    /// Starts, restarts or stops the thread to match what is wanted.
    pub fn sync(&self, app: &AppHandle) {
        let mut running = self.running.lock().unwrap();
        let settings = self.get();
        let page = self.sinks.page.load(Ordering::Relaxed);
        self.sinks.hud.store(settings.enabled, Ordering::Relaxed);
        #[cfg(windows)]
        if !(settings.enabled && settings.voice_dot) {
            if running.voice.take().is_some() {
                self.sinks.say_voice(app, 0);
            }
        } else if running.voice.is_none() {
            let (handle, sinks) = (app.clone(), self.sinks.clone());
            running.voice = voice::Listener::start(move |state| sinks.say_voice(&handle, state));
            if running.voice.is_none() {
                tracing::warn!("the voice dot could not listen for the widgets");
            }
        }
        let shown = if settings.enabled || page {
            settings.shown()
        } else {
            Vec::new()
        };
        if shown == running.shown {
            return;
        }
        #[cfg(windows)]
        {
            // The old thread gives its registration back before the new one.
            running.listener = None;
            // Nothing held carries over.
            self.sinks.send(app, &parse::Input::default());
            if !shown.is_empty() {
                let (handle, sinks) = (app.clone(), self.sinks.clone());
                running.listener =
                    input::Listener::start(shown.clone(), move |input| sinks.send(&handle, &input));
                if running.listener.is_none() {
                    tracing::warn!("the keyboard overlay could not listen for input");
                }
            }
        }
        running.shown = shown;
    }
}

/// Current keyboard overlay settings.
#[tauri::command]
pub fn keyboard_get(store: tauri::State<'_, KeyboardStore>) -> KeyboardSettings {
    store.get()
}

/// Saves settings and applies them. Async: it may open the overlay window,
/// which deadlocks from a synchronous command (see overlay.rs).
#[tauri::command]
pub async fn keyboard_set(
    app: AppHandle,
    store: tauri::State<'_, KeyboardStore>,
    settings: KeyboardSettings,
) -> Result<KeyboardSettings, String> {
    store.set(settings.clone())?;
    overlay::sync_hud(&app);
    store.sync(&app);
    let _ = app.emit(SETTINGS_EVENT, &settings);
    Ok(settings)
}

/// Shows settings on the screen without saving them, while a slider or the
/// keys themselves are being dragged.
#[tauri::command]
pub fn keyboard_preview(settings: KeyboardSettings) -> Result<(), String> {
    settings.validate()?;
    hud::tell(hud::Message::Preview(Box::new(settings)));
    Ok(())
}

/// What is held and which lock keys are on, for a page that just opened.
#[tauri::command]
pub fn keyboard_state(store: tauri::State<'_, KeyboardStore>) -> parse::Input {
    store.now().0
}

/// One monitor, for the picker and the preview.
#[derive(Serialize)]
pub struct KeyboardMonitor {
    key: String,
    number: u32,
    name: String,
    primary: bool,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    work: [i32; 4],
    dpi: u32,
}

/// The connected monitors, in the order Windows numbers them.
#[tauri::command]
pub async fn keyboard_monitors() -> Vec<KeyboardMonitor> {
    let mut found: Vec<KeyboardMonitor> = displays::list()
        .into_iter()
        .map(|d| KeyboardMonitor {
            key: d.key,
            number: d.number,
            name: d.name,
            primary: d.primary,
            x: d.x,
            y: d.y,
            width: d.width,
            height: d.height,
            work: d.work,
            dpi: d.dpi,
        })
        .collect();
    found.sort_by_key(|monitor| monitor.number);
    found
}

/// The call, for a window that just opened, and whether the widgets run.
#[tauri::command]
pub fn keyboard_voice(store: tauri::State<'_, KeyboardStore>) -> voice::Voice {
    #[cfg(windows)]
    let widgets = voice::widgets_running();
    #[cfg(not(windows))]
    let widgets = false;
    voice::Voice {
        state: store.sinks.voice.load(Ordering::Relaxed),
        widgets,
    }
}

/// The Keyboard page says whether it can be seen, so its preview lights up.
#[tauri::command]
pub fn keyboard_watch(app: AppHandle, store: tauri::State<'_, KeyboardStore>, active: bool) {
    store.sinks.page.store(active, Ordering::Relaxed);
    store.sync(&app);
    overlay::watch_screens(&app);
}

/// The letters of the user's keyboard layout, by scan code.
#[tauri::command]
pub fn keyboard_labels() -> HashMap<u16, String> {
    #[cfg(windows)]
    {
        let mut labels: HashMap<u16, String> = parse::KEYS
            .iter()
            .filter_map(|code| input::key_letter(*code).map(|letter| (*code, letter)))
            .collect();
        // The right Alt key is AltGr on layouts that type characters with it.
        if input::has_alt_gr() {
            labels.insert(0xE038, "AltGr".to_owned());
        }
        labels
    }
    #[cfg(not(windows))]
    {
        HashMap::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_by_default_and_the_left_half_with_a_mouse() {
        let settings = KeyboardSettings::default();
        assert!(!settings.enabled);
        assert!(settings.validate().is_ok());
        assert_eq!(settings.keys.len(), 27);
        let shown = settings.shown();
        assert!(shown.contains(&parse::MOUSE_X1) && shown.contains(&parse::MOUSE_X2));
    }

    #[test]
    fn bad_values_are_rejected() {
        let bad = [
            KeyboardSettings {
                keys: vec![0x999],
                ..Default::default()
            },
            KeyboardSettings {
                keys: vec![0x11, 0x11],
                ..Default::default()
            },
            KeyboardSettings {
                size: 49,
                ..Default::default()
            },
            KeyboardSettings {
                mouse_size: 251,
                ..Default::default()
            },
            KeyboardSettings {
                mouse_side: "top".to_owned(),
                ..Default::default()
            },
            KeyboardSettings {
                mouse_y: 101,
                ..Default::default()
            },
            KeyboardSettings {
                monitors: vec!["the big one".to_owned()],
                ..Default::default()
            },
            KeyboardSettings {
                x: 101,
                ..Default::default()
            },
            KeyboardSettings {
                pressed_color: "red".to_owned(),
                ..Default::default()
            },
        ];
        assert!(bad.iter().all(|settings| settings.validate().is_err()));
    }

    #[test]
    fn only_what_is_drawn_is_listened_for() {
        let mut settings = KeyboardSettings {
            keys: vec![0x11],
            mouse: false,
            ..Default::default()
        };
        assert_eq!(settings.shown(), [0x11]);
        settings.mouse = true;
        settings.side_buttons = false;
        settings.wheel = false;
        assert_eq!(
            settings.shown(),
            [0x11, parse::MOUSE_LEFT, parse::MOUSE_RIGHT]
        );
    }

    #[test]
    fn the_voice_dot_is_on_unless_switched_off() {
        let older: KeyboardSettings = serde_json::from_str(r#"{"enabled":true}"#).unwrap();
        assert!(older.voice_dot);
        let off: KeyboardSettings = serde_json::from_str(r#"{"voiceDot":false}"#).unwrap();
        assert!(!off.voice_dot);
    }

    #[test]
    fn the_old_sizes_become_percentages() {
        for (saved, percent) in [("small", 79), ("standard", 100), ("large", 126)] {
            let text = format!(r#"{{"size":"{saved}","x":50}}"#);
            let settings: KeyboardSettings = serde_json::from_str(&text).unwrap();
            assert_eq!((settings.size, settings.x), (percent, 50));
            assert!(settings.same_size && !settings.separate && settings.monitors.is_empty());
            assert!(settings.validate().is_ok());
        }
        let settings: KeyboardSettings = serde_json::from_str(r#"{"size":180}"#).unwrap();
        assert_eq!(settings.size, 180);
        let saved = serde_json::to_value(settings).unwrap();
        assert_eq!(saved["size"], 180);
    }

    #[test]
    fn an_older_or_partial_file_gets_the_defaults() {
        let settings: KeyboardSettings = serde_json::from_str(r#"{"enabled":true}"#).unwrap();
        assert!(settings.enabled && settings.mouse);
        assert_eq!(settings.keys, KeyboardSettings::default().keys);
    }
}
