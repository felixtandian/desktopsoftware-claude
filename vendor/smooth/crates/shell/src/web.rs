//! Utility: browsers. The search button's small window, private windows, and the voice chat's two buttons, which also
//! only start or bring forward a program.
use crate::app::{App, Tick};
use crate::state::*;
use crate::views::topic;
use smooth_core::config::{Edge, Island, WebSize};
use smooth_core::placement::{self, Spot};
use smooth_core::store;
use smooth_platform::browsers::{self, Browser, Kind};
use smooth_platform::{smallwin, util, wins};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// By browser: the last window of the ordinary kind that was seen of it, `None` when a small one was opened before any
/// was seen. Kept in `browser-windows.json`.
pub type Homes = Arc<Mutex<BTreeMap<String, Option<Spot>>>>;

/// A browser that has been started and whose window has not come yet.
pub struct Pending {
    id: &'static str,
    /// The windows that were open then.
    known: Vec<isize>,
    /// Where it is to be seen: x, y, width, height on the desktop.
    seen: (i32, i32, i32, i32),
    /// From how far below it comes, and how.
    spring: Option<(f32, smooth_motion::Spring)>,
}

/// How long a browser may take to show its window.
const PATIENCE: u64 = 20_000;
/// How far below its place the window starts, in units of the interface.
const RISE: f32 = 46.0;
const GAP: f32 = 10.0;

/// The browser an app of the bar or of Start is, and the path of its program.
pub fn browser_of(st: &State, id: &str) -> Option<(&'static Kind, String)> {
    // A web page installed as an app runs in the browser, but it is not the browser.
    if id.starts_with("steam:") || id.contains("_crx_") || id.contains('!') && !id.starts_with("Mozilla.") {
        return None;
    }
    let from_app = st.app(id).map(|a| a.target.clone());
    let from_id = id.contains(":\\").then(|| id.to_string());
    let from_pin = st.shortcuts.iter().find(|s| s.id == id).map(|s| s.program.clone());
    let from_window = st.wins.iter().find(|w| st.owner.get(&w.hwnd).is_some_and(|o| o == id)).map(|w| w.exe.clone());
    [from_app, from_id, from_pin, from_window].into_iter().flatten().find_map(|p| Some((browsers::kind_of(&p)?, p)))
}
/// What the browser itself calls it.
pub fn private_label(f: browsers::Family) -> &'static str {
    use smooth_core::i18n::tr;
    match f {
        browsers::Family::Edge => tr("New InPrivate window"),
        browsers::Family::Chrome => tr("New Incognito window"),
        _ => tr("New private window"),
    }
}

/// The browser the search button uses: the chosen one, else the one of Windows, else the first.
pub fn chosen(st: &State) -> Option<&Browser> {
    let by_id = st.browsers.iter().find(|b| b.kind.id == st.cfg.search.browser);
    by_id.or_else(|| st.browsers.iter().find(|b| b.default)).or(st.browsers.first())
}

/// A place the small window can be, and the pixels in a unit there.
type Shape = ((i32, i32, i32, i32), f32);

fn small(shapes: &[Shape], r: (i32, i32, i32, i32)) -> bool {
    shapes.iter().any(|(s, k)| placement::like(*s, r, *k))
}

/// Where the small window goes: `work` is the room for windows (left, top, right, bottom), `bar` the strip of the bar,
/// `x` the middle of the button. All in pixels; `k`: pixels for a unit of the interface.
pub fn place(work: (i32, i32, i32, i32), bar: (i32, i32, i32, i32), bottom: bool, x: i32, size: WebSize, k: f32) -> (i32, i32, i32, i32) {
    let gap = (GAP * k).round() as i32;
    let (l, mut t, r, mut b) = work;
    // Also where the bar keeps no space free.
    if bottom {
        b = b.min(bar.1);
    } else {
        t = t.max(bar.3);
    }
    let (room_w, room_h) = ((r - l).max(1), (b - t).max(1));
    let (w, h) = match size {
        WebSize::Small => (520.0, 460.0),
        WebSize::Medium => (660.0, 580.0),
        WebSize::Large => (900.0, 720.0),
        WebSize::Full => return (l, t, room_w, room_h),
    };
    let (w, h) = (((w * k) as i32).min(room_w - 2 * gap).max(1), ((h * k) as i32).min(room_h - 2 * gap).max(1));
    let left = (x - w / 2).clamp(l + gap, (r - w - gap).max(l + gap));
    let top = if bottom { b - h - gap } else { t + gap };
    (left, top, w, h)
}

impl App {
    /// Look up the browsers. A dozen keys of the registry, quick enough to do when somebody asks.
    pub fn load_browsers(&mut self) {
        self.st.browsers = browsers::installed();
        self.dirty |= topic::VIEW;
    }

    /// The small window that is still open.
    fn small_window(&self) -> Option<&wins::Win> {
        let (h, id) = self.web_window?;
        self.st.wins.iter().find(|w| w.hwnd == h && browsers::kind_of(&w.exe).is_some_and(|k| k.id == id))
    }

    /// The browser that was chosen for the search button, if it is still here.
    fn configured(&self) -> Option<Browser> {
        self.st.browsers.iter().find(|b| b.kind.id == self.st.cfg.search.browser).cloned()
    }

    /// Bring the small window forward, or put it away if it is in front. `false`: there is none.
    fn toggle_small(&mut self) -> bool {
        let Some(b) = self.configured() else { return false };
        let found = self.small_window().filter(|w| w.exe.eq_ignore_ascii_case(&b.exe) || browsers::kind_of(&w.exe).is_some_and(|k| k.id == b.kind.id)).map(|w| (w.hwnd, w.minimized));
        let Some((h, minimized)) = found else { return false };
        self.turn_away();
        if self.st.active == h && !minimized {
            wins::minimize(h);
        } else {
            wins::activate(h);
        }
        true
    }

    /// A click on the search button: the small window if there is one, else the panel.
    pub fn web_click(&mut self, monitor: isize) {
        self.load_browsers();
        if self.toggle_small() {
            return;
        }
        let panel = What::Widget(Island::Find);
        if self.panel() == Some(&panel) {
            self.close(true)
        } else {
            self.open(panel, Some(monitor), None)
        }
    }

    /// The browser itself is wanted: a middle click on the button, or the button in the panel.
    pub fn web_window_wanted(&mut self, monitor: isize) {
        self.load_browsers();
        let Some(b) = self.configured() else { return self.web_ask(Some(String::new()), monitor) };
        // From the panel it only ever comes forward. Not another one while the first is still on its way.
        let toggled = self.panel() != Some(&What::Widget(Island::Find)) && self.toggle_small();
        if !toggled && !self.web_pending.as_ref().is_some_and(|p| p.id == b.kind.id) {
            self.web_open(&b, None, monitor);
        }
    }

    /// A page from the results of the panel.
    pub fn web_page(&mut self, url: String, monitor: isize) {
        self.load_browsers();
        match self.configured() {
            Some(b) => self.web_open(&b, Some(url), monitor),
            None => self.web_ask(Some(url), monitor),
        }
    }

    /// Show the browsers in the panel. `then`: the page to open with the one that is picked (empty: its own start
    /// page); `None`: only to change the choice.
    pub fn web_ask(&mut self, then: Option<String>, monitor: isize) {
        let panel = What::Widget(Island::Find);
        if self.panel() != Some(&panel) {
            self.open(panel, Some(monitor), None);
        }
        self.st.web_ask = Some(then);
        self.st.drafts.insert(Field::Search, Default::default());
        self.st.results.clear();
        self.dirty |= topic::VIEW | topic::SEARCH | topic::EDIT;
    }

    /// A browser was picked in the panel.
    pub fn web_picked(&mut self, id: &'static str, monitor: isize) {
        let then = self.st.web_ask.take();
        self.set(|c| c.search.browser = id.into());
        self.dirty |= topic::VIEW;
        if let (Some(Some(url)), Some(b)) = (then, self.configured()) {
            self.web_open(&b, Some(url).filter(|u| !u.is_empty()), monitor);
        }
    }

    /// Open the small window, or show a page in the one that is open.
    pub fn web_open(&mut self, b: &Browser, url: Option<String>, monitor: isize) {
        let open = self.small_window().filter(|w| browsers::kind_of(&w.exe).is_some_and(|k| k.id == b.kind.id)).map(|w| w.hwnd);
        let exe = b.exe.clone();
        self.expect();
        self.turn_away();
        if let Some(h) = open {
            wins::activate(h);
            let Some(url) = url else { return };
            let args = browsers::tab_args(&url);
            util::thread("browser", move || {
                // A page goes to the window that was used last, once this one has come forward.
                std::thread::sleep(Duration::from_millis(250));
                util::run(&exe, &args, false);
            });
            return;
        }
        let args = browsers::window_args(b.kind.family, url.as_deref());
        if let Some(screen) = self.screen(monitor) {
            if let Some((work, k)) = smallwin::screen(monitor) {
                let bottom = self.st.cfg.bar.edge == Edge::Bottom;
                let button = screen.island(Island::Find).map(|r| screen.m.x + (r.cx() * screen.scale) as i32);
                let x = button.unwrap_or(screen.m.x + screen.m.w / 2);
                let seen = place(work, screen.area(&self.st), bottom, x, self.st.cfg.search.window, k);
                let spring = self.motion.panel().map(|s| (if bottom { RISE * k } else { -RISE * k }, s));
                let known = self.st.wins.iter().map(|w| w.hwnd).collect();
                self.web_pending = Some(Pending { id: b.kind.id, known, seen, spring });
                self.later(Tick::Web, PATIENCE);
            }
        }
        // What the browser would open next, noted before the small window takes its place.
        let (id, homes, now) = (b.kind.id, self.web_homes.clone(), self.home_among_windows(b.kind.id, None));
        util::thread("browser", move || {
            let mut all = homes.lock().unwrap_or_else(PoisonError::into_inner);
            let kept = all.entry(id.into()).or_default();
            *kept = now.or(*kept);
            let _ = store::save(&crate::app::file("browser-windows.json"), &*all);
            drop(all);
            util::run(&exe, &args, false);
        });
    }

    /// The list of windows has changed.
    pub fn web_arrived(&mut self) {
        self.web_small_arrived();
        self.web_mend();
        self.st.web_small = self.small_window().is_some();
    }

    /// Is the one that was started among them?
    fn web_small_arrived(&mut self) {
        let Some(p) = &self.web_pending else { return };
        let new = self.st.wins.iter().find(|w| !w.minimized && !p.known.contains(&w.hwnd) && browsers::kind_of(&w.exe).is_some_and(|k| k.id == p.id));
        let Some(h) = new.map(|w| w.hwnd) else { return };
        let Some(p) = self.web_pending.take() else { return };
        self.cancel(Tick::Web);
        self.web_window = Some((h, p.id));
        let spring = p.spring.map(|(far, s)| (far, s.settle(0.004), Box::new(move |t| s.sample(1.0, 0.0, 0.0, t).0) as _));
        smallwin::show_at(h, p.seen, spring);
    }

    /// A new window of the browser that has come with the shape of the small one is given the shape of an ordinary one.
    /// Only looked at when a window is new, so it costs nothing otherwise.
    fn web_mend(&mut self) {
        let now = self.st.wins.iter().map(|w| w.hwnd).collect();
        // What was there when the program started is nobody's business.
        let Some(known) = self.web_known.replace(now) else { return };
        let new: Vec<_> = self
            .st
            .wins
            .iter()
            .filter(|w| !w.minimized && !known.contains(&w.hwnd) && self.web_window.is_none_or(|s| s.0 != w.hwnd))
            .filter_map(|w| Some((w.hwnd, browsers::kind_of(&w.exe)?.id)))
            .collect();
        for (h, id) in new {
            let kept = self.web_homes.lock().unwrap_or_else(PoisonError::into_inner).get(id).copied();
            // Only the browser of the button, and those it has used before.
            if kept.is_none() && id != self.st.cfg.search.browser || self.web_pending.as_ref().is_some_and(|p| p.id == id) {
                continue;
            }
            let (Some(spot), Some(seen)) = (smallwin::spot(h), smallwin::frame(h)) else { continue };
            if spot.max || !small(&self.small_shapes(), seen) {
                continue;
            }
            // Nothing is known of an ordinary one: maximised, as a browser starts out.
            let home = self.home_among_windows(id, Some(h)).or_else(|| kept.flatten()).unwrap_or(Spot { max: true, ..Default::default() });
            smallwin::put(h, home);
        }
    }

    /// The shape of the ordinary window of the browser that is open now, the one in front first.
    fn home_among_windows(&self, id: &str, not: Option<isize>) -> Option<Spot> {
        let shapes = self.small_shapes();
        let ordinary = |w: &&wins::Win| {
            let ours = self.web_window.is_some_and(|s| s.0 == w.hwnd);
            // A web page installed as an app keeps its own.
            !ours && Some(w.hwnd) != not && !w.aumid.contains("_crx_") && browsers::kind_of(&w.exe).is_some_and(|k| k.id == id)
        };
        let shape = |w: &wins::Win| smallwin::spot(w.hwnd).filter(|s| s.max || !small(&shapes, (s.x, s.y, s.w, s.h)));
        let front = self.st.wins.iter().filter(ordinary).filter(|w| w.hwnd == self.st.active);
        front.chain(self.st.wins.iter().filter(ordinary)).find_map(shape)
    }

    /// Where the small window can be, in every size it can have: also one that an earlier setting or version left.
    fn small_shapes(&self) -> Vec<Shape> {
        let bottom = self.st.cfg.bar.edge == Edge::Bottom;
        let mut v = vec![];
        for s in &self.screens {
            let Some((work, k)) = smallwin::screen(s.m.id) else { continue };
            for size in [WebSize::Small, WebSize::Medium, WebSize::Large, WebSize::Full] {
                v.push((place(work, s.area(&self.st), bottom, s.m.x + s.m.w / 2, size, k), k));
            }
        }
        v
    }

    /// Close the small window from our own menu. It is given an ordinary shape while it is out of sight, so the browser
    /// remembers that one.
    pub fn web_close(&mut self) {
        let Some((h, id)) = self.small_window().map(|w| w.hwnd).zip(self.web_window.map(|w| w.1)) else { return };
        self.turn_away();
        let kept = self.web_homes.lock().unwrap_or_else(PoisonError::into_inner).get(id).copied().flatten();
        let home = self.home_among_windows(id, Some(h)).or(kept);
        let up = if self.st.cfg.bar.edge == Edge::Bottom { RISE } else { -RISE };
        let k = smallwin::screen(self.st.monitor).map_or(1.0, |s| s.1);
        smallwin::close_down(h, self.motion.panel().map(|_| up * k), home);
        self.web_window = None;
        self.st.web_small = false;
    }

    pub fn private_window(&mut self, exe: String) {
        let Some(args) = browsers::kind_of(&exe).and_then(|k| browsers::private_args(k.family)) else { return };
        self.expect();
        self.turn_away();
        util::thread("browser", move || {
            util::run(&exe, &args, false);
        });
    }

    /// Bring the program of the call forward. One that has only its tray icon comes up when it is started again.
    pub fn voice_open(&mut self) {
        let Some(exe) = self.st.voice.as_ref().map(|c| c.exe.clone()) else { return };
        let file = |p: &str| p.rsplit('\\').next().unwrap_or_default().to_lowercase();
        let window = self.st.wins.iter().find(|w| file(&w.exe) == file(&exe)).map(|w| w.hwnd);
        self.expect();
        self.turn_away();
        match window {
            Some(h) => wins::activate(h),
            None => util::thread("open", move || {
                util::open(&exe);
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORK: (i32, i32, i32, i32) = (0, 0, 1920, 1080);
    const BAR: (i32, i32, i32, i32) = (0, 1020, 1920, 1080);

    #[test]
    fn the_window_stands_above_the_bar_near_its_button() {
        assert_eq!(place(WORK, BAR, true, 800, WebSize::Medium, 1.0), (470, 430, 660, 580));
        assert_eq!(place(WORK, BAR, true, 30, WebSize::Medium, 1.0).0, 10, "not over the left edge");
        assert_eq!(place(WORK, BAR, true, 1910, WebSize::Small, 1.0).0, 1390, "nor the right one");
        assert_eq!(place(WORK, (0, 0, 1920, 60), false, 960, WebSize::Medium, 1.0).1, 70);
    }
    #[test]
    fn it_never_leaves_the_work_area() {
        for size in [WebSize::Small, WebSize::Medium, WebSize::Large, WebSize::Full] {
            for k in [1.0, 1.5, 2.0, 3.0] {
                let work = (-1280, 0, 0, 672);
                let (x, y, w, h) = place(work, (-1280, 640, 0, 720), true, -640, size, k);
                assert!(x >= work.0 && y >= work.1 && x + w <= work.2 && y + h <= 640, "{size:?} {k}: {x} {y} {w} {h}");
            }
        }
        assert_eq!(place(WORK, BAR, true, 0, WebSize::Full, 1.0), (0, 0, 1920, 1020));
    }
}
