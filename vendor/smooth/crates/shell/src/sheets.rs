//! Utility: glass behind the windows of other programs, so they look and move like the panels of this one.
//!
//! Each of those windows has a window of ours right behind it, of the same size, that shows what is behind both of them,
//! blurred. The window itself is made to let a little of that through.
//!
//! That only while it rests. As soon as it moves, or Windows moves it for its own animations, it is a window like any
//! other, and the glass comes back softly afterwards: two windows of two programs never move as one. One that others
//! cover has no glass either, or Windows would have to paint all that are behind each other.
use crate::win;
use smooth_compose::gfx::Gfx;
use smooth_compose::pane::{Pane, Tone, Wall};
use smooth_core::config::GlassText;
use smooth_motion::Spring;
use smooth_platform::glassed::{self, Corners, Ear, Outline, Place, Which};
use smooth_platform::util::{hwnd, id};
use smooth_platform::wins;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::HWINEVENTHOOK;
use windows::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer, EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE, EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_SHOW, OBJID_WINDOW};

/// How far below its place a new window starts, in units of the interface.
const RISE: f32 = 46.0;

/// What the windows are to look like.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub which: Which,
    pub tint: f32,
    pub text: GlassText,
    /// What a window is taken for until it has been looked at.
    pub dark: bool,
    /// How long the glass takes to come back.
    pub soft: Duration,
    /// New windows come up with this, from below or, with the bar at the top, from above.
    pub spring: Option<Spring>,
    pub from_below: bool,
}

impl Look {
    /// How much of a window itself stays, 0–255. A menu is always the one that is read.
    fn cover(&self, h: isize, used: isize) -> u8 {
        let cover = glassed::cover(self.tint, self.text, h == used || glassed::is_menu(h));
        // Whoever wants more glass than anything else gets it everywhere.
        if self.text != GlassText::Glass && glassed::is_own_style(h) {
            glassed::cover_quiet(cover)
        } else {
            cover
        }
    }
    fn tone(&self, dark: Option<bool>, quiet: bool) -> Tone {
        let glow = match self.text {
            GlassText::Glass => 0.9,
            GlassText::Balanced => 0.2,
            GlassText::Clear => -0.4,
        };
        Tone { dark: dark.unwrap_or(self.dark), glow, quiet }
    }
}

/// Nobody has looked yet, or something was in the way; else 1 for dark and 2 for light.
const UNSEEN: u8 = 0;
/// Windows needs about a quarter of a second to open, minimise or maximise a window.
const QUIET: Duration = Duration::from_millis(300);

struct Sheet {
    /// The other program's window, and ours behind it.
    front: isize,
    back: isize,
    /// Where the glass was laid, and the outline of the window then.
    place: Option<Place>,
    outline: Option<Outline>,
    /// The window moves, or did a moment ago: when that was heard of last. It may be in the future, for one that is known
    /// to go on.
    moves: Option<Instant>,
    /// The glass is there and the window lets it through.
    shown: bool,
    cover: u8,
    /// The window becomes clearer since then.
    fades: Option<Instant>,
    pane: Pane,
    /// What the glass was made for.
    tone: Option<Tone>,
    /// What the window looks like, written by the thread that looks.
    seen: Arc<AtomicU8>,
    _ear: Ear,
}

impl Sheet {
    fn new(gfx: &Gfx, front: isize) -> windows::core::Result<Sheet> {
        let back = win::behind()?;
        let pane = Pane::new(gfx, hwnd(back)).inspect_err(|_| win::destroy(back))?;
        Ok(Sheet { front, back, place: None, outline: None, moves: None, shown: false, cover: 255, fades: None, pane, tone: None, seen: Default::default(), _ear: Ear::new(front, Some(heard)) })
    }
    /// Have a look at the window. Programs change their colours, so again whenever it is used.
    fn look_at(&self) {
        let (front, seen) = (self.front, self.seen.clone());
        smooth_platform::util::thread("tone", move || {
            // Once it has come up.
            std::thread::sleep(Duration::from_millis(700));
            if let Some(dark) = glassed::is_dark(front) {
                seen.store(if dark { 1 } else { 2 }, Relaxed);
            }
        });
    }
    /// Fit the glass to what has been seen.
    fn fit(&mut self, gfx: &Gfx, look: &Look, walls: &[Wall], anew: bool) {
        let dark = Some(self.seen.load(Relaxed)).filter(|s| *s != UNSEEN).map(|s| s == 1);
        let new = look.tone(dark, look.text != GlassText::Glass && glassed::is_own_style(self.front));
        let tone = Some(new);
        if (anew || tone != self.tone) && self.pane.style(gfx, new, walls).is_ok() {
            self.tone = tone;
            if let Some(p) = self.place {
                let _ = self.pane.place(p.x, p.y);
            }
        }
    }
    /// The window moves or changes. Until it rests, this is all that happens, however often it is reported.
    fn stir(&mut self) {
        let now = Instant::now();
        if self.moves.replace(self.moves.map_or(now, |m| m.max(now))).is_none() {
            unsafe { SetTimer(Some(hwnd(self.back)), REST, 60, Some(rested)) };
        }
        self.hide();
    }
    /// It rests, and nobody holds it.
    fn rests(&self) -> bool {
        self.moves.is_none_or(|m| Instant::now().saturating_duration_since(m) >= QUIET) && !glassed::held(self.front)
    }
    /// A window like any other.
    fn hide(&mut self) {
        if std::mem::take(&mut self.shown) {
            self.fades = None;
            glassed::fade(self.front, 255);
            win::visible(self.back, false);
        }
        self.place = None;
    }
    /// The window rests: lay the glass behind it. `above`: the windows in front of it.
    fn settle(&mut self, above: &[Place], look: &Look, used: isize) {
        self.outline = glassed::outline(self.front);
        // Shows a film, say: nothing may shine through then.
        let full = wins::fullscreen(self.front).is_some();
        let Some(p) = glassed::place(self.front).filter(|p| !full && !glassed::covered(p, above)) else { return self.hide() };
        let cover = look.cover(self.front, used);
        if self.shown && self.place == Some(p) && glassed::under(self.back, self.front) && glassed::thinned(self.front) {
            if cover != self.cover {
                self.cover = cover;
                if self.fades.is_none() {
                    glassed::fade(self.front, cover);
                }
            }
            return;
        }
        let menu = p.corners == Corners::Small;
        // A window that is too busy to answer gets its glass later. Whoever still puts it back may have taken the mark.
        glassed::claim(self.front);
        if !menu && !glassed::thinned(self.front) && !glassed::thin(self.front, 255, glassed::SHORT) {
            return self.hide();
        }
        win::lay_behind(self.back, self.front, p, true);
        let _ = self.pane.place(p.x, p.y);
        (self.place, self.cover) = (Some(p), cover);
        if menu {
            self.shown = true;
            glassed::thin_menu(self.front, cover);
        } else if !std::mem::replace(&mut self.shown, true) {
            let _ = self.pane.appear(look.soft);
            if look.soft.is_zero() {
                glassed::fade(self.front, cover);
            } else {
                self.fades = Some(Instant::now());
                unsafe { SetTimer(Some(hwnd(self.back)), FADE, 15, Some(faded)) };
            }
        }
    }
}
impl Drop for Sheet {
    fn drop(&mut self) {
        win::destroy(self.back);
    }
}

struct Sheets {
    gfx: Rc<Gfx>,
    look: Look,
    /// The wallpaper to use instead of what is behind the windows.
    walls: Vec<Wall>,
    all: Vec<Sheet>,
    /// Those that are not ours to change.
    refused: Vec<isize>,
    /// Frames of store apps that have come into view before.
    frames: Vec<isize>,
    /// The window that is used now.
    used: isize,
    /// Looks at the order of the windows soon.
    sorts: usize,
    _opens: Ear,
    _uses: Ear,
}

impl Sheets {
    /// Glass for one more window. `new`: it has just been opened.
    fn add(&mut self, h: isize, new: bool) {
        // One that is not to be seen can wait until it is.
        let Some(p) = glassed::place(h) else { return };
        if self.all.iter().any(|s| s.front == h) || self.refused.contains(&h) {
            return;
        }
        if !glassed::claim(h) {
            return self.refused.push(h);
        }
        // Without glass behind it, it would only be hard to read.
        let Ok(mut s) = Sheet::new(&self.gfx, h) else { return glassed::put_back_soon(vec![h]) };
        s.fit(&self.gfx, &self.look, &self.walls, true);
        // A menu stays where it is, and the pointer is on it already.
        if p.corners == Corners::Small {
            s.settle(&[], &self.look, self.used);
            return self.all.push(s);
        }
        s.look_at();
        s.stir();
        if let Some(spring) = self.look.spring.filter(|_| new && p.corners == Corners::Round) {
            let (far, time) = (if self.look.from_below { RISE } else { -RISE }, spring.settle(0.004));
            s.moves = Some(Instant::now() + Duration::from_secs_f32(time));
            glassed::rise(h, 255, far, time, move |t| spring.sample(1.0, 0.0, 0.0, t).0);
        }
        self.all.push(s);
    }
    /// Which windows lie before which has changed, or one of them rests again.
    fn settle(&mut self) {
        if self.all.is_empty() {
            return;
        }
        let order = glassed::on_top();
        let mut places: Vec<Place> = vec![];
        let mut above = std::collections::HashMap::new();
        for (h, p) in order {
            above.insert(h, places.len());
            places.push(p);
        }
        for x in self.all.iter_mut().filter(|x| x.moves.is_none()) {
            // Dialogs are not on the taskbar; they lie in front of their window.
            let n = above.get(&x.front).copied().unwrap_or(0);
            x.settle(&places[..n], &self.look, self.used);
        }
    }
    fn settle_soon(&mut self) {
        unsafe {
            if self.sorts != 0 {
                let _ = KillTimer(None, self.sorts);
            }
            self.sorts = SetTimer(None, 0, 120, Some(sorted));
        }
    }
}

thread_local! {
    static SHEETS: RefCell<Option<Sheets>> = const { RefCell::new(None) };
}

fn with(f: impl FnOnce(&mut Sheets)) {
    SHEETS.with(|s| {
        if let Ok(mut s) = s.try_borrow_mut() {
            if let Some(s) = s.as_mut() {
                f(s);
            }
        }
    });
}
fn told(obj: i32, child: i32, f: impl FnOnce(&mut Sheets)) {
    if obj == OBJID_WINDOW.0 && child == 0 {
        with(f);
    }
}

/// The timers of a sheet.
const REST: usize = 7;
const FADE: usize = 8;
/// Has the window come to rest?
unsafe extern "system" fn rested(back: HWND, _: u32, _: usize, _: u32) {
    with(|s| {
        let Some(x) = s.all.iter_mut().find(|x| x.back == id(back)) else { return };
        if x.rests() {
            unsafe {
                let _ = KillTimer(Some(back), REST);
            }
            x.moves = None;
            s.settle();
        }
    });
}
/// One step on the way to letting the glass through.
unsafe extern "system" fn faded(back: HWND, _: u32, _: usize, _: u32) {
    with(|s| {
        let time = s.look.soft.as_secs_f32().max(0.001);
        let Some(x) = s.all.iter_mut().find(|x| x.back == id(back)) else { return };
        let k = x.fades.map_or(1.0, |f| f.elapsed().as_secs_f32() / time);
        if x.shown {
            glassed::fade(x.front, clearer(x.cover, k));
        }
        if k >= 1.0 || !x.shown {
            x.fades = None;
            unsafe {
                let _ = KillTimer(Some(back), FADE);
            }
        }
    });
}
/// How solid a window is when `k` of the time has passed.
fn clearer(cover: u8, k: f32) -> u8 {
    let k = k.clamp(0.0, 1.0);
    (255.0 - (255.0 - cover as f32) * k * k * (3.0 - 2.0 * k)).round() as u8
}
unsafe extern "system" fn sorted(_: HWND, _: u32, timer: usize, _: u32) {
    unsafe {
        let _ = KillTimer(None, timer);
    }
    with(|s| {
        s.sorts = 0;
        s.settle();
    });
}

/// Something happened to a window that has glass.
unsafe extern "system" fn heard(_: HWINEVENTHOOK, event: u32, h: HWND, obj: i32, child: i32, _: u32, _: u32) {
    told(obj, child, |s| {
        let menu = |x: &Sheet| x.place.is_some_and(|p| p.corners == Corners::Small);
        let Some(x) = s.all.iter_mut().find(|x| x.front == id(h)) else { return };
        match event {
            EVENT_OBJECT_DESTROY | EVENT_OBJECT_HIDE => {
                x.hide();
                s.settle_soon();
            }
            // Already known, so nothing more to do for each step of the mouse.
            _ if x.moves.is_some() => x.stir(),
            _ if menu(x) => x.settle(&[], &s.look, s.used),
            // The same place: it may only lie before others now.
            EVENT_OBJECT_LOCATIONCHANGE if x.outline.is_some() && glassed::outline(x.front) == x.outline => s.settle_soon(),
            _ => x.stir(),
        }
    });
}
/// A window came into view, anywhere.
unsafe extern "system" fn opened(_: HWINEVENTHOOK, event: u32, h: HWND, obj: i32, child: i32, _: u32, _: u32) {
    if obj == OBJID_WINDOW.0 && child == 0 && !h.is_invalid() {
        told(obj, child, |s| {
            if s.look.which.has(id(h)) {
                // Windows uses the window of a menu again for the next one.
                if glassed::is_menu(id(h)) && s.all.iter().any(|x| x.front == id(h)) {
                    glassed::thin_menu(id(h), s.look.cover(id(h), s.used));
                }
                // On the way to another desktop its windows come into view as well, but nobody has opened them.
                let frame = glassed::is_frame(id(h));
                let new = if frame { !s.frames.contains(&id(h)) } else { event == EVENT_OBJECT_SHOW };
                if frame && new {
                    s.frames.push(id(h));
                }
                s.add(id(h), new)
            }
        });
    }
}

/// Another window is used now: that one gets clearer, the one before gets its glass back.
unsafe extern "system" fn used(_: HWINEVENTHOOK, _: u32, h: HWND, obj: i32, child: i32, _: u32, _: u32) {
    told(obj, child, |s| {
        let before = std::mem::replace(&mut s.used, id(h));
        // Its glass, and that of the one before, is looked at once Windows has put them in order.
        if before != s.used {
            s.settle_soon();
        }
        if let Some(x) = s.all.iter().find(|x| x.front == s.used) {
            x.look_at();
        }
    });
}

/// Look at all windows. `None` as look: no glass. Returns when to do it again, while there is any or may be soon.
/// `walls`: the wallpaper of each screen, to be used instead of what is behind the windows; empty for that. It is only
/// looked at with `restyle`.
pub fn sync(gfx: &Rc<Gfx>, look: Option<Look>, walls: impl FnOnce() -> Vec<Wall>, restyle: bool) -> Option<Duration> {
    let Some(look) = look else {
        clear();
        return None;
    };
    SHEETS.with_borrow_mut(|s| {
        let s = s.get_or_insert_with(|| Sheets {
            gfx: gfx.clone(),
            look: look.clone(),
            walls: vec![],
            all: vec![],
            refused: vec![],
            frames: vec![],
            used: wins::foreground(),
            sorts: 0,
            _opens: Ear::opens(Some(opened)),
            _uses: Ear::uses(Some(used)),
        });
        let first = s.all.is_empty() && s.walls.is_empty();
        let restyle = restyle || s.look != look;
        if restyle || first {
            // Pictures that are still right stay: they are made one pixel after the other, and a slider asks for this 40 times a second.
            let mut new = walls();
            for w in &mut new {
                if let Some(i) = s.walls.iter().position(|old| old.same(w)) {
                    *w = s.walls.swap_remove(i);
                }
            }
            s.walls = new;
        }
        s.look = look.clone();
        let open = look.which.windows();
        s.refused.retain(|h| !restyle && glassed::exists(*h));
        s.frames.retain(|h| glassed::exists(*h));
        let mut gone = vec![];
        s.all.retain(|x| {
            let stays = open.contains(&x.front) || !restyle && glassed::exists(x.front);
            if !stays {
                gone.push(x.front);
            }
            stays
        });
        glassed::put_back_soon(gone);
        for h in open {
            s.add(h, false);
        }
        for x in s.all.iter_mut() {
            x.fit(gfx, &look, &s.walls, restyle);
        }
        s.settle();
        // When to look again for what nobody told of.
        if look.which.waits() {
            Some(Duration::from_millis(1500))
        } else {
            (!s.all.is_empty()).then_some(Duration::from_secs(4))
        }
    })
}
/// Take the glass away and leave everything as it was.
pub fn clear() {
    if let Some(s) = SHEETS.take() {
        glassed::put_back_soon(s.all.into_iter().map(|s| s.front).collect());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_gets_clearer_step_by_step_and_never_too_much() {
        let steps: Vec<u8> = (0..=20).map(|k| clearer(235, k as f32 / 20.0)).collect();
        assert_eq!((steps[0], steps[20], clearer(235, 9.0)), (255, 235, 235));
        assert!(steps.windows(2).all(|w| w[1] <= w[0] && w[0] - w[1] <= 2), "too little to be seen: {steps:?}");
    }
}
