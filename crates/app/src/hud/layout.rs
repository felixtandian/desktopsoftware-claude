// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Where the keys, the mouse and the voice dot go. The page that shows a
//! preview of them has the same rules in `frontend/src/keyboard` (keys.ts,
//! layout.ts, arrange.ts, size.ts); `the_page_has_the_same_places` in the tests
//! compares both.

use std::collections::HashMap;

use crate::keyboard::KeyboardSettings;

/// A key of a full ANSI keyboard by its scan code, with its place in key units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Key {
    pub scan: u16,
    label: &'static str,
    /// Printed instead when symbols are wanted.
    symbol: Option<&'static str>,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

const fn key(
    scan: u16,
    label: &'static str,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    symbol: Option<&'static str>,
) -> Key {
    Key {
        scan,
        label,
        symbol,
        x,
        y,
        w,
        h,
    }
}

/// The same as `ROWS` in keys.ts.
#[rustfmt::skip]
const KEYS: &[Key] = &[
    key(0x01, "Esc", 0.0, 0.0, 1.0, 1.0, None),
    key(0x3B, "F1", 2.0, 0.0, 1.0, 1.0, None),
    key(0x3C, "F2", 3.0, 0.0, 1.0, 1.0, None),
    key(0x3D, "F3", 4.0, 0.0, 1.0, 1.0, None),
    key(0x3E, "F4", 5.0, 0.0, 1.0, 1.0, None),
    key(0x3F, "F5", 6.5, 0.0, 1.0, 1.0, None),
    key(0x40, "F6", 7.5, 0.0, 1.0, 1.0, None),
    key(0x41, "F7", 8.5, 0.0, 1.0, 1.0, None),
    key(0x42, "F8", 9.5, 0.0, 1.0, 1.0, None),
    key(0x43, "F9", 11.0, 0.0, 1.0, 1.0, None),
    key(0x44, "F10", 12.0, 0.0, 1.0, 1.0, None),
    key(0x57, "F11", 13.0, 0.0, 1.0, 1.0, None),
    key(0x58, "F12", 14.0, 0.0, 1.0, 1.0, None),
    key(0xE037, "PrtSc", 15.25, 0.0, 1.0, 1.0, None),
    key(0x46, "ScrLk", 16.25, 0.0, 1.0, 1.0, None),
    key(0xE11D, "Pause", 17.25, 0.0, 1.0, 1.0, None),
    key(0x29, "`", 0.0, 1.25, 1.0, 1.0, None),
    key(0x02, "1", 1.0, 1.25, 1.0, 1.0, None),
    key(0x03, "2", 2.0, 1.25, 1.0, 1.0, None),
    key(0x04, "3", 3.0, 1.25, 1.0, 1.0, None),
    key(0x05, "4", 4.0, 1.25, 1.0, 1.0, None),
    key(0x06, "5", 5.0, 1.25, 1.0, 1.0, None),
    key(0x07, "6", 6.0, 1.25, 1.0, 1.0, None),
    key(0x08, "7", 7.0, 1.25, 1.0, 1.0, None),
    key(0x09, "8", 8.0, 1.25, 1.0, 1.0, None),
    key(0x0A, "9", 9.0, 1.25, 1.0, 1.0, None),
    key(0x0B, "0", 10.0, 1.25, 1.0, 1.0, None),
    key(0x0C, "-", 11.0, 1.25, 1.0, 1.0, None),
    key(0x0D, "=", 12.0, 1.25, 1.0, 1.0, None),
    key(0x0E, "Backspace", 13.0, 1.25, 2.0, 1.0, Some("⟵")),
    key(0x0F, "Tab", 0.0, 2.25, 1.5, 1.0, Some("⇥")),
    key(0x10, "Q", 1.5, 2.25, 1.0, 1.0, None),
    key(0x11, "W", 2.5, 2.25, 1.0, 1.0, None),
    key(0x12, "E", 3.5, 2.25, 1.0, 1.0, None),
    key(0x13, "R", 4.5, 2.25, 1.0, 1.0, None),
    key(0x14, "T", 5.5, 2.25, 1.0, 1.0, None),
    key(0x15, "Y", 6.5, 2.25, 1.0, 1.0, None),
    key(0x16, "U", 7.5, 2.25, 1.0, 1.0, None),
    key(0x17, "I", 8.5, 2.25, 1.0, 1.0, None),
    key(0x18, "O", 9.5, 2.25, 1.0, 1.0, None),
    key(0x19, "P", 10.5, 2.25, 1.0, 1.0, None),
    key(0x1A, "[", 11.5, 2.25, 1.0, 1.0, None),
    key(0x1B, "]", 12.5, 2.25, 1.0, 1.0, None),
    key(0x2B, "\\", 13.5, 2.25, 1.5, 1.0, None),
    key(0x3A, "Caps", 0.0, 3.25, 1.75, 1.0, Some("⇪")),
    key(0x1E, "A", 1.75, 3.25, 1.0, 1.0, None),
    key(0x1F, "S", 2.75, 3.25, 1.0, 1.0, None),
    key(0x20, "D", 3.75, 3.25, 1.0, 1.0, None),
    key(0x21, "F", 4.75, 3.25, 1.0, 1.0, None),
    key(0x22, "G", 5.75, 3.25, 1.0, 1.0, None),
    key(0x23, "H", 6.75, 3.25, 1.0, 1.0, None),
    key(0x24, "J", 7.75, 3.25, 1.0, 1.0, None),
    key(0x25, "K", 8.75, 3.25, 1.0, 1.0, None),
    key(0x26, "L", 9.75, 3.25, 1.0, 1.0, None),
    key(0x27, ";", 10.75, 3.25, 1.0, 1.0, None),
    key(0x28, "'", 11.75, 3.25, 1.0, 1.0, None),
    key(0x1C, "Enter", 12.75, 3.25, 2.25, 1.0, Some("↵")),
    key(0x2A, "Shift", 0.0, 4.25, 2.25, 1.0, Some("⇧")),
    key(0x2C, "Z", 2.25, 4.25, 1.0, 1.0, None),
    key(0x2D, "X", 3.25, 4.25, 1.0, 1.0, None),
    key(0x2E, "C", 4.25, 4.25, 1.0, 1.0, None),
    key(0x2F, "V", 5.25, 4.25, 1.0, 1.0, None),
    key(0x30, "B", 6.25, 4.25, 1.0, 1.0, None),
    key(0x31, "N", 7.25, 4.25, 1.0, 1.0, None),
    key(0x32, "M", 8.25, 4.25, 1.0, 1.0, None),
    key(0x33, ",", 9.25, 4.25, 1.0, 1.0, None),
    key(0x34, ".", 10.25, 4.25, 1.0, 1.0, None),
    key(0x35, "/", 11.25, 4.25, 1.0, 1.0, None),
    key(0x36, "Shift", 12.25, 4.25, 2.75, 1.0, Some("⇧")),
    key(0x1D, "Ctrl", 0.0, 5.25, 1.25, 1.0, None),
    key(0xE05B, "Win", 1.25, 5.25, 1.25, 1.0, None),
    key(0x38, "Alt", 2.5, 5.25, 1.25, 1.0, None),
    key(0x39, "Space", 3.75, 5.25, 6.25, 1.0, Some("")),
    key(0xE038, "Alt", 10.0, 5.25, 1.25, 1.0, None),
    key(0xE05C, "Win", 11.25, 5.25, 1.25, 1.0, None),
    key(0xE05D, "Menu", 12.5, 5.25, 1.25, 1.0, None),
    key(0xE01D, "Ctrl", 13.75, 5.25, 1.25, 1.0, None),
    key(0xE052, "Ins", 15.25, 1.25, 1.0, 1.0, None),
    key(0xE047, "Home", 16.25, 1.25, 1.0, 1.0, None),
    key(0xE049, "PgUp", 17.25, 1.25, 1.0, 1.0, None),
    key(0xE053, "Del", 15.25, 2.25, 1.0, 1.0, None),
    key(0xE04F, "End", 16.25, 2.25, 1.0, 1.0, None),
    key(0xE051, "PgDn", 17.25, 2.25, 1.0, 1.0, None),
    key(0xE048, "↑", 16.25, 4.25, 1.0, 1.0, None),
    key(0xE04B, "←", 15.25, 5.25, 1.0, 1.0, None),
    key(0xE050, "↓", 16.25, 5.25, 1.0, 1.0, None),
    key(0xE04D, "→", 17.25, 5.25, 1.0, 1.0, None),
    key(0x45, "Num", 18.5, 1.25, 1.0, 1.0, None),
    key(0xE035, "/", 19.5, 1.25, 1.0, 1.0, None),
    key(0x37, "*", 20.5, 1.25, 1.0, 1.0, None),
    key(0x4A, "-", 21.5, 1.25, 1.0, 1.0, None),
    key(0x47, "7", 18.5, 2.25, 1.0, 1.0, None),
    key(0x48, "8", 19.5, 2.25, 1.0, 1.0, None),
    key(0x49, "9", 20.5, 2.25, 1.0, 1.0, None),
    key(0x4B, "4", 18.5, 3.25, 1.0, 1.0, None),
    key(0x4C, "5", 19.5, 3.25, 1.0, 1.0, None),
    key(0x4D, "6", 20.5, 3.25, 1.0, 1.0, None),
    key(0x4F, "1", 18.5, 4.25, 1.0, 1.0, None),
    key(0x50, "2", 19.5, 4.25, 1.0, 1.0, None),
    key(0x51, "3", 20.5, 4.25, 1.0, 1.0, None),
    key(0x4E, "+", 21.5, 2.25, 1.0, 2.0, None),
    key(0xE01C, "Enter", 21.5, 4.25, 1.0, 2.0, Some("↵")),
    key(0x52, "0", 18.5, 5.25, 2.0, 1.0, None),
    key(0x53, ".", 20.5, 5.25, 1.0, 1.0, None),
];

/// Drawn instead of a name when symbols are wanted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Windows,
    Menu,
}

/// What is on a key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Face {
    Text(String),
    Icon(Icon),
}

impl Face {
    /// Names get smaller letters.
    pub fn long(&self) -> bool {
        matches!(self, Self::Text(text) if text.encode_utf16().count() > 2)
    }
}

/// The right Alt key: "AltGr" on layouts that type with it.
const RIGHT_ALT: u16 = 0xE038;

pub fn face(key: &Key, letters: &HashMap<u16, String>, symbols: bool) -> Face {
    if symbols {
        match key.scan {
            0xE05B | 0xE05C => return Face::Icon(Icon::Windows),
            0xE05D => return Face::Icon(Icon::Menu),
            _ => {}
        }
    }
    // Keys with a fixed name (Esc, the numpad) are not asked for their letter.
    let asked = key.scan == RIGHT_ALT || key.label.chars().count() == 1 && key.x < 15.25;
    let typed = letters.get(&key.scan).filter(|_| asked);
    Face::Text(match typed {
        Some(typed) => typed.clone(),
        None if symbols => key.symbol.unwrap_or(key.label).to_owned(),
        None => key.label.to_owned(),
    })
}

/// A chosen key at its place in the overlay, in key units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placed {
    pub key: Key,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Layout {
    pub keys: Vec<Placed>,
    pub width: f64,
    pub height: f64,
}

/// Between the typing keys, the arrows with the keys above them, and the numpad.
const BLOCK_GAP: f64 = 0.25;
/// Between the function keys and the rest.
const GAP_Y: f64 = 0.25;
/// A row starts at most this far right of the others: as far as Z does.
const INDENT: f64 = 2.25;
const NUMBER_ROW: f64 = 1.25;
const TAB_ROW: f64 = 2.25;
const BOTTOM_ROW: f64 = 5.25;
/// Keys left of this are the typing block.
const MAIN_END: f64 = 15.0;
/// Where the arrows and the numpad begin.
const BLOCKS: [f64; 3] = [0.0, 15.25, 18.5];
const SPACE: u16 = 0x39;
const ESCAPE: u16 = 0x01;
const GRAVE: u16 = 0x29;
const SPACE_WIDTH: f64 = 6.25;
const SPACE_MIN: f64 = 2.0;

fn block_of(x: f64) -> usize {
    BLOCKS.iter().filter(|start| x >= **start).count() - 1
}
fn least(values: impl Iterator<Item = f64>) -> f64 {
    values.fold(f64::INFINITY, f64::min)
}
fn most(values: impl Iterator<Item = f64>) -> f64 {
    values.fold(f64::NEG_INFINITY, f64::max)
}

/// Escape moves down beside 1 when nothing else would be in its row.
fn drop_escape(keys: &mut [Placed]) {
    let alone = !keys.iter().any(|k| k.y == 0.0 && k.key.scan != ESCAPE);
    let digits = keys.iter().any(|k| k.y == NUMBER_ROW && k.x < MAIN_END);
    let free = !keys.iter().any(|k| k.key.scan == GRAVE);
    if alone && digits && free {
        for escape in keys.iter_mut().filter(|k| k.key.scan == ESCAPE) {
            escape.y = NUMBER_ROW;
        }
    }
}

/// Puts the keys of one block side by side, row by row, so that a key left out
/// leaves no hole. A row starts where its first key belongs, which keeps W above
/// A and S, and a row with all its keys stays as it is.
fn close_rows(keys: &mut [Placed], block: usize) {
    let first = least(keys.iter().map(|k| k.x));
    let mut rows: Vec<f64> = Vec::new();
    for k in keys.iter() {
        if !rows.contains(&k.y) {
            rows.push(k.y);
        }
    }
    let mut ends: Vec<(f64, f64)> = Vec::new();
    for y in rows {
        let mut row: Vec<&mut Placed> =
            keys.iter_mut().filter(|k| k.y == y && k.h == 1.0).collect();
        row.sort_by(|a, b| a.x.total_cmp(&b.x));
        let full = KEYS
            .iter()
            .filter(|k| block_of(k.x) == block && k.y == y)
            .count();
        let mut at = row.first().map_or(first, |k| k.x).min(first + INDENT);
        if row.len() < full {
            for k in &mut row {
                k.x = at;
                at += k.w;
            }
        }
        ends.push((y, most(row.iter().map(|k| k.x + k.w)).max(first)));
    }
    // The tall keys of the numpad end two rows.
    for tall in keys.iter_mut().filter(|k| k.h > 1.0) {
        let beside = ends
            .iter()
            .filter(|(y, _)| *y >= tall.y && *y < tall.y + tall.h);
        tall.x = most(beside.map(|(_, end)| *end)).max(first);
    }
}

/// The space bar ends where the other keys end, together with what is right of it.
fn fit_space(keys: &mut [Placed]) {
    let Some(space) = keys.iter().position(|k| k.key.scan == SPACE) else {
        return;
    };
    let (x, w) = (keys[space].x, keys[space].w);
    let right = |k: &Placed| k.y == BOTTOM_ROW && k.x > x;
    let after: f64 = keys.iter().filter(|k| right(k)).map(|k| k.w).sum();
    let reach = most(keys.iter().filter(|k| k.y != BOTTOM_ROW).map(|k| k.x + k.w));
    let reach = if reach.is_finite() {
        reach - x - after
    } else {
        SPACE_WIDTH
    };
    let width = reach.clamp(SPACE_MIN, SPACE_WIDTH);
    for k in keys.iter_mut().filter(|k| right(k)) {
        k.x += width - w;
    }
    keys[space].w = width;
}

/// The chosen keys side by side, without room for the ones left out.
pub fn layout_keys(codes: &[u16]) -> Layout {
    let mut keys: Vec<Placed> = KEYS
        .iter()
        .filter(|key| codes.contains(&key.scan))
        .map(|key| Placed {
            key: *key,
            x: key.x,
            y: key.y,
            w: key.w,
            h: key.h,
        })
        .collect();
    drop_escape(&mut keys);
    let mut width = 0.0;
    let mut placed = Vec::with_capacity(keys.len());
    for block in 0..BLOCKS.len() {
        let mut own: Vec<Placed> = keys
            .iter()
            .filter(|k| block_of(k.key.x) == block)
            .copied()
            .collect();
        if own.is_empty() {
            continue;
        }
        close_rows(&mut own, block);
        if block == 0 {
            fit_space(&mut own);
        }
        let start = least(own.iter().map(|k| k.x));
        let from = if width > 0.0 { width + BLOCK_GAP } else { 0.0 };
        for k in &mut own {
            k.x += from - start;
        }
        width = most(own.iter().map(|k| k.x + k.w));
        placed.extend(own);
    }
    // Rows without a key are not there, either.
    let mut rows: Vec<f64> = placed
        .iter()
        .flat_map(|k| [Some(k.y), (k.h > 1.0).then_some(k.y + 1.0)])
        .flatten()
        .collect();
    rows.sort_by(f64::total_cmp);
    rows.dedup();
    let functions = rows.first() == Some(&0.0);
    for k in &mut placed {
        let n = rows.iter().position(|y| *y == k.y).unwrap_or(0);
        k.y = n as f64 + if functions && n > 0 { GAP_Y } else { 0.0 };
    }
    let height = most(placed.iter().map(|k| k.y + k.h)).max(0.0);
    Layout {
        keys: placed,
        width,
        height,
    }
}

/// Width of the mouse drawing by its height.
pub const MOUSE_ASPECT: f64 = 0.64;

/// The mouse's height in key units: its shape beside one row and beside six.
pub fn mouse_units(layout: &Layout) -> f64 {
    if layout.width > 0.0 {
        layout.height.clamp(3.4, 4.5)
    } else {
        4.0
    }
}

/// The row the voice dot stands beside: its top, start and end in key units.
fn dot_row(layout: &Layout) -> (f64, f64, f64) {
    let keys = &layout.keys;
    let top = keys
        .iter()
        .find(|k| k.key.y == TAB_ROW)
        .map_or_else(|| least(keys.iter().map(|k| k.y)), |k| k.y);
    // Also the tall keys of the numpad that reach into the row.
    let row = || {
        keys.iter()
            .filter(|k| k.y < top + 0.99 && k.y + k.h > top + 0.01)
    };
    if row().next().is_none() {
        return (0.0, 0.0, layout.width);
    }
    (
        top,
        least(row().map(|k| k.x)),
        most(row().map(|k| k.x + k.w)),
    )
}

/// What one window draws: all of it, or the keys and the mouse each for itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Both,
    Keys,
    Mouse,
}

/// The parts and where they go, in percent.
pub fn parts(settings: &KeyboardSettings) -> Vec<(Part, u8, u8)> {
    if !settings.separate || !settings.mouse {
        return vec![(Part::Both, settings.x, settings.y)];
    }
    vec![
        (Part::Keys, settings.x, settings.y),
        (Part::Mouse, settings.mouse_x, settings.mouse_y),
    ]
}

/// Where everything of one part goes, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Arrangement {
    pub width: f64,
    pub height: f64,
    /// Pixels of one key unit of the keys, and of the mouse.
    pub key: f64,
    pub mouse: f64,
    /// Top left of the keys; `None` without them.
    pub keys_at: Option<(f64, f64)>,
    /// Top left of the mouse and its height.
    pub mouse_at: Option<(f64, f64, f64)>,
    /// The middle of the voice dot and its size.
    pub dot: Option<(f64, f64, f64)>,
}

/// The room for the dot is kept whether there is a call or not, so nothing
/// moves when one starts.
fn arrange(
    settings: &KeyboardSettings,
    layout: &Layout,
    key: f64,
    mouse_unit: f64,
    part: Part,
) -> Arrangement {
    let keys = part != Part::Mouse && layout.width > 0.0;
    let mouse = part != Part::Keys && settings.mouse;
    // The dot goes with the keys; with the mouse where there are none.
    let dotted = settings.voice_dot && (keys || mouse && layout.width == 0.0);
    let left = settings.mouse_side == "left";
    let unit = if keys { key } else { mouse_unit };
    let padding = 0.1 * unit;
    let (keys_width, keys_height) = if keys {
        (layout.width * key, layout.height * key)
    } else {
        (0.0, 0.0)
    };
    let mouse_height = if mouse {
        mouse_unit * mouse_units(layout)
    } else {
        0.0
    };
    let mouse_width = mouse_height * MOUSE_ASPECT;
    let tall = keys_height.max(mouse_height);
    let mut gap = if keys && mouse { 0.6 * key } else { 0.0 };
    let (mut pad_left, mut pad_right) = (padding, padding);
    let mut dot = None;
    if dotted {
        let size = 0.9 * unit;
        let margin = 0.1 * unit;
        let need = size + 2.0 * margin;
        if keys {
            let (top, start, end) = dot_row(layout);
            let y = padding + tall - keys_height + (top + 0.5) * key;
            let (start, end) = (start * key, end * key);
            if mouse && left {
                gap += (need - gap - start).max(0.0);
                dot = Some((padding + mouse_width + (gap + start) / 2.0, y, size));
            } else if mouse {
                gap += (need - (keys_width - end) - gap).max(0.0);
                dot = Some((padding + (end + keys_width + gap) / 2.0, y, size));
            } else {
                let x = padding + end + margin + size / 2.0;
                pad_right = padding.max(x + size / 2.0 + margin - padding - keys_width);
                dot = Some((x, y, size));
            }
        } else {
            pad_left = need;
            dot = Some((margin + size / 2.0, padding + mouse_height * 0.25, size));
        }
    }
    let (keys_x, mouse_x) = if left {
        (pad_left + mouse_width + gap, pad_left)
    } else {
        (pad_left, pad_left + keys_width + gap)
    };
    Arrangement {
        width: pad_left + keys_width + gap + mouse_width + pad_right,
        height: tall + 2.0 * padding,
        key,
        mouse: mouse_unit,
        keys_at: keys.then_some((keys_x, padding + tall - keys_height)),
        mouse_at: mouse.then_some((mouse_x, padding + tall - mouse_height, mouse_height)),
        dot,
    }
}

/// Pixels of one key unit at 100 %, the space between keys included.
const UNIT: f64 = 38.0;

/// Where everything goes, smaller where it would not fit into `room`.
/// `scale`: that of the monitor.
pub fn arranged(
    settings: &KeyboardSettings,
    layout: &Layout,
    room: (f64, f64),
    scale: f64,
    part: Part,
) -> Arrangement {
    let key = UNIT * f64::from(settings.size) / 100.0 * scale;
    let mouse = if settings.same_size {
        key
    } else {
        UNIT * f64::from(settings.mouse_size) / 100.0 * scale
    };
    let fit = |part| {
        let all = arrange(settings, layout, key, mouse, part);
        let one = |room: f64, side: f64| if side > 0.0 { room / side } else { 1.0 };
        one(room.0, all.width).min(one(room.1, all.height)).min(1.0)
    };
    let (keys, mice) = if settings.separate {
        (fit(Part::Keys), fit(Part::Mouse))
    } else {
        let both = fit(Part::Both);
        (both, both)
    };
    arrange(settings, layout, key * keys, mouse * mice, part)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(serde::Deserialize)]
    struct Case {
        settings: KeyboardSettings,
        keys: Vec<[f64; 5]>,
        units: [f64; 4],
        parts: Vec<Drawn>,
    }
    #[derive(serde::Deserialize)]
    struct Drawn {
        part: String,
        width: f64,
        height: f64,
        dot: Option<[f64; 3]>,
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 0.002
    }

    /// The file is written by frontend/src/keyboard/places.test.ts.
    #[test]
    fn the_page_has_the_same_places() {
        let file = include_str!("../../../../frontend/src/keyboard/places.json");
        let cases: Vec<Case> = serde_json::from_str(file).unwrap();
        assert!(cases.len() > 8);
        for (n, case) in cases.iter().enumerate() {
            let layout = layout_keys(&case.settings.keys);
            assert_eq!(layout.keys.len(), case.keys.len(), "case {n}");
            for [scan, x, y, w, h] in &case.keys {
                let here = layout
                    .keys
                    .iter()
                    .find(|k| f64::from(k.key.scan) == *scan)
                    .unwrap();
                let same = [(here.x, x), (here.y, y), (here.w, w), (here.h, h)];
                assert!(
                    same.iter().all(|(a, b)| close(*a, **b)),
                    "case {n}: {here:?}"
                );
            }
            for drawn in &case.parts {
                let part = match drawn.part.as_str() {
                    "keys" => Part::Keys,
                    "mouse" => Part::Mouse,
                    _ => Part::Both,
                };
                let here = arranged(&case.settings, &layout, (1200.0, 700.0), 1.0, part);
                assert!(
                    close(here.width, drawn.width) && close(here.height, drawn.height),
                    "case {n}: {here:?}"
                );
                assert_eq!(here.dot.is_some(), drawn.dot.is_some(), "case {n}");
                if let (Some((x, y, size)), Some(dot)) = (here.dot, drawn.dot) {
                    assert!(
                        close(x, dot[0]) && close(y, dot[1]) && close(size, dot[2]),
                        "case {n}"
                    );
                }
                assert!(close(here.key, case.units[0]) && close(here.mouse, case.units[1]));
                if let Some((_, _, height)) = here.mouse_at {
                    assert!(close(height, case.units[2]), "case {n}");
                }
            }
        }
    }

    #[test]
    fn letters_of_the_layout_and_signs() {
        let key = |scan| KEYS.iter().find(|k| k.scan == scan).unwrap();
        let letters = HashMap::from([(0x10, "A".to_owned()), (0xE038, "AltGr".to_owned())]);
        let text = |scan, symbols| match face(key(scan), &letters, symbols) {
            Face::Text(text) => text,
            Face::Icon(icon) => format!("{icon:?}"),
        };
        assert_eq!(text(0x10, false), "A");
        assert_eq!(text(0xE038, true), "AltGr");
        assert_eq!([text(0x2A, false), text(0x2A, true)], ["Shift", "⇧"]);
        assert_eq!(
            [text(0xE05B, false), text(0xE05B, true)],
            ["Win", "Windows"]
        );
        assert_eq!(text(0x39, true), "");
        assert!(
            face(key(0x01), &letters, false).long() && !face(key(0x10), &letters, false).long()
        );
    }

    #[test]
    fn it_knows_every_key_the_settings_allow() {
        let known: Vec<u16> = KEYS.iter().map(|k| k.scan).collect();
        assert_eq!(known.len(), crate::keyboard::parse::KEYS.len());
        assert!(
            crate::keyboard::parse::KEYS
                .iter()
                .all(|k| known.contains(k))
        );
    }
}
