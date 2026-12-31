// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! How busy the graphics cards are, from Windows itself, as its Task Manager
//! says it. For the history while nobody looks: NVIDIA's own library knows far
//! more, but takes some 18 MB for as long as it is loaded.

use std::time::Instant;

use core_model::{GpuSnapshot, Metric};

use super::{GpuProvider, NoGpuProvider};

/// The busiest part of the busiest card, between two questions.
pub struct GpuLoad {
    /// How long each part has worked so far, in steps of 100 ns.
    before: Vec<u64>,
    at: Instant,
}

impl GpuLoad {
    pub fn open() -> Option<Self> {
        let before = running_times();
        (!before.is_empty()).then(|| Self {
            before,
            at: Instant::now(),
        })
    }
}

impl GpuProvider for GpuLoad {
    fn sample(&mut self) -> GpuSnapshot {
        let now = running_times();
        let passed = self.at.elapsed().as_secs_f64() * 1e7;
        self.at = Instant::now();
        let before = std::mem::replace(&mut self.before, now);
        let mut answer = NoGpuProvider::new("Only asked for while somebody looks").sample();
        if let Some(busy) = busiest(&before, &self.before, passed) {
            answer.usage_percent = Metric::available(busy);
        }
        answer
    }
}

/// In percent. `None`: a card came or went, so the numbers do not belong together.
fn busiest(before: &[u64], now: &[u64], passed: f64) -> Option<f32> {
    if before.len() != now.len() || passed <= 0.0 {
        return None;
    }
    let most = before
        .iter()
        .zip(now)
        .map(|(b, n)| n.saturating_sub(*b))
        .max()?;
    Some((most as f64 / passed * 100.0).min(100.0) as f32)
}

/// The time every part of every card has worked, always in the same order.
#[cfg(windows)]
fn running_times() -> Vec<u64> {
    use windows::Wdk::Graphics::Direct3D::{
        D3DKMT_ADAPTERINFO, D3DKMT_CLOSEADAPTER, D3DKMT_ENUMADAPTERS2, D3DKMT_QUERYSTATISTICS,
        D3DKMT_QUERYSTATISTICS_0, D3DKMT_QUERYSTATISTICS_ADAPTER, D3DKMT_QUERYSTATISTICS_NODE,
        D3DKMT_QUERYSTATISTICS_QUERY_NODE, D3DKMTCloseAdapter, D3DKMTEnumAdapters2,
        D3DKMTQueryStatistics,
    };
    // The binding calls it a constant, but the answer is written into it.
    let answered = |ask: &mut D3DKMT_QUERYSTATISTICS| {
        // SAFETY: a plain question with a struct that may be written to.
        unsafe { D3DKMTQueryStatistics(std::ptr::from_mut(ask).cast_const()) }.is_ok()
    };
    let mut times = Vec::new();
    // SAFETY: plain questions. The list is as long as Windows was told, and
    // each card it opened is closed again.
    unsafe {
        let mut all = [D3DKMT_ADAPTERINFO::default(); 16];
        let mut list = D3DKMT_ENUMADAPTERS2 {
            NumAdapters: all.len() as u32,
            pAdapters: all.as_mut_ptr(),
        };
        if D3DKMTEnumAdapters2(&mut list).is_err() {
            return times;
        }
        for adapter in all.iter().take(list.NumAdapters as usize) {
            let mut ask = D3DKMT_QUERYSTATISTICS {
                Type: D3DKMT_QUERYSTATISTICS_ADAPTER,
                AdapterLuid: adapter.AdapterLuid,
                ..Default::default()
            };
            let parts = if answered(&mut ask) {
                ask.QueryResult.AdapterInformation.NodeCount.min(64)
            } else {
                0
            };
            for part in 0..parts {
                let mut ask = D3DKMT_QUERYSTATISTICS {
                    Type: D3DKMT_QUERYSTATISTICS_NODE,
                    AdapterLuid: adapter.AdapterLuid,
                    Anonymous: D3DKMT_QUERYSTATISTICS_0 {
                        QueryNode: D3DKMT_QUERYSTATISTICS_QUERY_NODE { NodeId: part },
                    },
                    ..Default::default()
                };
                if answered(&mut ask) {
                    let worked = ask
                        .QueryResult
                        .NodeInformation
                        .GlobalInformation
                        .RunningTime;
                    times.push(worked.max(0) as u64);
                }
            }
            let _ = D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER {
                hAdapter: adapter.hAdapter,
            });
        }
    }
    times
}

#[cfg(not(windows))]
fn running_times() -> Vec<u64> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_busiest_part_counts() {
        let second = 1e7;
        assert_eq!(busiest(&[0, 100], &[2_500_000, 100], second), Some(25.0));
        assert_eq!(busiest(&[0], &[30_000_000], second), Some(100.0));
        // A card was plugged in, and one that started anew.
        assert_eq!(busiest(&[0], &[1, 2], second), None);
        assert_eq!(busiest(&[500], &[0], second), Some(0.0));
        assert_eq!(busiest(&[], &[], second), None);
    }

    #[cfg(windows)]
    #[test]
    fn windows_answers_in_the_same_order() {
        let first = running_times();
        let second = running_times();
        assert_eq!(first.len(), second.len());
        assert!(first.iter().zip(&second).all(|(a, b)| a <= b));
        if let Some(mut load) = GpuLoad::open() {
            std::thread::sleep(std::time::Duration::from_millis(50));
            let busy = load.sample().usage_percent;
            assert!(busy.value().is_some_and(|v| (0.0..=100.0).contains(v)));
        }
    }
}
