//! Utility: where browser windows stand. A browser remembers the size and place of the window it saw last and gives
//! them to the next one, so the small window of the search button would be what comes up the next time. This is the
//! arithmetic of putting that right; nothing here touches a window or a file.
use serde::{Deserialize, Serialize};

/// Where a window stands when it is not minimised, in pixels, edges that are not seen included.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Spot {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub max: bool,
}

/// A screen: the room for windows (left, top, right, bottom) in pixels, and the pixels in a unit.
pub type Screen = ((i32, i32, i32, i32), f32);

/// Is `r` (x, y, width, height) the shape of the small window `small`? Where it is from left to right does not count:
/// that follows the button. The height it stands at may be off by the step a browser puts a second window aside, and
/// the size by the edges that are not seen and by rounding.
pub fn like(small: (i32, i32, i32, i32), r: (i32, i32, i32, i32), k: f32) -> bool {
    let near = |a: i32, b: i32, less: f32, more: f32| ((a - b) as f32) >= -less * k && ((a - b) as f32) <= more * k;
    near(r.2, small.2, 6.0, 18.0) && near(r.3, small.3, 6.0, 18.0) && near(r.1, small.1, 48.0, 48.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_small_window_is_known_by_its_shape() {
        let small = (470, 430, 660, 580);
        assert!(like(small, small, 1.0));
        assert!(like(small, (100, 430, 660, 580), 1.0), "anywhere along the bar");
        assert!(like(small, (463, 430, 674, 587), 1.0), "with the edges that are not seen");
        assert!(like(small, (492, 462, 660, 580), 1.0), "a second one, a step aside");
        assert!(!like(small, (470, 430, 1200, 580), 1.0));
        assert!(!like(small, (470, 30, 660, 580), 1.0), "the same size elsewhere is somebody's own");
        assert!(!like(small, (470, 430, 640, 580), 1.0));
    }
}
