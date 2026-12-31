//! Files and text dragged onto the bar from other programs.
use crate::win::{push, Ev};
use smooth_platform::clipboard;
use smooth_platform::util::hwnd;
use std::cell::Cell;
use std::sync::atomic::Ordering::Relaxed;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::DataExchange::RegisterClipboardFormatW;
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::Ole::*;
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Shell::*;

#[implement(IDropTarget)]
struct Target {
    win: isize,
    /// Whether there is anything we can keep in what is being dragged.
    good: Cell<bool>,
    /// Draws the dragged picture under the pointer, as Explorer does.
    helper: Option<IDropTargetHelper>,
    /// Utility: something of ours, which nobody but an app on the bar gets.
    ours: Cell<bool>,
    /// What was told where it goes, and has to forget that when it leaves.
    over: std::cell::RefCell<Option<IDataObject>>,
    /// Utility: the words it was told.
    told: std::cell::RefCell<Option<Goes>>,
}

fn format(cf: CLIPBOARD_FORMAT) -> FORMATETC {
    FORMATETC { cfFormat: cf.0, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 }
}
fn files(d: &IDataObject) -> Vec<String> {
    unsafe {
        let Ok(mut m) = d.GetData(&format(CF_HDROP)) else { return vec![] };
        let v = if m.tymed == TYMED_HGLOBAL.0 as u32 { clipboard::dropped(HDROP(m.u.hGlobal.0)) } else { vec![] };
        ReleaseStgMedium(&mut m);
        v
    }
}
fn text(d: &IDataObject) -> Option<String> {
    unsafe {
        let mut m = d.GetData(&format(CF_UNICODETEXT)).ok()?;
        let s = if m.tymed == TYMED_HGLOBAL.0 as u32 { clipboard::text_in(m.u.hGlobal) } else { None };
        ReleaseStgMedium(&mut m);
        s
    }
}

/// Utility: what becomes of things that are dropped there. Explorer writes it below what is being dragged.
#[derive(Clone, Debug, PartialEq)]
pub enum Goes {
    /// Into a folder of that name.
    Into(String),
    /// To an app, which opens them.
    With(String),
}
thread_local! {
    static CALLED: std::cell::RefCell<std::collections::HashMap<isize, Goes>> = Default::default();
    /// Are there files in what is over one of our windows now?
    static FILES: Cell<bool> = const { Cell::new(false) };
}
pub fn call(win: isize, name: &str) {
    say(win, Some(Goes::Into(name.into())));
}
/// The same for as long as the pointer is at that place of the window.
pub fn say(win: isize, goes: Option<Goes>) {
    CALLED.with_borrow_mut(|c| match goes {
        Some(g) => drop(c.insert(win, g)),
        None => drop(c.remove(&win)),
    });
}
pub fn files_over() -> bool {
    FILES.get()
}
/// "Move to Games", "Open with Paint". Without that what Windows says itself.
fn describe(d: &IDataObject, goes: Option<&Goes>) {
    let line = |s: &str| {
        let mut b = [0u16; 260];
        b.iter_mut().zip(s.encode_utf16().take(259)).for_each(|(t, c)| *t = c);
        b
    };
    let text = |s: &'static str| line(&smooth_core::i18n::tr(s).replace('%', "%%").replace("{}", "%1"));
    let say = match goes {
        Some(Goes::Into(name)) => DROPDESCRIPTION { r#type: DROPIMAGE_MOVE, szMessage: text("Move to {}"), szInsert: line(name) },
        Some(Goes::With(name)) => DROPDESCRIPTION { r#type: DROPIMAGE_COPY, szMessage: text("Open with {}"), szInsert: line(name) },
        None => DROPDESCRIPTION { r#type: DROPIMAGE_INVALID, szMessage: line(""), szInsert: line("") },
    };
    unsafe {
        let Ok(g) = GlobalAlloc(GMEM_MOVEABLE, size_of::<DROPDESCRIPTION>()) else { return };
        let p = GlobalLock(g) as *mut DROPDESCRIPTION;
        if p.is_null() {
            return;
        }
        p.write_unaligned(say);
        let _ = GlobalUnlock(g);
        let f = FORMATETC { cfFormat: RegisterClipboardFormatW(CFSTR_DROPDESCRIPTION) as u16, ..format(CF_HDROP) };
        let m = STGMEDIUM { tymed: TYMED_HGLOBAL.0 as u32, u: STGMEDIUM_0 { hGlobal: g }, ..Default::default() };
        if d.SetData(&f, &m, true).is_err() {
            let _ = GlobalFree(Some(g));
        }
    }
}

impl Target {
    /// `may`: what whoever drags it allows.
    fn effect(&self, may: DROPEFFECT) -> DROPEFFECT {
        let with = matches!(CALLED.with_borrow(|c| c.get(&self.win).cloned()), Some(Goes::With(_)));
        if !self.good.get() || self.ours.get() && !with {
            DROPEFFECT_NONE
        } else if self.ours.get() {
            [DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_MOVE].into_iter().find(|e| may.contains(*e)).unwrap_or(DROPEFFECT_NONE)
        } else {
            DROPEFFECT_COPY
        }
    }
    /// Utility: tell what is dragged where it would go, whenever that has changed.
    fn tell(&self, d: Option<&IDataObject>) {
        let goes = CALLED.with_borrow(|c| c.get(&self.win).cloned()).filter(|_| self.good.get());
        if let Some(d) = d {
            self.over.replace(Some(d.clone()));
        }
        if *self.told.borrow() != goes {
            if let Some(d) = &*self.over.borrow() {
                describe(d, goes.as_ref());
            }
            self.told.replace(goes);
        }
    }
}
impl IDropTarget_Impl for Target_Impl {
    fn DragEnter(&self, d: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, pt: &POINTL, out: *mut DROPEFFECT) -> Result<()> {
        unsafe {
            let has = |f: CLIPBOARD_FORMAT| d.as_ref().is_some_and(|d| d.QueryGetData(&format(f)).is_ok());
            FILES.set(has(CF_HDROP));
            self.ours.set(crate::take::OURS.load(Relaxed));
            self.good.set(FILES.get() || !self.ours.get() && has(CF_UNICODETEXT));
            self.tell(d.as_ref());
            *out = self.effect(*out);
            if let (Some(h), Some(d)) = (&self.helper, d.as_ref()) {
                let _ = h.DragEnter(hwnd(self.win), d, &POINT { x: pt.x, y: pt.y }, *out);
            }
        }
        if self.good.get() {
            push(Ev::Drag(self.win, Some((pt.x, pt.y))));
        }
        Ok(())
    }
    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, pt: &POINTL, out: *mut DROPEFFECT) -> Result<()> {
        unsafe {
            self.tell(None);
            *out = self.effect(*out);
            if let Some(h) = &self.helper {
                let _ = h.DragOver(&POINT { x: pt.x, y: pt.y }, *out);
            }
        }
        if self.good.get() {
            push(Ev::Drag(self.win, Some((pt.x, pt.y))));
        }
        Ok(())
    }
    fn DragLeave(&self) -> Result<()> {
        if let Some(d) = self.over.take().filter(|_| self.told.take().is_some()) {
            describe(&d, None);
        }
        if let Some(h) = &self.helper {
            unsafe {
                let _ = h.DragLeave();
            }
        }
        if self.good.get() {
            push(Ev::Drag(self.win, None));
        }
        Ok(())
    }
    fn Drop(&self, d: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, pt: &POINTL, out: *mut DROPEFFECT) -> Result<()> {
        let effect = unsafe { self.effect(*out) };
        // Utility: what is ours stays where it was. The app only opens it.
        unsafe { *out = if self.ours.get() { DROPEFFECT_NONE } else { effect } };
        self.over.take();
        self.told.take();
        if let Some(d) = d.as_ref().filter(|_| self.good.get()) {
            if let Some(h) = &self.helper {
                unsafe {
                    let _ = h.Drop(d, &POINT { x: pt.x, y: pt.y }, effect);
                }
            }
            let f = files(d);
            let t = if f.is_empty() { text(d) } else { None };
            if effect != DROPEFFECT_NONE {
                push(Ev::Drop(self.win, f, t));
            }
        }
        Ok(())
    }
}

/// Let things be dropped on a window.
pub fn accept(win: isize) {
    unsafe {
        let helper = CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER).ok();
        let t: IDropTarget = Target { win, good: Cell::new(false), ours: Cell::new(false), helper, over: Default::default(), told: Default::default() }.into();
        let _ = RegisterDragDrop(hwnd(win), &t);
    }
}
pub fn refuse(win: isize) {
    unsafe {
        let _ = RevokeDragDrop(hwnd(win));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told(d: &IDataObject) -> String {
        unsafe {
            let f = FORMATETC { cfFormat: RegisterClipboardFormatW(CFSTR_DROPDESCRIPTION) as u16, ..format(CF_HDROP) };
            let Ok(mut m) = d.GetData(&f) else { return String::new() };
            let t = (GlobalLock(m.u.hGlobal) as *const DROPDESCRIPTION).read_unaligned();
            let _ = GlobalUnlock(m.u.hGlobal);
            ReleaseStgMedium(&mut m);
            let text = |s: &[u16]| String::from_utf16_lossy(&s[..s.iter().position(|c| *c == 0).unwrap_or(0)]);
            let (message, insert) = (t.szMessage, t.szInsert);
            text(&message).replace("%1", &text(&insert))
        }
    }
    /// Utility: files go to the stash, or to the app below the pointer. What is ours goes to an app only, and stays where it is.
    #[test]
    fn what_is_dragged_is_told_where_it_goes() {
        std::thread::spawn(|| unsafe {
            OleInitialize(None).unwrap();
            let file = std::env::current_exe().unwrap().to_string_lossy().into_owned();
            let d = crate::take::files(&[file]).unwrap();
            let target: IDropTarget = Target { win: 77, good: Cell::new(false), ours: Cell::new(false), helper: None, over: Default::default(), told: Default::default() }.into();
            let (none, at, all) = (MODIFIERKEYS_FLAGS(0), POINTL::default(), DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK);
            let mut e = all;
            target.DragEnter(&d, none, at, &mut e).unwrap();
            assert_eq!((e, told(&d).as_str(), files_over()), (DROPEFFECT_COPY, "", true));
            say(77, Some(Goes::With("Paint".into())));
            e = all;
            target.DragOver(none, at, &mut e).unwrap();
            assert_eq!((e, told(&d).as_str()), (DROPEFFECT_COPY, "Open with Paint"));
            say(77, None);
            e = all;
            target.DragOver(none, at, &mut e).unwrap();
            assert_eq!((e, told(&d).as_str()), (DROPEFFECT_COPY, ""));
            target.DragLeave().unwrap();

            crate::take::OURS.store(true, Relaxed);
            e = DROPEFFECT_LINK;
            target.DragEnter(&d, none, at, &mut e).unwrap();
            assert_eq!(e, DROPEFFECT_NONE, "the bar itself does not want it");
            say(77, Some(Goes::With("Paint".into())));
            e = DROPEFFECT_LINK;
            target.DragOver(none, at, &mut e).unwrap();
            assert_eq!(e, DROPEFFECT_LINK);
            target.Drop(&d, none, at, &mut e).unwrap();
            assert_eq!(e, DROPEFFECT_NONE, "nothing is taken away");
            crate::take::OURS.store(false, Relaxed);
            say(77, None);
        })
        .join()
        .unwrap();
    }
}
