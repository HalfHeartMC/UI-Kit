use std::time::{Duration, Instant};

pub trait Clock {
    fn now(&self) -> Duration;
}

pub struct RealClock {
    start: Instant,
}

impl Default for RealClock {
    fn default() -> Self {
        RealClock {
            start: Instant::now(),
        }
    }
}

impl Clock for RealClock {
    fn now(&self) -> Duration {
        self.start.elapsed()
    }
}

pub struct FixedStepClock {
    step: Duration,
    now: Duration,
}

impl FixedStepClock {
    pub fn new(step: Duration) -> FixedStepClock {
        FixedStepClock {
            step,
            now: Duration::ZERO,
        }
    }

    pub fn tick(&mut self) {
        self.now = self.now.saturating_add(self.step);
    }
}

impl Clock for FixedStepClock {
    fn now(&self) -> Duration {
        self.now
    }
}

pub struct ReplayClock {
    times: Vec<Duration>,
    index: usize,
}

impl ReplayClock {
    pub fn new(times: Vec<Duration>) -> ReplayClock {
        ReplayClock { times, index: 0 }
    }

    pub fn tick(&mut self) {
        self.index = (self.index + 1).min(self.times.len().saturating_sub(1));
    }
}

impl Clock for ReplayClock {
    fn now(&self) -> Duration {
        self.times.get(self.index).copied().unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_and_replay_clocks_are_repeatable() {
        let mut fixed = FixedStepClock::new(Duration::from_millis(16));
        fixed.tick();
        fixed.tick();
        assert_eq!(fixed.now(), Duration::from_millis(32));

        let mut replay = ReplayClock::new(vec![Duration::ZERO, Duration::from_millis(5)]);
        replay.tick();
        replay.tick();
        assert_eq!(replay.now(), Duration::from_millis(5));
        assert_eq!(ReplayClock::new(Vec::new()).now(), Duration::ZERO);
    }
}
