//! Utility: which of the connected screens show something, as Windows + P has it.
use std::collections::HashSet;
use windows::Win32::Devices::Display::*;
use windows::Win32::Foundation::ERROR_SUCCESS;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Show {
    /// Only that of the computer.
    First,
    /// The same on all.
    Same,
    Extend,
    /// Only the other one.
    Second,
}
impl Show {
    pub const ALL: [Show; 4] = [Show::First, Show::Same, Show::Extend, Show::Second];
    fn of(t: DISPLAYCONFIG_TOPOLOGY_ID) -> Option<Show> {
        Some(match t {
            DISPLAYCONFIG_TOPOLOGY_INTERNAL => Show::First,
            DISPLAYCONFIG_TOPOLOGY_CLONE => Show::Same,
            DISPLAYCONFIG_TOPOLOGY_EXTEND => Show::Extend,
            DISPLAYCONFIG_TOPOLOGY_EXTERNAL => Show::Second,
            _ => return None,
        })
    }
}

fn paths(which: QUERY_DISPLAY_CONFIG_FLAGS, topology: Option<*mut DISPLAYCONFIG_TOPOLOGY_ID>) -> Option<Vec<DISPLAYCONFIG_PATH_INFO>> {
    unsafe {
        let (mut np, mut nm) = (0, 0);
        GetDisplayConfigBufferSizes(which, &mut np, &mut nm).ok().ok()?;
        let (mut paths, mut modes) = (vec![DISPLAYCONFIG_PATH_INFO::default(); np as usize], vec![DISPLAYCONFIG_MODE_INFO::default(); nm as usize]);
        QueryDisplayConfig(which, &mut np, paths.as_mut_ptr(), &mut nm, modes.as_mut_ptr(), topology).ok().ok()?;
        paths.truncate(np as usize);
        Some(paths)
    }
}
/// How it is now, and how many screens are connected, whether they show something or not.
pub fn now() -> (Option<Show>, usize) {
    let mut topology = DISPLAYCONFIG_TOPOLOGY_ID::default();
    let show = paths(QDC_DATABASE_CURRENT, Some(&mut topology)).and_then(|_| Show::of(topology));
    let all = paths(QDC_ALL_PATHS, None).unwrap_or_default();
    let there: HashSet<_> = all.iter().map(|p| &p.targetInfo).filter(|t| t.targetAvailable.as_bool()).map(|t| (t.adapterId.HighPart, t.adapterId.LowPart, t.id)).collect();
    (show, there.len())
}
/// Change it. Windows remembers how the screens were arranged each time. Takes a moment.
pub fn set(show: Show) -> bool {
    let to = match show {
        Show::First => SDC_TOPOLOGY_INTERNAL,
        Show::Same => SDC_TOPOLOGY_CLONE,
        Show::Extend => SDC_TOPOLOGY_EXTEND,
        Show::Second => SDC_TOPOLOGY_EXTERNAL,
    };
    unsafe { SetDisplayConfig(None, None, SDC_APPLY | to) == ERROR_SUCCESS.0 as i32 }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn windows_tells_which_screens_there_are() {
        let (_, there) = now();
        assert!(there < 64);
        assert_eq!(Show::of(DISPLAYCONFIG_TOPOLOGY_EXTEND), Some(Show::Extend));
        assert_eq!(Show::of(DISPLAYCONFIG_TOPOLOGY_ID(0)), None);
    }
}
