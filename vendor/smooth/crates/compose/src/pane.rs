//! Utility: a sheet of glass that fills a window of its own, without tint, rim or content. It lies behind a window of
//! another program that lets it shine through.
use crate::effect::Effect;
use crate::gfx::{Gfx, Layer};
use crate::painter::Bitmap;
use std::cell::OnceCell;
use std::rc::Rc;
use std::time::Duration;
use windows::core::*;
use windows::Graphics::Effects::IGraphicsEffectSource;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

/// How the glass fits the window in front of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tone {
    /// The window itself is dark, whatever the colours of this program are.
    pub dark: bool,
    /// In stops of light, only behind a dark window. More is more glass, but takes contrast from grey text.
    pub glow: f32,
    /// A program with colours of its own, which are not to be changed: nothing is made stronger or lighter.
    pub quiet: bool,
}

/// The wallpaper of one screen, blurred once, and where that screen is.
pub struct Wall {
    pub at: (i32, i32, i32, i32),
    gfx: Rc<Gfx>,
    small: Rc<Bitmap>,
    /// For behind a light window and a dark one, made when the first of them needs it.
    pictures: [OnceCell<Layer>; 2],
}
impl Wall {
    pub fn new(gfx: &Rc<Gfx>, at: (i32, i32, i32, i32), small: &Rc<Bitmap>) -> Wall {
        Wall { at, gfx: gfx.clone(), small: small.clone(), pictures: Default::default() }
    }
    /// Utility: the same wallpaper on the same screen, so its pictures need not be made again.
    pub fn same(&self, other: &Wall) -> bool {
        self.at == other.at && Rc::ptr_eq(&self.small, &other.small) && !self.pictures.iter().any(|p| p.get().is_some_and(Layer::stale))
    }
    fn picture(&self, dark: bool) -> Result<&Layer> {
        let slot = &self.pictures[dark as usize];
        if let Some(l) = slot.get() {
            return Ok(l);
        }
        // Half as large as the screen is fine enough for the grain, and takes a quarter of the memory.
        let to = ((self.at.2 / 2).max(1) as u32, (self.at.3 / 2).max(1) as u32);
        let b = Bitmap::new(to.0, to.1, crate::wall::behind(&self.small.bgra, (self.small.w, self.small.h), to, dark));
        let picture = self.gfx.layer()?;
        picture.paint(b.w as f32, b.h as f32, 1.0, |p| p.image(&b, p.area(), 0.0, 1.0))?;
        picture.stretch()?;
        Ok(slot.get_or_init(|| picture))
    }
}

pub struct Pane {
    _target: DesktopWindowTarget,
    /// All of the window; blurs what is behind it.
    sheet: SpriteVisual,
    /// Instead of that: the wallpaper of each screen, and where that is.
    walls: Vec<(SpriteVisual, (i32, i32))>,
}

impl Pane {
    /// It follows the size of the window by itself.
    pub fn new(gfx: &Gfx, win: HWND) -> Result<Pane> {
        let c = &gfx.compositor;
        let target = unsafe { c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(win, false)? };
        let sheet = c.CreateSpriteVisual()?;
        sheet.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 })?;
        target.SetRoot(&sheet)?;
        Ok(Pane { _target: target, sheet, walls: vec![] })
    }
    /// Without `walls` it blurs whatever is behind it at the moment, which costs time with every change there.
    pub fn style(&mut self, gfx: &Gfx, tone: Tone, walls: &[Wall]) -> Result<()> {
        let c = &gfx.compositor;
        let src = || CompositionEffectSourceParameter::Create(h!("behind"))?.cast::<IGraphicsEffectSource>();
        // The window in front lets only a little through, so that its text stays bright. What is behind it makes up for
        // that with more colour: unlike more light, that takes little from the text.
        let colour = |amount| Ok::<_, Error>(Effect::saturation(src()?, amount));
        let factory = if tone.quiet {
            c.CreateEffectFactory(&colour(1.0)?)?
        } else if tone.dark {
            let glow = Effect::exposure(colour(2.0)?.cast()?, tone.glow);
            c.CreateEffectFactory(&glow).or_else(|_| c.CreateEffectFactory(&colour(1.8)?))?
        } else {
            c.CreateEffectFactory(&colour(1.5)?)?
        };
        let brush = |source: &CompositionBrush| {
            let b = factory.CreateBrush()?;
            b.SetSourceParameter(h!("behind"), source)?;
            Ok::<_, Error>(b)
        };
        let kids = self.sheet.Children()?;
        kids.RemoveAll()?;
        self.walls.clear();
        if walls.is_empty() {
            return self.sheet.SetBrush(&brush(&c.CreateHostBackdropBrush()?.cast()?)?);
        }
        self.sheet.SetBrush(None)?;
        for w in walls {
            let v = c.CreateSpriteVisual()?;
            v.SetSize(Vector2 { X: w.at.2 as f32, Y: w.at.3 as f32 })?;
            v.SetBrush(&brush(&w.picture(tone.dark && !tone.quiet)?.brush().cast()?)?)?;
            kids.InsertAtTop(&v)?;
            self.walls.push((v, (w.at.0, w.at.1)));
        }
        Ok(())
    }
    /// The window is there now, in pixels of the desktop: the wallpaper in it stays where it is on the screen.
    pub fn place(&self, x: i32, y: i32) -> Result<()> {
        self.walls.iter().try_for_each(|(v, at)| v.SetOffset(Vector3 { X: (at.0 - x) as f32, Y: (at.1 - y) as f32, Z: 0.0 }))
    }
    pub fn appear(&self, time: Duration) -> Result<()> {
        crate::glass::fade(&self.sheet, Some(0.0), 1.0, time, Duration::ZERO)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::WinRT::*;

    /// Windows checks an effect only when it is made, and knows fewer of them than Direct2D.
    #[test]
    fn windows_knows_the_effects_of_the_glass() {
        let options = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA };
        crate::gfx::com_stays();
        let _queue = unsafe { CreateDispatcherQueueController(options) }.unwrap();
        let c = Compositor::new().unwrap();
        let src = || CompositionEffectSourceParameter::Create(h!("behind")).unwrap().cast::<IGraphicsEffectSource>().unwrap();
        c.CreateEffectFactory(&Effect::saturation(src(), 1.5)).unwrap();
        for stops in [-0.4, 0.2, 0.9] {
            let glow = Effect::exposure(Effect::saturation(src(), 2.0).cast().unwrap(), stops);
            c.CreateEffectFactory(&glow).unwrap().CreateBrush().unwrap();
        }
    }
}
