// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! The pictures of the statistics and the keys, drawn with Direct2D in memory.
//! They look like `OverlayReadout.tsx` and `KeyboardReadout.tsx`, which the
//! preview in the app shows; colours and sizes are those of keyboard.css.

use std::collections::HashMap;

use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D_SIZE_F, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED,
    D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN, D2D1_FILL_MODE_ALTERNATE, D2D1_GRADIENT_STOP,
    D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ARC_SEGMENT, D2D1_ARC_SIZE_LARGE, D2D1_ARC_SIZE_SMALL, D2D1_CAP_STYLE_ROUND,
    D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_ELLIPSE, D2D1_EXTEND_MODE_CLAMP,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_GAMMA_2_2, D2D1_LINE_JOIN_ROUND,
    D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES, D2D1_QUADRATIC_BEZIER_SEGMENT,
    D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES, D2D1_RENDER_TARGET_PROPERTIES,
    D2D1_RENDER_TARGET_TYPE_SOFTWARE, D2D1_ROUNDED_RECT, D2D1_STROKE_STYLE_PROPERTIES,
    D2D1_SWEEP_DIRECTION_CLOCKWISE, D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE,
    D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, D2D1CreateFactory, ID2D1DCRenderTarget, ID2D1Factory,
    ID2D1PathGeometry, ID2D1SolidColorBrush, ID2D1StrokeStyle,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT, DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_MEDIUM,
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_METRICS,
    DWRITE_WORD_WRAPPING_NO_WRAP, DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat,
    IDWriteTextLayout,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS,
    DeleteDC, DeleteObject, GdiFlush, HBITMAP, HDC, HGDIOBJ, SelectObject,
};
use windows::core::{BOOL, HSTRING, Result, w};
use windows_numerics::{Matrix3x2, Vector2};

use super::layout::{Arrangement, Face, Icon, Layout, MOUSE_ASPECT, face};
use super::readout::{Line, side_by_side};
use crate::keyboard::{KeyboardSettings, parse};
use crate::overlay::OverlaySettings;

pub type Rgb = [u8; 3];
const WHITE: Rgb = [255, 255, 255];
const BLACK: Rgb = [0, 0, 0];
const GREEN: Rgb = [0x7d, 0xff, 0x6b];
const CYAN: Rgb = [0x5c, 0xe1, 0xff];
const YELLOW: Rgb = [0xff, 0xd8, 0x4d];
/// The glass of the keys, and what is written on a light pressed one.
const GLASS: Rgb = [24, 27, 36];
const INK: Rgb = [0x0b, 0x0d, 0x12];

/// What depends on the look of the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    /// The accent on this light or dark app, and the strong one of a pressed key.
    pub accent: Rgb,
    pub pressed: Rgb,
    pub good: Rgb,
    pub bad: Rgb,
}

impl Palette {
    /// As in tokens.css.
    pub fn of(theme: &str, dark: bool) -> Self {
        let (light, bright) = match theme {
            "blue" => ([0x0a, 0x6c, 0xff], [0x7c, 0xb3, 0xff]),
            "violet" => ([0x7c, 0x4d, 0xff], [0xc4, 0xb5, 0xfd]),
            "cyan" => ([0x08, 0x91, 0xb2], [0x67, 0xe8, 0xf9]),
            "ember" => ([0xe5, 0x48, 0x4d], [0xfd, 0xa4, 0xaf]),
            "lime" => ([0x3f, 0x7d, 0x0b], [0xbe, 0xf2, 0x64]),
            "amber" => ([0xb2, 0x6b, 0x00], [0xfc, 0xd3, 0x4d]),
            _ => ([0x12, 0xa1, 0x50], [0x86, 0xef, 0xac]),
        };
        Self {
            accent: if dark { bright } else { light },
            pressed: light,
            good: if dark { [74, 222, 128] } else { [22, 163, 74] },
            bad: if dark { [251, 113, 133] } else { [220, 53, 69] },
        }
    }
}

fn color(rgb: Rgb, alpha: f32) -> D2D1_COLOR_F {
    let part = |value: u8| f32::from(value) / 255.0;
    D2D1_COLOR_F {
        r: part(rgb[0]),
        g: part(rgb[1]),
        b: part(rgb[2]),
        a: alpha,
    }
}
fn at(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}

/// Pixels in memory: blue, green, red and alpha, already multiplied by it.
#[derive(Clone, Default)]
pub struct Picture {
    pub width: i32,
    pub height: i32,
    px: Vec<u8>,
}

impl Picture {
    /// Lays `upper` over this one, which has the same size.
    fn under(&mut self, upper: &Self) {
        for (low, high) in self
            .px
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(upper.px.as_chunks::<4>().0.iter())
        {
            let through = 255 - u32::from(high[3]);
            if through == 255 {
                continue;
            }
            for (l, h) in low.iter_mut().zip(high) {
                *l = (u32::from(*h) + (u32::from(*l) * through + 127) / 255).min(255) as u8;
            }
        }
    }

    /// The black shadow of this picture: `sigma` wide, `down` lower, `strength`
    /// dark. `clear`: none of it where the picture itself is.
    fn shadow(&self, sigma: f32, down: f32, strength: f32, clear: bool) -> Self {
        let (w, h) = (self.width as usize, self.height as usize);
        let reach = (sigma * 3.0).ceil().max(1.0) as usize;
        let kernel: Vec<f32> = {
            let raw: Vec<f32> = (0..=2 * reach)
                .map(|i| (-(i as f32 - reach as f32).powi(2) / (2.0 * sigma * sigma)).exp())
                .collect();
            let sum: f32 = raw.iter().sum();
            raw.iter().map(|v| v / sum).collect()
        };
        let mask: Vec<f32> = self
            .px
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| f32::from(p[3]) / 255.0)
            .collect();
        let mut across = vec![0.0f32; w * h];
        for y in 0..h {
            let row = &mask[y * w..(y + 1) * w];
            if row.iter().all(|v| *v == 0.0) {
                continue;
            }
            for x in 0..w {
                let from = x.saturating_sub(reach);
                let to = (x + reach).min(w - 1);
                across[y * w + x] = (from..=to).map(|i| row[i] * kernel[i + reach - x]).sum();
            }
        }
        let down = down.round() as isize;
        let mut px = vec![0u8; w * h * 4];
        for y in 0..h {
            let middle = y as isize - down;
            for x in 0..w {
                let mut sum = 0.0;
                for (k, weight) in kernel.iter().enumerate() {
                    let row = middle + k as isize - reach as isize;
                    if (0..h as isize).contains(&row) {
                        sum += across[row as usize * w + x] * weight;
                    }
                }
                let left = if clear { 1.0 - mask[y * w + x] } else { 1.0 };
                px[(y * w + x) * 4 + 3] = (sum * strength * left * 255.0).round() as u8;
            }
        }
        Self {
            width: self.width,
            height: self.height,
            px,
        }
    }

    #[cfg(test)]
    pub fn pixels(&self) -> &[u8] {
        &self.px
    }
}

/// A bitmap of Windows that Direct2D draws on.
pub struct Canvas {
    pub width: i32,
    pub height: i32,
    pub dc: HDC,
    bitmap: HBITMAP,
    before: HGDIOBJ,
    bits: *mut u8,
    target: ID2D1DCRenderTarget,
}

impl Drop for Canvas {
    fn drop(&mut self) {
        // SAFETY: made in `Painter::canvas`, and not used after this.
        unsafe {
            SelectObject(self.dc, self.before);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

impl Canvas {
    fn pixels(&mut self) -> &mut [u8] {
        let size = self.width as usize * self.height as usize * 4;
        // SAFETY: the bitmap has that many bytes and lives as long as `self`;
        // GDI has finished with it.
        unsafe {
            let _ = GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, size)
        }
    }

    fn picture(&mut self) -> Picture {
        Picture {
            width: self.width,
            height: self.height,
            px: self.pixels().to_vec(),
        }
    }

    #[cfg(test)]
    pub fn shown(&mut self) -> Vec<u8> {
        self.pixels().to_vec()
    }

    /// Shows that picture, which has the size of this.
    pub fn put(&mut self, picture: &Picture) {
        self.pixels().copy_from_slice(&picture.px);
    }

    /// Only a part of it.
    fn put_part(&mut self, picture: &Picture, part: [i32; 4]) {
        let (w, h) = (self.width, self.height);
        let [left, right] = [part[0], part[2]].map(|x| x.clamp(0, w));
        let [top, bottom] = [part[1], part[3]].map(|y| y.clamp(0, h));
        let pixels = self.pixels();
        for y in top..bottom {
            let row = ((y * w + left) * 4) as usize..((y * w + right) * 4) as usize;
            pixels[row.clone()].copy_from_slice(&picture.px[row]);
        }
    }

    fn draw(
        &self,
        fresh: bool,
        work: impl FnOnce(&ID2D1DCRenderTarget) -> Result<()>,
    ) -> Result<()> {
        let all = RECT {
            left: 0,
            top: 0,
            right: self.width,
            bottom: self.height,
        };
        // SAFETY: the device context and its bitmap live as long as `self`.
        unsafe {
            self.target.BindDC(self.dc, &all)?;
            self.target.BeginDraw();
            self.target.SetTransform(&Matrix3x2::identity());
            self.target
                .SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            if fresh {
                self.target.Clear(None);
            }
            let done = work(&self.target);
            self.target.EndDraw(None, None)?;
            done
        }
    }
}

/// A drawing in the notation of SVG: M, L, H, V, Q, A and Z, also in small
/// letters.
fn outline(factory: &ID2D1Factory, d: &str) -> Result<ID2D1PathGeometry> {
    // SAFETY: plain calls; the sink is closed before the geometry is used.
    unsafe {
        let path = factory.CreatePathGeometry()?;
        let sink = path.Open()?;
        sink.SetFillMode(D2D1_FILL_MODE_ALTERNATE);
        let (mut x, mut y, mut from) = (0.0f32, 0.0f32, (0.0f32, 0.0f32));
        let mut open = false;
        for (command, numbers) in commands(d) {
            let small = command.is_ascii_lowercase();
            let by = |x: f32, y: f32| if small { (x, y) } else { (0.0, 0.0) };
            match command.to_ascii_uppercase() {
                'M' => {
                    if open {
                        sink.EndFigure(D2D1_FIGURE_END_OPEN);
                    }
                    for (n, pair) in numbers.as_chunks::<2>().0.iter().enumerate() {
                        let (dx, dy) = by(x, y);
                        (x, y) = (pair[0] + dx, pair[1] + dy);
                        if n == 0 {
                            from = (x, y);
                            sink.BeginFigure(at(x, y), D2D1_FIGURE_BEGIN_FILLED);
                        } else {
                            sink.AddLine(at(x, y));
                        }
                    }
                    open = true;
                }
                'L' => {
                    for pair in numbers.as_chunks::<2>().0.iter() {
                        let (dx, dy) = by(x, y);
                        (x, y) = (pair[0] + dx, pair[1] + dy);
                        sink.AddLine(at(x, y));
                    }
                }
                'H' => {
                    for value in numbers {
                        x = value + by(x, y).0;
                        sink.AddLine(at(x, y));
                    }
                }
                'V' => {
                    for value in numbers {
                        y = value + by(x, y).1;
                        sink.AddLine(at(x, y));
                    }
                }
                'Q' => {
                    for four in numbers.as_chunks::<4>().0.iter() {
                        let (dx, dy) = by(x, y);
                        let bend = at(four[0] + dx, four[1] + dy);
                        (x, y) = (four[2] + dx, four[3] + dy);
                        sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT {
                            point1: bend,
                            point2: at(x, y),
                        });
                    }
                }
                'A' => {
                    for seven in numbers.as_chunks::<7>().0.iter() {
                        let (dx, dy) = by(x, y);
                        (x, y) = (seven[5] + dx, seven[6] + dy);
                        sink.AddArc(&D2D1_ARC_SEGMENT {
                            point: at(x, y),
                            size: D2D_SIZE_F {
                                width: seven[0],
                                height: seven[1],
                            },
                            rotationAngle: seven[2],
                            sweepDirection: if seven[4] == 0.0 {
                                D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE
                            } else {
                                D2D1_SWEEP_DIRECTION_CLOCKWISE
                            },
                            arcSize: if seven[3] == 0.0 {
                                D2D1_ARC_SIZE_SMALL
                            } else {
                                D2D1_ARC_SIZE_LARGE
                            },
                        });
                    }
                }
                'Z' if open => {
                    sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                    (x, y) = from;
                    open = false;
                }
                _ => {}
            }
        }
        if open {
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
        }
        sink.Close()?;
        Ok(path)
    }
}

/// Each letter of such a drawing with its numbers.
fn commands(d: &str) -> Vec<(char, Vec<f32>)> {
    let mut all: Vec<(char, Vec<f32>)> = Vec::new();
    let mut word = String::new();
    let end = |word: &mut String, all: &mut Vec<(char, Vec<f32>)>| {
        if let (Ok(number), Some(last)) = (word.parse(), all.last_mut()) {
            last.1.push(number);
        }
        word.clear();
    };
    for c in d.chars() {
        match c {
            'a'..='z' | 'A'..='Z' => {
                end(&mut word, &mut all);
                all.push((c, Vec::new()));
            }
            // ".5.6" and "1-2" are two numbers each.
            '-' => {
                end(&mut word, &mut all);
                word.push(c);
            }
            '.' if word.contains('.') => {
                end(&mut word, &mut all);
                word.push(c);
            }
            '0'..='9' | '.' => word.push(c),
            _ => end(&mut word, &mut all),
        }
    }
    end(&mut word, &mut all);
    all
}

/// The mouse, in a field of 96 by 150.
const MOUSE_BODY: &str =
    "M17 62 H83 Q89 62 88 68 L79 136 Q78 145 68 145 H32 Q22 145 21 136 L12 68 Q11 62 17 62 Z";
const MOUSE_PARTS: [(u16, &str); 5] = [
    (
        parse::MOUSE_LEFT,
        "M45 4 H25 Q19 4 18 10 L12.5 50 Q12 56 18 56 H39 V17 Q39 11 45 9 Z",
    ),
    (
        parse::MOUSE_RIGHT,
        "M55 4 H75 Q81 4 82 10 L87.5 50 Q88 56 82 56 H61 V17 Q61 11 55 9 Z",
    ),
    (
        parse::MOUSE_MIDDLE,
        "M50 14 Q57 14 57 21 V42 Q57 49 50 49 Q43 49 43 42 V21 Q43 14 50 14 Z",
    ),
    (
        parse::MOUSE_X2,
        "M17 71 Q16.5 67.5 20 68.5 L25 70 Q27.5 71 28 73.5 L30.5 92 Q31 95.5 27.5 95 L23 94 Q20 93.5 19.5 91 Z",
    ),
    (
        parse::MOUSE_X1,
        "M21 101 Q20.5 97.5 24 98.5 L29 100 Q31.5 101 32 103.5 L34.5 122 Q35 125.5 31.5 125 L27 124 Q24 123.5 23.5 121 Z",
    ),
];
const MOUSE_TICKS: [(u16, &str); 2] = [
    (parse::WHEEL_UP, "M44 10 L50 4 L56 10"),
    (parse::WHEEL_DOWN, "M44 53 L50 59 L56 53"),
];
/// In a field of 16 by 16.
const WINDOWS: &str = "M1 1h6.3v6.3H1zM8.7 1H15v6.3H8.7zM1 8.7h6.3V15H1zM8.7 8.7H15V15H8.7z";
const MENU: &str = "M2 1h12v14H2zM3.6 2.6v10.8h8.8V2.6zM5 4.5h6V6H5zM5 7.25h6v1.5H5zM5 10h6v1.5H5z";
/// Lucide's `mic-off` and `headphone-off`, in a field of 24 by 24.
const MUTED: &str = "M12 19v3M15 9.34V5a3 3 0 0 0-5.68-1.33M16.95 16.95A7 7 0 0 1 5 12v-2M18.89 13.23A7 7 0 0 0 19 12v-2M2 2l20 20M9 9v3a3 3 0 0 0 5.12 2.12";
const DEAF: &str = "M21 14h-1.343M9.128 3.47A9 9 0 0 1 21 12v3.343M2 2l20 20M20.414 20.414A2 2 0 0 1 19 21h-1a2 2 0 0 1-2-2v-3M3 14h3a2 2 0 0 1 2 2v3a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-7a9 9 0 0 1 2.636-6.364";

/// What one key or button looks like now.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Lit {
    pub down: bool,
    /// 1 right after it was let go, then less.
    pub fading: f32,
    /// A lock key that is on.
    pub on: bool,
}

/// The keys without anything pressed, and what is needed to press them.
pub struct Board {
    /// The shadows alone, the keys without letters, and with them.
    shade: Picture,
    bare: Picture,
    idle: Picture,
    keys: Vec<Cap>,
    mouse: Option<Mice>,
    dot: Option<(f32, f32, f32)>,
    /// One key unit.
    unit: f32,
    scale: f32,
    /// Fill and ink of a pressed key.
    pressed: (Rgb, Rgb),
    glass: f32,
    palette: Palette,
    /// A pressed key gets a little smaller.
    moves: bool,
}

struct Cap {
    scan: u16,
    rect: D2D_RECT_F,
    face: Face,
}

struct Mice {
    left: f32,
    top: f32,
    /// Pixels of one unit of the drawing.
    size: f32,
    parts: Vec<(u16, ID2D1PathGeometry)>,
    ticks: Vec<(u16, ID2D1PathGeometry)>,
}

impl Board {
    pub fn size(&self) -> (i32, i32) {
        (self.idle.width, self.idle.height)
    }
}

/// How a cap is drawn.
struct Glass {
    outlined: bool,
    alpha: f32,
}

pub struct Painter {
    factory: ID2D1Factory,
    write: IDWriteFactory,
    family: HSTRING,
    round: ID2D1StrokeStyle,
    joined: ID2D1StrokeStyle,
}

impl Painter {
    pub fn new() -> Result<Self> {
        // SAFETY: plain factory calls.
        unsafe {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let write: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let mut fonts = None;
            write.GetSystemFontCollection(&mut fonts, false)?;
            let new = HSTRING::from("Segoe UI Variable Text");
            let (mut index, mut found) = (0, BOOL::default());
            if let Some(fonts) = fonts {
                fonts.FindFamilyName(&new, &mut index, &mut found)?;
            }
            let style = |ends| {
                factory.CreateStrokeStyle(
                    &D2D1_STROKE_STYLE_PROPERTIES {
                        startCap: ends,
                        endCap: ends,
                        dashCap: ends,
                        lineJoin: D2D1_LINE_JOIN_ROUND,
                        miterLimit: 10.0,
                        ..Default::default()
                    },
                    None,
                )
            };
            Ok(Self {
                round: style(D2D1_CAP_STYLE_ROUND)?,
                joined: style(Default::default())?,
                family: if found.as_bool() {
                    new
                } else {
                    HSTRING::from("Segoe UI")
                },
                factory,
                write,
            })
        }
    }

    pub fn canvas(&self, width: i32, height: i32) -> Result<Canvas> {
        let (width, height) = (width.max(1), height.max(1));
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                // From the top down.
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let how = D2D1_RENDER_TARGET_PROPERTIES {
            // Small and seldom drawn: not worth a device on the graphics card.
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            ..Default::default()
        };
        // SAFETY: everything made here is owned by the canvas, which frees it.
        unsafe {
            let target = self.factory.CreateDCRenderTarget(&how)?;
            let mut bits = std::ptr::null_mut();
            let bitmap = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
            let dc = CreateCompatibleDC(None);
            let before = SelectObject(dc, bitmap.into());
            Ok(Canvas {
                width,
                height,
                dc,
                bitmap,
                before,
                bits: bits.cast(),
                target,
            })
        }
    }

    fn format(
        &self,
        size: f32,
        weight: DWRITE_FONT_WEIGHT,
        align: DWRITE_TEXT_ALIGNMENT,
    ) -> Result<IDWriteTextFormat> {
        // SAFETY: plain calls on an object that was just made.
        unsafe {
            let format = self.write.CreateTextFormat(
                &self.family,
                None,
                weight,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size,
                w!("en-us"),
            )?;
            format.SetTextAlignment(align)?;
            format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            Ok(format)
        }
    }

    fn text(
        &self,
        text: &str,
        format: &IDWriteTextFormat,
        width: f32,
        height: f32,
    ) -> Result<IDWriteTextLayout> {
        let text: Vec<u16> = text.encode_utf16().collect();
        // SAFETY: the text is copied.
        unsafe { self.write.CreateTextLayout(&text, format, width, height) }
    }

    fn width_of(&self, text: &str, format: &IDWriteTextFormat) -> Result<f32> {
        let layout = self.text(text, format, 0.0, 0.0)?;
        let mut metrics = DWRITE_TEXT_METRICS::default();
        // SAFETY: a plain query.
        unsafe { layout.GetMetrics(&mut metrics)? };
        Ok(metrics.widthIncludingTrailingWhitespace)
    }

    /// The statistics. `None` without any. `margin`: around the panel, for the
    /// shadow of its letters.
    pub fn statistics(
        &self,
        lines: &[Line],
        settings: &OverlaySettings,
        scale: f32,
        palette: &Palette,
        margin: i32,
    ) -> Result<Option<Picture>> {
        if lines.is_empty() {
            return Ok(None);
        }
        let ink = match settings.font_color.as_str() {
            "accent" => palette.accent,
            "green" => GREEN,
            "cyan" => CYAN,
            "yellow" => YELLOW,
            _ => WHITE,
        };
        let size = scale
            * match settings.font_size.as_str() {
                "small" => 12.0,
                "large" => 18.0,
                _ => 14.0,
            };
        let (row, pad_x, pad_y) = (size * 1.35, 10.0 * scale, 6.0 * scale);
        let label = self.format(
            size,
            DWRITE_FONT_WEIGHT_MEDIUM,
            DWRITE_TEXT_ALIGNMENT_LEADING,
        )?;
        let value = self.format(size, DWRITE_FONT_WEIGHT_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING)?;
        // Text, whether it is bold or faint, and its left, row and width.
        let mut pieces: Vec<(String, bool, bool, f32, usize, f32)> = Vec::new();
        let (mut width, rows);
        if settings.layout == "stacked" {
            let mut labels = 0.0f32;
            let mut values = Vec::new();
            for line in lines {
                labels = labels.max(self.width_of(line.label, &label)?);
                values.push(self.width_of(&line.value, &value)?);
            }
            let widest = values.iter().copied().fold(0.0, f32::max);
            width = labels + 2.2 * size + widest;
            for (n, line) in lines.iter().enumerate() {
                pieces.push((line.label.to_owned(), false, false, 0.0, n, labels));
                pieces.push((
                    line.value.clone(),
                    true,
                    false,
                    width - values[n],
                    n,
                    values[n],
                ));
            }
            rows = lines.len();
        } else {
            width = 0.0;
            let all = side_by_side(lines, settings.layout == "double");
            rows = all.len();
            for (n, runs) in all.into_iter().enumerate() {
                let mut x = 0.0;
                for run in runs {
                    x += run.before * size;
                    let wide = self.width_of(&run.text, if run.bold { &value } else { &label })?;
                    pieces.push((run.text, run.bold, run.faint, x, n, wide));
                    x += wide + run.after * size;
                }
                width = f32::max(width, x);
            }
        }
        let edge = margin as f32;
        let (wide, high) = (width + 2.0 * pad_x, rows as f32 * row + 2.0 * pad_y);
        let mut canvas = self.canvas(
            wide.ceil() as i32 + 2 * margin,
            high.ceil() as i32 + 2 * margin,
        )?;
        canvas.draw(true, |target| {
            for (text, bold, faint, x, n, w) in &pieces {
                let layout = self.text(text, if *bold { &value } else { &label }, w.ceil(), row)?;
                // SAFETY: drawing on a target that is being drawn on.
                unsafe {
                    let brush = target
                        .CreateSolidColorBrush(&color(ink, if *faint { 0.6 } else { 1.0 }), None)?;
                    let origin = at(edge + pad_x + x, edge + pad_y + *n as f32 * row);
                    target.DrawTextLayout(origin, &layout, &brush, D2D1_DRAW_TEXT_OPTIONS_NONE);
                }
            }
            Ok(())
        })?;
        let letters = canvas.picture();
        let ground = settings.opacity;
        canvas.draw(true, |target| {
            // SAFETY: as above.
            unsafe {
                let brush =
                    target.CreateSolidColorBrush(&color(BLACK, f32::from(ground) / 100.0), None)?;
                target.FillRoundedRectangle(&rounded(edge, edge, wide, high, 8.0 * scale), &brush);
            }
            Ok(())
        })?;
        let mut done = canvas.picture();
        done.under(&letters.shadow(3.0 * scale, 0.0, 0.6, false));
        done.under(&letters.shadow(scale, scale, 0.9, false));
        done.under(&letters);
        Ok(Some(done))
    }

    /// The keys and the mouse with nothing pressed.
    #[allow(clippy::too_many_arguments)]
    pub fn board(
        &self,
        settings: &KeyboardSettings,
        letters: &HashMap<u16, String>,
        layout: &Layout,
        places: &Arrangement,
        scale: f32,
        palette: Palette,
        moves: bool,
        margin: i32,
    ) -> Result<Board> {
        let edge = margin as f32;
        let glass = Glass {
            outlined: settings.style == "outline",
            alpha: f32::from(settings.opacity) / 100.0,
        };
        let unit = places.key as f32;
        let symbols = settings.legends == "symbols";
        let mut keys = Vec::new();
        if let Some((left, top)) = places.keys_at {
            for placed in &layout.keys {
                let cell = 0.05 * unit;
                let x = edge + left as f32 + placed.x as f32 * unit + cell;
                let y = edge + top as f32 + placed.y as f32 * unit + cell;
                keys.push(Cap {
                    scan: placed.key.scan,
                    rect: D2D_RECT_F {
                        left: x,
                        top: y,
                        right: x + placed.w as f32 * unit - 2.0 * cell,
                        bottom: y + placed.h as f32 * unit - 2.0 * cell,
                    },
                    face: face(&placed.key, letters, symbols),
                });
            }
        }
        let mouse = match places.mouse_at {
            Some((left, top, height)) => {
                let draw = |d| outline(&self.factory, d);
                let mut parts = Vec::new();
                for (id, d) in MOUSE_PARTS {
                    let side = id == parse::MOUSE_X1 || id == parse::MOUSE_X2;
                    if (settings.wheel || id != parse::MOUSE_MIDDLE)
                        && (settings.side_buttons || !side)
                    {
                        parts.push((id, draw(d)?));
                    }
                }
                let mut ticks = Vec::new();
                for (id, d) in MOUSE_TICKS.iter().filter(|_| settings.wheel) {
                    ticks.push((*id, draw(d)?));
                }
                Some(Mice {
                    left: edge + left as f32,
                    top: edge + top as f32,
                    size: height as f32 * MOUSE_ASPECT as f32 / 96.0,
                    parts,
                    ticks,
                })
            }
            None => None,
        };
        let size = |side: f64| side.ceil() as i32 + 2 * margin;
        let mut canvas = self.canvas(size(places.width), size(places.height))?;

        // Whole keys for their shadow, then the glass, then the letters.
        canvas.draw(true, |target| {
            // SAFETY: drawing on a target that is being drawn on.
            unsafe {
                let brush = target.CreateSolidColorBrush(&color(BLACK, 1.0), None)?;
                for cap in &keys {
                    target.FillRoundedRectangle(&cap.shape(unit, 0.0), &brush);
                }
            }
            Ok(())
        })?;
        let solid = canvas.picture();
        let shade = if glass.outlined {
            solid.shadow(1.5 * scale, scale, 0.6, true)
        } else {
            solid.shadow((0.08 * unit).max(0.3), 0.06 * unit, 0.4, true)
        };
        canvas.draw(true, |target| {
            keys.iter()
                .try_for_each(|cap| self.cap(target, cap, unit, scale, &glass))
        })?;
        let mut bare = shade.clone();
        bare.under(&canvas.picture());
        if let Some(mouse) = &mouse {
            let body = outline(&self.factory, MOUSE_BODY)?;
            canvas.draw(true, |target| {
                let shapes = std::iter::once(&body).chain(mouse.parts.iter().map(|(_, p)| p));
                // SAFETY: as above.
                unsafe {
                    let (fill, rim) = glass.mouse(target)?;
                    mouse.enter(target);
                    for shape in shapes {
                        target.FillGeometry(shape, &fill, None);
                        let wide = if glass.outlined { 2.4 } else { 1.6 };
                        target.DrawGeometry(shape, &rim, wide, &self.joined);
                    }
                    target.SetTransform(&Matrix3x2::identity());
                }
                Ok(())
            })?;
            let faces = canvas.picture();
            bare.under(&faces.shadow(2.0 * scale, 2.0 * scale, 0.4, false));
            bare.under(&faces);
        }
        canvas.draw(true, |target| {
            keys.iter()
                .try_for_each(|cap| self.legend(target, cap, unit, 1.0, (0.0, 0.0), WHITE))
        })?;
        let legends = canvas.picture();
        let mut idle = bare.clone();
        idle.under(&legends.shadow(scale, scale, 0.75, false));
        idle.under(&legends);
        let pressed = match settings.pressed_color.as_str() {
            "white" => (WHITE, INK),
            "green" => (GREEN, INK),
            "cyan" => (CYAN, INK),
            "yellow" => (YELLOW, INK),
            _ => (palette.pressed, WHITE),
        };
        Ok(Board {
            shade,
            bare,
            idle,
            keys,
            mouse,
            dot: places
                .dot
                .map(|(x, y, size)| (edge + x as f32, edge + y as f32, size as f32)),
            unit: if places.keys_at.is_some() {
                unit
            } else {
                places.mouse as f32
            },
            scale,
            pressed,
            glass: glass.alpha,
            palette,
            moves,
        })
    }

    /// Shows a board with what is pressed now. `voice`: the call, 0 to 4.
    pub fn press(
        &self,
        canvas: &mut Canvas,
        board: &Board,
        lit: impl Fn(u16) -> Lit,
        voice: u8,
    ) -> Result<()> {
        canvas.put(&board.idle);
        let (fill, ink) = board.pressed;
        let active: Vec<(&Cap, Lit)> = board
            .keys
            .iter()
            .map(|cap| (cap, lit(cap.scan)))
            .filter(|(_, lit)| *lit != Lit::default())
            .collect();
        for (cap, lit) in &active {
            let r = &cap.rect;
            let part = [
                r.left.floor() as i32,
                r.top.floor() as i32,
                r.right.ceil() as i32,
                r.bottom.ceil() as i32,
            ];
            canvas.put_part(if lit.down { &board.shade } else { &board.bare }, part);
        }
        canvas.draw(false, |target| {
            // SAFETY: drawing on a target that is being drawn on.
            unsafe {
                for (cap, lit) in &active {
                    let strength = if lit.down {
                        1.0
                    } else if lit.on {
                        0.82 + 0.18 * lit.fading
                    } else {
                        lit.fading
                    };
                    let small = if !board.moves {
                        0.0
                    } else if lit.down {
                        1.0
                    } else {
                        lit.fading
                    };
                    let shrink = 0.05 * small;
                    let down = board.scale * small;
                    let brush = target.CreateSolidColorBrush(&color(fill, strength), None)?;
                    let mut shape = cap.shape(board.unit, shrink);
                    shape.rect.top += down;
                    shape.rect.bottom += down;
                    target.FillRoundedRectangle(&shape, &brush);
                    let quiet = !lit.down && !lit.on;
                    if lit.on {
                        let r = &shape.rect;
                        let size = 0.07 * board.unit;
                        let off = 0.1 * board.unit + size;
                        let brush = target.CreateSolidColorBrush(&color(ink, 1.0), None)?;
                        target.FillEllipse(
                            &D2D1_ELLIPSE {
                                point: at(r.right - off, r.top + off),
                                radiusX: size,
                                radiusY: size,
                            },
                            &brush,
                        );
                    }
                    let by = 1.0 - shrink;
                    if quiet {
                        // The soft shadow is not worth the work for an eighth
                        // of a second.
                        self.legend(target, cap, board.unit, by, (board.scale, 0.6), BLACK)?;
                    }
                    let ink = if quiet { WHITE } else { ink };
                    self.legend(target, cap, board.unit, by, (down, 1.0), ink)?;
                }
                if let Some(mouse) = &board.mouse {
                    mouse.enter(target);
                    for (id, shape) in &mouse.parts {
                        if let Some(brush) = lit(*id).brush(target, fill)? {
                            target.FillGeometry(shape, &brush, None);
                        }
                    }
                    for (id, shape) in &mouse.ticks {
                        if let Some(brush) = lit(*id).brush(target, fill)? {
                            target.DrawGeometry(shape, &brush, 3.5, &self.round);
                        }
                    }
                    target.SetTransform(&Matrix3x2::identity());
                }
            }
            if let Some((x, y, size)) = board.dot.filter(|_| voice > 0) {
                self.voice(target, board, voice, (x, y), size)?;
            }
            Ok(())
        })
    }

    fn cap(
        &self,
        target: &ID2D1DCRenderTarget,
        cap: &Cap,
        unit: f32,
        scale: f32,
        glass: &Glass,
    ) -> Result<()> {
        let r = &cap.rect;
        // SAFETY: drawing on a target that is being drawn on.
        unsafe {
            let shape = cap.shape(unit, 0.0);
            if glass.outlined {
                let brush = target.CreateSolidColorBrush(&color(GLASS, glass.alpha * 0.5), None)?;
                target.FillRoundedRectangle(&shape, &brush);
                let rim = target.CreateSolidColorBrush(&color(WHITE, 1.0), None)?;
                target.DrawRoundedRectangle(&inside(&shape, 2.0 * scale), &rim, 2.0 * scale, None);
                return Ok(());
            }
            let brush = target.CreateSolidColorBrush(&color(GLASS, glass.alpha), None)?;
            target.FillRoundedRectangle(&shape, &brush);
            let high = r.bottom - r.top;
            let shades = |stops: &[(f32, f32)], from: f32, to: f32| {
                let stops: Vec<D2D1_GRADIENT_STOP> = stops
                    .iter()
                    .map(|(position, alpha)| D2D1_GRADIENT_STOP {
                        position: *position,
                        color: color(WHITE, *alpha),
                    })
                    .collect();
                let stops = target.CreateGradientStopCollection(
                    &stops,
                    D2D1_GAMMA_2_2,
                    D2D1_EXTEND_MODE_CLAMP,
                )?;
                target.CreateLinearGradientBrush(
                    &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                        startPoint: at(0.0, from),
                        endPoint: at(0.0, to),
                    },
                    None,
                    &stops,
                )
            };
            let light = shades(
                &[(0.0, 0.17), (0.55, 0.02), (1.0, 0.02)],
                r.top,
                r.top + high,
            )?;
            target.FillRoundedRectangle(&shape, &light);
            // The rim is brighter at the top, with a line of light below it.
            let corner = shape.radiusX;
            let rim = shades(&[(0.0, 0.46), (1.0, 0.26)], r.top, r.top + corner * 0.6)?;
            target.DrawRoundedRectangle(&inside(&shape, scale), &rim, scale, None);
            let shine = shades(
                &[(0.0, 0.14), (1.0, 0.0)],
                r.top + scale,
                r.top + 2.5 * scale,
            )?;
            let mut lower = inside(&shape, 3.0 * scale);
            lower.radiusX = (corner - 1.5 * scale).max(0.0);
            lower.radiusY = lower.radiusX;
            target.DrawRoundedRectangle(&lower, &shine, scale, None);
        }
        Ok(())
    }

    /// What is printed on a key, `by` smaller, and lower by `how.0` with the
    /// strength `how.1` (all of it for 0).
    fn legend(
        &self,
        target: &ID2D1DCRenderTarget,
        cap: &Cap,
        unit: f32,
        by: f32,
        how: (f32, f32),
        ink: Rgb,
    ) -> Result<()> {
        let (down, strength) = (how.0, if how.1 > 0.0 { how.1 } else { 1.0 });
        let r = &cap.rect;
        let size = unit * by * if cap.face.long() { 0.26 } else { 0.36 };
        // SAFETY: drawing on a target that is being drawn on.
        unsafe {
            let brush = target.CreateSolidColorBrush(&color(ink, strength), None)?;
            match &cap.face {
                Face::Text(text) => {
                    let format = self.format(
                        size,
                        DWRITE_FONT_WEIGHT_SEMI_BOLD,
                        DWRITE_TEXT_ALIGNMENT_CENTER,
                    )?;
                    let layout = self.text(text, &format, r.right - r.left, r.bottom - r.top)?;
                    target.DrawTextLayout(
                        at(r.left, r.top + down),
                        &layout,
                        &brush,
                        D2D1_DRAW_TEXT_OPTIONS_NONE,
                    );
                }
                Face::Icon(icon) => {
                    let shape = outline(
                        &self.factory,
                        match icon {
                            Icon::Windows => WINDOWS,
                            Icon::Menu => MENU,
                        },
                    )?;
                    let side = 1.1 * size;
                    let (x, y) = (
                        (r.left + r.right - side) / 2.0,
                        (r.top + r.bottom - side) / 2.0,
                    );
                    target.SetTransform(&placed(x, y + down, side / 16.0));
                    target.FillGeometry(&shape, &brush, None);
                    target.SetTransform(&Matrix3x2::identity());
                }
            }
        }
        Ok(())
    }

    /// The call, as Discord's tray icon shows it.
    fn voice(
        &self,
        target: &ID2D1DCRenderTarget,
        board: &Board,
        state: u8,
        middle: (f32, f32),
        size: f32,
    ) -> Result<()> {
        let (x, y) = middle;
        let (half, scale) = (size / 2.0, board.scale);
        let good = board.palette.good;
        let circle = |radius: f32| D2D1_ELLIPSE {
            point: at(x, y),
            radiusX: radius,
            radiusY: radius,
        };
        // SAFETY: drawing on a target that is being drawn on.
        unsafe {
            let solid = |rgb, alpha| target.CreateSolidColorBrush(&color(rgb, alpha), None);
            if state == 2 {
                // Light around it, which starts at its edge.
                let reach = half + 0.4 * board.unit;
                let start = half / reach;
                let stop = |position: f32, alpha| D2D1_GRADIENT_STOP {
                    position,
                    color: color(good, alpha),
                };
                let soft = start + (1.0 - start) * 0.5;
                let stops = target.CreateGradientStopCollection(
                    &[stop(start, 0.4), stop(soft, 0.12), stop(1.0, 0.0)],
                    D2D1_GAMMA_2_2,
                    D2D1_EXTEND_MODE_CLAMP,
                )?;
                let glow = target.CreateRadialGradientBrush(
                    &D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                        center: at(x, y),
                        gradientOriginOffset: at(0.0, 0.0),
                        radiusX: reach,
                        radiusY: reach,
                    },
                    None,
                    &stops,
                )?;
                target.DrawEllipse(&circle((half + reach) / 2.0), &glow, reach - half, None);
                target.DrawEllipse(
                    &circle(half + scale),
                    &solid(good, 0.45)?,
                    2.0 * scale,
                    None,
                );
            }
            target.FillEllipse(&circle(half), &solid(GLASS, board.glass.max(0.72))?);
            target.DrawEllipse(
                &circle(half - scale / 2.0),
                &solid(WHITE, 0.3)?,
                scale,
                None,
            );
            let disc = 0.29 * size;
            match state {
                1 => {
                    target.FillEllipse(&circle(disc), &solid(good, 0.35)?);
                    target.DrawEllipse(
                        &circle(disc - scale),
                        &solid(good, 0.6)?,
                        2.0 * scale,
                        None,
                    );
                }
                2 => target.FillEllipse(&circle(disc), &solid(good, 1.0)?),
                _ => {
                    let side = 0.56 * size;
                    let sign = outline(&self.factory, if state == 3 { MUTED } else { DEAF })?;
                    target.SetTransform(&placed(x - side / 2.0, y - side / 2.0, side / 24.0));
                    target.DrawGeometry(&sign, &solid(board.palette.bad, 1.0)?, 2.4, &self.round);
                    target.SetTransform(&Matrix3x2::identity());
                }
            }
        }
        Ok(())
    }
}

impl Lit {
    fn brush(
        self,
        target: &ID2D1DCRenderTarget,
        fill: Rgb,
    ) -> Result<Option<ID2D1SolidColorBrush>> {
        let strength = if self.down { 1.0 } else { self.fading };
        if strength <= 0.0 {
            return Ok(None);
        }
        // SAFETY: a plain call.
        unsafe { target.CreateSolidColorBrush(&color(fill, strength), None) }.map(Some)
    }
}

impl Glass {
    fn mouse(
        &self,
        target: &ID2D1DCRenderTarget,
    ) -> Result<(ID2D1SolidColorBrush, ID2D1SolidColorBrush)> {
        let (glass, rim) = if self.outlined {
            (self.alpha * 0.5, 1.0)
        } else {
            (self.alpha, 0.55)
        };
        // SAFETY: plain calls.
        unsafe {
            Ok((
                target.CreateSolidColorBrush(&color(GLASS, glass), None)?,
                target.CreateSolidColorBrush(&color(WHITE, rim), None)?,
            ))
        }
    }
}

impl Mice {
    /// From here on, one unit is one of the drawing.
    unsafe fn enter(&self, target: &ID2D1DCRenderTarget) {
        unsafe { target.SetTransform(&placed(self.left, self.top, self.size)) };
    }
}

impl Cap {
    fn shape(&self, unit: f32, shrink: f32) -> D2D1_ROUNDED_RECT {
        let r = &self.rect;
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        let (x, y) = (w * shrink / 2.0, h * shrink / 2.0);
        rounded(
            r.left + x,
            r.top + y,
            w - 2.0 * x,
            h - 2.0 * y,
            0.22 * unit * (1.0 - shrink),
        )
    }
}

fn placed(x: f32, y: f32, by: f32) -> Matrix3x2 {
    Matrix3x2 {
        M11: by,
        M12: 0.0,
        M21: 0.0,
        M22: by,
        M31: x,
        M32: y,
    }
}

fn rounded(x: f32, y: f32, w: f32, h: f32, radius: f32) -> D2D1_ROUNDED_RECT {
    D2D1_ROUNDED_RECT {
        rect: D2D_RECT_F {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        },
        radiusX: radius,
        radiusY: radius,
    }
}

/// The middle of a line `wide` pixels wide along the inner edge of a shape.
fn inside(shape: &D2D1_ROUNDED_RECT, wide: f32) -> D2D1_ROUNDED_RECT {
    let half = wide / 2.0;
    let r = &shape.rect;
    rounded(
        r.left + half,
        r.top + half,
        r.right - r.left - wide,
        r.bottom - r.top - wide,
        (shape.radiusX - half).max(0.0),
    )
}
