// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Which monitors get the statistics and the keys. No Windows calls, so all of it is tested with made-up monitors.

use core_system::displays::{self, Display};

/// Chosen instead of single monitors: every one, also ones plugged in later.
pub const ALL: &str = "all";

/// Whether a choice of monitors is one the UI could send.
pub fn valid(chosen: &[String]) -> bool {
    chosen.len() <= 32 && chosen.iter().all(|key| key == ALL || displays::is_key(key))
}

/// The monitors that get something. None chosen means the main one, and so
/// does a choice of which none is plugged in (the choice itself is kept).
pub fn targets<'a>(chosen: &[String], displays: &'a [Display]) -> Vec<&'a Display> {
    let found: Vec<&Display> = displays
        .iter()
        .filter(|display| chosen.iter().any(|key| key == ALL || *key == display.key))
        .collect();
    if !found.is_empty() {
        return found;
    }
    displays.iter().filter(|d| d.primary).take(1).collect()
}

/// Where the statistics or the keys were asked to be.
#[derive(Debug, Clone, Copy)]
pub struct Choice<'a> {
    pub monitors: &'a [String],
    /// On the monitor of the pointer, whatever is chosen.
    pub follow: bool,
}

/// The monitors of a choice now. `pointer` is the handle of the monitor the
/// pointer is on, asked only while something follows it.
fn places<'a>(choice: Choice, displays: &'a [Display], pointer: Option<isize>) -> Vec<&'a Display> {
    let under = choice
        .follow
        .then(|| displays.iter().find(|d| Some(d.handle) == pointer))
        .flatten();
    match under {
        Some(display) => vec![display],
        None => targets(choice.monitors, displays),
    }
}

/// One monitor that gets something.
#[derive(Debug, Clone, PartialEq)]
pub struct Screen {
    /// Empty when Windows told us of no monitor.
    pub key: String,
    pub statistics: bool,
    pub keys: bool,
}

/// The monitors that get something, the main one first. `None` for what is off.
pub fn plan(
    statistics: Option<Choice>,
    keys: Option<Choice>,
    displays: &[Display],
    pointer: Option<isize>,
) -> Vec<Screen> {
    if displays.is_empty() {
        let screen = Screen {
            key: String::new(),
            statistics: statistics.is_some(),
            keys: keys.is_some(),
        };
        return (screen.statistics || screen.keys)
            .then_some(screen)
            .into_iter()
            .collect();
    }
    let on = |choice: Option<Choice>| choice.map(|c| places(c, displays, pointer));
    let (stats, keys) = (on(statistics), on(keys));
    let has =
        |found: &Option<Vec<&Display>>, key: &str| found.iter().flatten().any(|d| d.key == key);
    let mut plan: Vec<(bool, Screen)> = displays
        .iter()
        .filter_map(|d| {
            let screen = Screen {
                key: d.key.clone(),
                statistics: has(&stats, &d.key),
                keys: has(&keys, &d.key),
            };
            (screen.statistics || screen.keys).then_some((d.primary, screen))
        })
        .collect();
    plan.sort_by_key(|(primary, _)| !primary);
    plan.into_iter().map(|(_, screen)| screen).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn display(number: u32, x: i32, primary: bool) -> Display {
        Display {
            key: format!("DISPLAY#M{number}"),
            device: format!(r"\\.\DISPLAY{number}"),
            number,
            name: String::new(),
            adapter: String::new(),
            primary,
            advanced_color: false,
            x,
            y: 0,
            width: 1920,
            height: 1080,
            work: [x, 0, 1920, 1032],
            dpi: 96,
            handle: 0,
        }
    }

    fn desk() -> Vec<Display> {
        vec![
            display(1, 0, true),
            display(2, 1920, false),
            display(3, -1920, false),
        ]
    }

    fn numbers(chosen: &[&str], displays: &[Display]) -> Vec<u32> {
        let chosen: Vec<String> = chosen.iter().map(|s| (*s).to_owned()).collect();
        targets(&chosen, displays)
            .iter()
            .map(|d| d.number)
            .collect()
    }

    #[test]
    fn the_main_one_unless_others_are_chosen_and_there() {
        let desk = desk();
        assert_eq!(numbers(&[], &desk), [1]);
        assert_eq!(numbers(&["DISPLAY#M2"], &desk), [2]);
        assert_eq!(numbers(&["DISPLAY#M3", "DISPLAY#M2"], &desk), [2, 3]);
        assert_eq!(numbers(&[ALL], &desk), [1, 2, 3]);
        assert_eq!(numbers(&["DISPLAY#GONE"], &desk), [1]);
        assert_eq!(numbers(&["DISPLAY#GONE", "DISPLAY#M2"], &desk), [2]);
        assert!(numbers(&[], &[]).is_empty());
    }

    const MAIN: Option<Choice> = Some(Choice {
        monitors: &[],
        follow: false,
    });

    fn summary(plan: &[Screen]) -> Vec<(&str, bool, bool)> {
        plan.iter()
            .map(|s| (s.key.as_str(), s.statistics, s.keys))
            .collect()
    }

    #[test]
    fn statistics_and_keys_each_have_their_own_choice() {
        let desk = desk();
        let second = ["DISPLAY#M2".to_owned()];
        let second = Some(Choice {
            monitors: &second,
            follow: false,
        });
        assert!(plan(None, None, &desk, None).is_empty());
        assert_eq!(
            summary(&plan(MAIN, MAIN, &desk, None)),
            [("DISPLAY#M1", true, true)]
        );
        assert_eq!(
            summary(&plan(second, MAIN, &desk, None)),
            [("DISPLAY#M1", false, true), ("DISPLAY#M2", true, false)]
        );
        // No monitor known: it is shown all the same.
        assert_eq!(summary(&plan(None, MAIN, &[], None)), [("", false, true)]);
        assert!(plan(None, None, &[], None).is_empty());
    }

    #[test]
    fn following_the_pointer_wins_over_the_choice() {
        let mut desk = desk();
        for (at, d) in desk.iter_mut().enumerate() {
            d.handle = 10 + at as isize;
        }
        let all = [ALL.to_owned()];
        let follow = Some(Choice {
            monitors: &all,
            follow: true,
        });
        assert_eq!(
            summary(&plan(follow, None, &desk, Some(12))),
            [("DISPLAY#M3", true, false)]
        );
        // Where the pointer is unknown, the choice counts.
        assert_eq!(plan(follow, None, &desk, None).len(), 3);
        assert_eq!(plan(follow, None, &desk, Some(99)).len(), 3);
    }
}
