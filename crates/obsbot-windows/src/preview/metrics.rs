use std::collections::VecDeque;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Default)]
pub struct LatestSlot<T> {
    value: Option<T>,
    dropped: u64,
}

impl<T> LatestSlot<T> {
    pub fn new() -> Self {
        LatestSlot {
            value: None,
            dropped: 0,
        }
    }

    pub fn replace(&mut self, value: T) -> bool {
        let replaced = self.value.replace(value).is_some();
        if replaced {
            self.dropped += 1;
        }
        replaced
    }

    pub fn take(&mut self) -> Option<T> {
        self.value.take()
    }

    pub fn peek(&self) -> Option<&T> {
        self.value.as_ref()
    }

    pub fn dropped(&self) -> u64 {
        self.dropped
    }
}

pub(crate) fn measured_fps(times: &VecDeque<Instant>, now: Instant, window: Duration) -> f64 {
    let mut samples: Vec<Instant> = times
        .iter()
        .copied()
        .filter(|at| {
            now.checked_duration_since(*at)
                .is_none_or(|age| age <= window)
        })
        .collect();
    if samples.len() < 2 {
        return 0.0;
    }
    samples.sort_unstable();
    let elapsed = samples
        .last()
        .unwrap()
        .checked_duration_since(*samples.first().unwrap())
        .unwrap_or(Duration::ZERO)
        .as_secs_f64();
    if elapsed <= 0.0 {
        return 0.0;
    }
    (samples.len() - 1) as f64 / elapsed
}
