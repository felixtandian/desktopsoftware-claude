//! The desktop picture: which it is, what it looks like, and changing it.
use crate::image::{self, Pixels};
use crate::util::{take, thread};
use crate::Post;
use windows::core::*;
use windows::Win32::Foundation::{RECT, WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
use windows::Win32::UI::Shell::*;

fn desktop() -> Result<IDesktopWallpaper> {
    unsafe { CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL) }
}

/// The screen at a point of the desktop, by the name this interface has for it.
fn monitor(d: &IDesktopWallpaper, x: i32, y: i32) -> Option<HSTRING> {
    unsafe {
        let all: Vec<HSTRING> = (0..d.GetMonitorDevicePathCount().ok()?).filter_map(|i| Some(HSTRING::from(take(d.GetMonitorDevicePathAt(i).ok()?)))).collect();
        let rects: Vec<RECT> = all.iter().map(|m| d.GetMonitorRECT(m).unwrap_or_default()).collect();
        rects.iter().position(|r| holds(r, x, y)).map(|i| all[i].clone())
    }
}
fn holds(r: &RECT, x: i32, y: i32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

/// The picture shown at a point of the desktop, or a plain colour if there is none.
pub enum Picture {
    File(String),
    Colour(u8, u8, u8),
}
pub fn current(x: i32, y: i32) -> Picture {
    let read = || -> Result<Picture> {
        unsafe {
            let d = desktop()?;
            let mut path = monitor(&d, x, y).and_then(|m| d.GetWallpaper(&m).ok()).map(take).unwrap_or_default();
            if path.is_empty() {
                path = d.GetWallpaper(PCWSTR::null()).map(take).unwrap_or_default();
            }
            if !path.is_empty() && std::path::Path::new(&path).is_file() {
                return Ok(Picture::File(path));
            }
            // Live wallpapers leave a copy of a frame here, and so does Windows itself.
            if let Some(a) = std::env::var_os("APPDATA") {
                let p = std::path::Path::new(&a).join(r"Microsoft\Windows\Themes\TranscodedWallpaper");
                if !path.is_empty() && p.is_file() {
                    return Ok(Picture::File(p.to_string_lossy().into_owned()));
                }
            }
            let c = d.GetBackgroundColor()?.0;
            Ok(Picture::Colour(c as u8, (c >> 8) as u8, (c >> 16) as u8))
        }
    };
    read().unwrap_or(Picture::Colour(20, 22, 30))
}

/// Utility: how Windows puts the picture on the screen, and what is around it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fit {
    Fill,
    Whole,
    Stretch,
    /// Its own size, in the middle: how many pixels of the screen are one of the small copy.
    Center(f32),
    /// One picture over all screens: which part of it is this one, as shares of the whole.
    Span {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
    },
}
/// How the picture lies on the screen `x, y, w, h`, of which a copy `small` pixels wide is wanted, and the colour around it.
pub fn fit(screen: (i32, i32, i32, i32), small: u32) -> (Fit, [u8; 3]) {
    let (x, y, w, h) = screen;
    let read = || -> Result<(Fit, [u8; 3])> {
        unsafe {
            let d = desktop()?;
            let c = d.GetBackgroundColor()?.0;
            let fit = match d.GetPosition()? {
                DWPOS_CENTER | DWPOS_TILE => Fit::Center(w as f32 / small.max(1) as f32),
                DWPOS_STRETCH => Fit::Stretch,
                DWPOS_FIT => Fit::Whole,
                DWPOS_SPAN => {
                    let all = crate::util::monitors();
                    let (l, t) = (all.iter().map(|m| m.x).min().unwrap_or(x), all.iter().map(|m| m.y).min().unwrap_or(y));
                    let (r, b) = (all.iter().map(|m| m.x + m.w).max().unwrap_or(x + w), all.iter().map(|m| m.y + m.h).max().unwrap_or(y + h));
                    let (aw, ah) = ((r - l).max(1) as f32, (b - t).max(1) as f32);
                    Fit::Span { x: (x - l) as f32 / aw, y: (y - t) as f32 / ah, w: w as f32 / aw, h: h as f32 / ah }
                }
                _ => Fit::Fill,
            };
            Ok((fit, [c as u8, (c >> 8) as u8, (c >> 16) as u8]))
        }
    };
    read().unwrap_or((Fit::Fill, [0; 3]))
}
/// Where the picture of `iw`×`ih` lies on a copy of `w`×`h`: `left, top, width, height`.
fn lies(fit: Fit, (iw, ih): (f32, f32), (w, h): (f32, f32)) -> (f32, f32, f32, f32) {
    let sized = |k: f32, w: f32, h: f32| ((w - iw * k) / 2.0, (h - ih * k) / 2.0, iw * k, ih * k);
    match fit {
        Fit::Fill => sized((w / iw).max(h / ih), w, h),
        Fit::Whole => sized((w / iw).min(h / ih), w, h),
        Fit::Stretch => (0.0, 0.0, w, h),
        Fit::Center(k) => sized(1.0 / k.max(0.01), w, h),
        Fit::Span { x, y, w: pw, h: ph } => {
            let (aw, ah) = (w / pw, h / ph);
            let (l, t, rw, rh) = sized((aw / iw).max(ah / ih), aw, ah);
            (l - x * aw, t - y * ah, rw, rh)
        }
    }
}
/// Utility: the name Windows has for the screen at that point.
pub(crate) fn name_at(x: i32, y: i32) -> Option<String> {
    monitor(&desktop().ok()?, x, y).map(|m| m.to_string_lossy())
}
/// Utility: what is to be seen on `screen` behind the icons at `w`×`h`: a wallpaper that moves, or else that of Windows.
pub fn seen(live: &mut crate::livewall::Live, screen: (i32, i32, i32, i32), w: u32, h: u32) -> Pixels {
    match live.on(screen) {
        // First smaller by whole pixels, so that no stars and thin lines are left out.
        Some(p) => crop(&p.shrink((p.w / (p.w / w.max(1)).max(1)).max(1), (p.h / (p.h / h.max(1)).max(1)).max(1)), w, h),
        None => shown(&current(screen.0 + screen.2 / 2, screen.1 + screen.3 / 2), screen, w, h),
    }
}
/// The desktop at `w`×`h`, as Windows shows it on `screen`.
pub fn shown(p: &Picture, screen: (i32, i32, i32, i32), w: u32, h: u32) -> Pixels {
    let (how, [r, g, b]) = fit(screen, w);
    let Picture::File(f) = p else { return pixels(p, w, h) };
    if how == Fit::Fill {
        return pixels(p, w, h);
    }
    // The size of a picture in the middle counts, so that one is read whole.
    let most = if matches!(how, Fit::Center(_)) { 1 << 14 } else { w.max(h) * 4 };
    match image::load(f, most) {
        Ok(i) => lay(&i, how, [b, g, r, 255], w, h),
        Err(_) => pixels(p, w, h),
    }
}
fn lay(i: &Pixels, how: Fit, around: [u8; 4], w: u32, h: u32) -> Pixels {
    let (l, t, rw, rh) = lies(how, (i.w as f32, i.h as f32), (w as f32, h as f32));
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let (u, v) = ((x as f32 + 0.5 - l) / rw, (y as f32 + 0.5 - t) / rh);
            if (0.0..1.0).contains(&u) && (0.0..1.0).contains(&v) {
                let at = ((((v * i.h as f32) as u32).min(i.h - 1) * i.w + ((u * i.w as f32) as u32).min(i.w - 1)) * 4) as usize;
                out.extend_from_slice(&i.bgra[at..at + 4]);
            } else {
                out.extend_from_slice(&around);
            }
        }
    }
    Pixels { w, h, bgra: out }
}

/// The desktop at `w`×`h`, cropped the way Windows fills the screen.
pub fn pixels(p: &Picture, w: u32, h: u32) -> Pixels {
    let plain = |r: u8, g: u8, b: u8| Pixels { w, h, bgra: [b, g, r, 255].repeat((w * h) as usize) };
    match p {
        Picture::Colour(r, g, b) => plain(*r, *g, *b),
        Picture::File(f) => match image::load(f, w.max(h) * 2) {
            Ok(i) => crop(&i, w, h),
            Err(_) => plain(20, 22, 30),
        },
    }
}
fn crop(i: &Pixels, w: u32, h: u32) -> Pixels {
    let k = (w as f32 / i.w as f32).max(h as f32 / i.h as f32);
    let (sw, sh) = ((w as f32 / k) as u32, (h as f32 / k) as u32);
    let (x, y) = ((i.w - sw.min(i.w)) / 2, (i.h - sh.min(i.h)) / 2);
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for r in 0..h {
        let sy = (y + (r as f32 / k) as u32).min(i.h - 1);
        for c in 0..w {
            let sx = (x + (c as f32 / k) as u32).min(i.w - 1);
            let at = ((sy * i.w + sx) * 4) as usize;
            out.extend_from_slice(&i.bgra[at..at + 4]);
        }
    }
    Pixels { w, h, bgra: out }
}

/// Utility: what the looks at a wallpaper that moves lead to.
#[derive(Default)]
struct Looks {
    /// The windows it is in.
    who: Vec<isize>,
    /// What was to be seen the last time.
    was: Option<Vec<u8>>,
    n: u32,
}
impl Looks {
    /// Every so many looks its picture is compared, too, which takes some milliseconds.
    const COMPARE: u32 = 6;
    /// Has it come, gone or changed? `glance` gives what is to be seen, and `None` while nobody can see it.
    fn next(&mut self, who: Vec<isize>, glance: impl FnOnce() -> Option<Vec<u8>>) -> bool {
        if who != self.who {
            // It has just come, and may still be loading; the next look but one compares.
            *self = Looks { who, was: None, n: Self::COMPARE - 2 };
            return true;
        }
        self.n += 1;
        if self.who.is_empty() || self.n < Self::COMPARE {
            return false;
        }
        self.n = 0;
        let Some(is) = glance() else { return false };
        let new = self.was.as_ref().is_none_or(|w| crate::livewall::another(w, &is));
        if new {
            self.was = Some(is);
        }
        new
    }
}

/// Reports possible wallpaper changes. Slideshow changes are not broadcast reliably, but Windows writes
/// them to this registry key. Utility: a wallpaper that moves says nothing at all, so that is looked at now and then, only
/// while somebody uses the computer.
pub fn watch(post: Post<()>) {
    thread("desktop", move || unsafe {
        let mut k = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, w!(r"Control Panel\Desktop"), None, KEY_NOTIFY, &mut k).is_err() {
            return;
        }
        let Ok(e) = CreateEventW(None, false, false, None) else { return };
        let arm = || RegNotifyChangeKeyValue(k, false, REG_NOTIFY_CHANGE_LAST_SET, Some(e), true).is_ok();
        if !arm() {
            return;
        }
        const LOOK: u32 = 5_000;
        let mut looks = Looks { who: crate::livewall::who(), ..Default::default() };
        loop {
            let told = WaitForSingleObject(e, LOOK);
            if told == WAIT_TIMEOUT {
                if crate::util::idle_seconds() > 60 {
                    continue;
                }
                let covered = || crate::wins::fullscreen(crate::wins::foreground()).is_some();
                if looks.next(crate::livewall::who(), || (!covered()).then(|| crate::livewall::glance().unwrap_or_default())) {
                    post(());
                }
                continue;
            }
            if told != WAIT_OBJECT_0 {
                return;
            }
            // One change is written in several steps, so wait for it to settle.
            loop {
                if !arm() {
                    return;
                }
                if WaitForSingleObject(e, 500) != WAIT_OBJECT_0 {
                    break;
                }
            }
            post(());
        }
    });
}

/// Change the picture of the screen at that point only.
pub fn set(path: &str, x: i32, y: i32) -> bool {
    let change = |d: IDesktopWallpaper| match monitor(&d, x, y) {
        Some(m) => unsafe { d.SetWallpaper(&m, &HSTRING::from(path)) },
        None => unsafe { d.SetWallpaper(PCWSTR::null(), &HSTRING::from(path)) },
    };
    desktop().and_then(change).is_ok()
}

/// Pictures to choose from: next to the current one, in Pictures\Wallpapers, and the ones that come with Windows.
pub fn choices(max: usize) -> Vec<String> {
    let mut dirs = vec![];
    if let Picture::File(f) = current(0, 0) {
        dirs.extend(std::path::Path::new(&f).parent().filter(|p| !p.ends_with("Themes")).map(|p| p.to_path_buf()));
    }
    if let Some(h) = std::env::var_os("USERPROFILE") {
        dirs.push(std::path::Path::new(&h).join(r"Pictures\Wallpapers"));
    }
    if let Some(w) = std::env::var_os("WINDIR") {
        let web = std::path::Path::new(&w).join(r"Web\Wallpaper");
        dirs.extend(std::fs::read_dir(web).into_iter().flatten().flatten().map(|d| d.path()));
    }
    let mut out: Vec<String> = vec![];
    for d in dirs {
        let mut v: Vec<_> = std::fs::read_dir(d)
            .into_iter()
            .flatten()
            .flatten()
            .map(|f| f.path())
            .filter(|p| p.extension().is_some_and(|e| ["jpg", "jpeg", "png", "bmp", "webp", "jxl"].contains(&e.to_string_lossy().to_lowercase().as_str())))
            .map(|p| p.to_string_lossy().into_owned())
            .collect();
        v.sort();
        for p in v {
            if !out.contains(&p) {
                out.push(p);
            }
        }
    }
    out.truncate(max);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wallpaper_that_moves_is_seen_to_come_change_and_go() {
        let mut l = Looks::default();
        let never = || -> Option<Vec<u8>> { panic!("there is nothing to look at") };
        assert!((0..20).all(|_| !l.next(vec![], never)), "without one nothing is looked at");
        assert!(l.next(vec![7], never), "it has come");
        assert!(!l.next(vec![7], never));
        assert!(l.next(vec![7], || Some(vec![0; 84])), "it may have been loading");
        let mut six = |v: u8| (0..6).filter(|_| l.next(vec![7], || Some(vec![v; 84]))).count();
        assert_eq!([six(2), six(90), six(91)], [0, 1, 0], "only another picture counts");
        assert!((0..12).all(|_| !l.next(vec![7], || None)), "a game lies over it");
        assert!(l.next(vec![], never), "it has gone, and the picture of Windows is there again");
        assert!(!l.next(vec![], never));
    }
    #[test]
    fn the_picture_lies_where_windows_puts_it() {
        let square = (100.0, 100.0);
        assert_eq!(lies(Fit::Fill, square, (200.0, 100.0)), (0.0, -50.0, 200.0, 200.0));
        assert_eq!(lies(Fit::Whole, square, (200.0, 100.0)), (50.0, 0.0, 100.0, 100.0));
        assert_eq!(lies(Fit::Stretch, square, (200.0, 100.0)), (0.0, 0.0, 200.0, 100.0));
        // A copy at a quarter of the size.
        assert_eq!(lies(Fit::Center(4.0), square, (200.0, 100.0)), (87.5, 37.5, 25.0, 25.0));
        // The right one of two screens shows the right half.
        assert_eq!(lies(Fit::Span { x: 0.5, y: 0.0, w: 0.5, h: 1.0 }, (400.0, 100.0), (200.0, 100.0)), (-200.0, 0.0, 400.0, 100.0));
    }
    #[test]
    fn around_a_smaller_picture_is_the_colour_of_the_desktop() {
        let red = Pixels { w: 2, h: 2, bgra: [0, 0, 255, 255].repeat(4) };
        let p = lay(&red, Fit::Whole, [255, 0, 0, 255], 4, 2);
        assert_eq!(p.bgra, [[255, 0, 0, 255], [0, 0, 255, 255], [0, 0, 255, 255], [255, 0, 0, 255]].concat().repeat(2));
    }
    #[test]
    fn a_point_belongs_to_one_screen() {
        // A main screen above two others, as Windows numbers the desktop.
        let screens = [(0, 0, 2560, 1440), (-640, 1440, 1280, 2520), (1280, 1440, 3200, 2520)].map(|(left, top, right, bottom)| RECT { left, top, right, bottom });
        let at = |x, y| screens.iter().enumerate().filter(|(_, r)| holds(r, x, y)).map(|(n, _)| n).collect::<Vec<_>>();
        assert_eq!([at(1280, 720), at(320, 1980), at(2240, 1980)], [[0], [1], [2]]);
        assert_eq!((at(1279, 1440), at(1280, 1440)), (vec![1], vec![2]), "the edge between two screens");
        assert!(at(-700, 0).is_empty());
    }
}
