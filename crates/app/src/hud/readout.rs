// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! What the statistics say. The same as `frontend/src/overlay/metrics.ts`,
//! which the preview and the settings use.

use core_model::{Metric, SystemSnapshot};

/// Id, what is in front of the value, and the group in the other layouts.
const METRICS: &[(&str, &str, &str)] = &[
    ("fps", "FPS", "FPS"),
    ("gpuName", "GPU", "GPU"),
    ("gpuUtil", "GPU UTIL", "GPU"),
    ("gpuTemp", "GPU TEMP", "GPU"),
    ("gpuClock", "GPU CLK", "GPU"),
    ("gpuPower", "GPU PWR", "GPU"),
    ("gpuFan", "GPU FAN", "GPU"),
    ("vramUsed", "VRAM", "GPU"),
    ("vramClock", "VRAM CLK", "GPU"),
    ("cpuName", "CPU", "CPU"),
    ("cpuUtil", "CPU UTIL", "CPU"),
    ("cpuTemp", "CPU TEMP", "CPU"),
    ("cpuClock", "CPU CLK", "CPU"),
    ("ramUsed", "RAM", "RAM"),
    ("ramPercent", "RAM %", "RAM"),
    ("diskRead", "DISK R", "DISK"),
    ("diskWrite", "DISK W", "DISK"),
    ("netDown", "NET ↓", "NET"),
    ("netUp", "NET ↑", "NET"),
    ("time", "TIME", ""),
];

/// One value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub label: &'static str,
    pub group: &'static str,
    pub value: String,
}

/// The chosen values in the order they are shown in.
pub fn lines(chosen: &[String], snapshot: Option<&SystemSnapshot>, clock: &str) -> Vec<Line> {
    METRICS
        .iter()
        .filter(|(id, ..)| chosen.iter().any(|c| c == id))
        .map(|(id, label, group)| Line {
            label,
            group,
            value: match (*id, snapshot) {
                ("time", _) => Some(clock.to_owned()),
                (id, Some(snapshot)) => value(id, snapshot),
                _ => None,
            }
            .unwrap_or_else(|| "N/A".to_owned()),
        })
        .collect()
}

fn value(id: &str, s: &SystemSnapshot) -> Option<String> {
    fn whole<T: Copy + Into<f64>>(metric: &Metric<T>, unit: &str) -> Option<String> {
        let value: f64 = (*metric.value()?).into();
        Some(format!("{:.0} {unit}", value.round()))
    }
    let named = |name: &str| Some(short_name(name)).filter(|name| !name.is_empty());
    let gb = |mb: u64| format!("{:.1} GB", mb as f64 / 1024.0);
    match id {
        "fps" => s
            .frame_rate
            .value()
            .map(|fps| format!("{:.0}", fps.round())),
        "gpuName" => named(&s.gpu.name),
        "gpuUtil" => whole(&s.gpu.usage_percent, "%"),
        "gpuTemp" => whole(&s.gpu.temperature_c, "°C"),
        "gpuClock" => whole(&s.gpu.core_clock_mhz, "MHz"),
        "gpuPower" => s.gpu.power_watts.value().map(|w| format!("{w:.1} W")),
        "gpuFan" => whole(&s.gpu.fan_percent, "%"),
        "vramUsed" => s.gpu.memory_used_mb.value().map(|mb| gb(*mb)),
        "vramClock" => whole(&s.gpu.memory_clock_mhz, "MHz"),
        "cpuName" => named(&s.cpu.name),
        "cpuUtil" => Some(format!("{:.0} %", s.cpu.usage_percent.round())),
        "cpuTemp" => whole(&s.cpu.temperature_c, "°C"),
        "cpuClock" => whole(&s.cpu.clock_mhz, "MHz"),
        "ramUsed" => Some(gb(s.memory.used_mb)),
        "ramPercent" => Some(format!("{:.0} %", s.memory.usage_percent.round())),
        "diskRead" => Some(rate(s.disk.read_bytes_per_sec)),
        "diskWrite" => Some(rate(s.disk.write_bytes_per_sec)),
        "netDown" => Some(rate(s.network.rx_bytes_per_sec)),
        "netUp" => Some(rate(s.network.tx_bytes_per_sec)),
        _ => None,
    }
}

fn rate(bytes: u64) -> String {
    let mut scaled = bytes as f64;
    let mut unit = 0;
    while scaled >= 1024.0 && unit < 4 {
        scaled /= 1024.0;
        unit += 1;
    }
    let decimals = usize::from(scaled < 100.0 && unit > 0);
    format!("{scaled:.decimals$} {}B/s", ["", "K", "M", "G", "T"][unit])
}

/// Without what every maker writes: "NVIDIA GeForce RTX 2060" is "RTX 2060".
fn short_name(name: &str) -> String {
    let mut text = name.to_owned();
    for mark in ["(R)", "(TM)", "(r)", "(tm)", "®", "™"] {
        text = text.replace(mark, "");
    }
    let mut words: Vec<&str> = text.split_whitespace().collect();
    let is = |word: Option<&&str>, name: &str| word.is_some_and(|w| w.eq_ignore_ascii_case(name));
    for (maker, brand) in [("NVIDIA", "GeForce"), ("AMD", "Radeon"), ("Intel", "")] {
        if is(words.first(), maker) && words.len() > 1 {
            words.remove(0);
            if is(words.first(), brand) && words.len() > 1 {
                words.remove(0);
            }
            break;
        }
    }
    // "... CPU @ 3.60GHz" and "... 8-Core Processor".
    if let Some(at) = words
        .windows(2)
        .position(|pair| pair[0].eq_ignore_ascii_case("CPU") && pair[1].starts_with('@'))
    {
        words.truncate(at);
    }
    if let [.., cores, last] = words[..]
        && last.eq_ignore_ascii_case("Processor")
        && cores.to_ascii_lowercase().ends_with("-core")
        && words.len() > 2
    {
        words.truncate(words.len() - 2);
    }
    words.join(" ")
}

/// A piece of a line, with the room around it in letter heights.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub text: String,
    pub bold: bool,
    pub faint: bool,
    pub before: f32,
    pub after: f32,
}

/// The values side by side, by group: "GPU 3 % 43 °C | CPU 8 %"; as `double`
/// over two lines.
pub fn side_by_side(lines: &[Line], double: bool) -> Vec<Vec<Run>> {
    let mut groups: Vec<(&str, Vec<&Line>)> = Vec::new();
    for line in lines {
        match groups.last_mut() {
            Some((group, members)) if *group == line.group => members.push(line),
            _ => groups.push((line.group, vec![line])),
        }
    }
    let half = if double && groups.len() > 1 {
        groups.len().div_ceil(2)
    } else {
        groups.len().max(1)
    };
    let run = |text: String, bold, faint, before, after| Run {
        text,
        bold,
        faint,
        before,
        after,
    };
    groups
        .chunks(half)
        .map(|row| {
            let mut runs = Vec::new();
            for (at, (group, members)) in row.iter().enumerate() {
                if at > 0 {
                    runs.push(run("|".to_owned(), false, true, 0.5, 0.5));
                }
                if !group.is_empty() {
                    runs.push(run((*group).to_owned(), false, false, 0.0, 0.4));
                }
                let values: Vec<&str> = members.iter().map(|m| m.value.as_str()).collect();
                runs.push(run(values.join(" "), true, false, 0.0, 0.0));
            }
            runs
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_without_what_every_maker_writes() {
        for (name, short) in [
            ("NVIDIA GeForce RTX 2060 SUPER", "RTX 2060 SUPER"),
            ("AMD Ryzen 5 5600X 6-Core Processor", "Ryzen 5 5600X"),
            ("AMD Radeon RX 6600", "RX 6600"),
            ("Intel(R) Core(TM) i7-9700K CPU @ 3.60GHz", "Core i7-9700K"),
            ("", ""),
        ] {
            assert_eq!(short_name(name), short);
        }
    }

    #[test]
    fn rates_are_written_as_on_the_page() {
        assert_eq!(rate(0), "0 B/s");
        assert_eq!(rate(2048), "2.0 KB/s");
        assert_eq!(rate(150 * 1024), "150 KB/s");
        assert_eq!(rate(5 * 1024 * 1024 + 300_000), "5.3 MB/s");
    }

    #[test]
    fn without_a_sample_there_is_only_the_time() {
        let chosen = ["time", "fps", "cpuUtil"].map(str::to_owned);
        let lines = lines(&chosen, None, "12:34");
        let said: Vec<_> = lines.iter().map(|l| (l.label, l.value.as_str())).collect();
        assert_eq!(
            said,
            [("FPS", "N/A"), ("CPU UTIL", "N/A"), ("TIME", "12:34")]
        );
    }

    #[test]
    fn groups_share_a_line_or_two() {
        let line = |label, group, value: &str| Line {
            label,
            group,
            value: value.to_owned(),
        };
        let all = [
            line("GPU UTIL", "GPU", "3 %"),
            line("GPU TEMP", "GPU", "43 °C"),
            line("CPU UTIL", "CPU", "8 %"),
            line("TIME", "", "12:34"),
        ];
        let said = |double| -> Vec<String> {
            side_by_side(&all, double)
                .iter()
                .map(|runs| {
                    runs.iter()
                        .map(|r| r.text.as_str())
                        .collect::<Vec<_>>()
                        .join(" ")
                })
                .collect()
        };
        assert_eq!(said(false), ["GPU 3 % 43 °C | CPU 8 % | 12:34"]);
        assert_eq!(said(true), ["GPU 3 % 43 °C | CPU 8 %", "12:34"]);
        assert!(side_by_side(&[], true).is_empty());
    }
}
