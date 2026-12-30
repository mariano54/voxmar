//! What a slow tick was doing. A tick that takes several ticks' time holds the world up for
//! everyone: creatures stand still, blocks come back, doors answer late. The players who
//! report it can only say "it froze", so the server times each part of a tick and names the
//! longest in its log when one was slow enough to notice.

use std::time::{Duration, Instant};

/// A pass of the server's loop longer than this is told of: five ticks, when what a player
/// does is visibly answered late.
const SLOW: Duration = Duration::from_millis(250);
/// At most one line in this long, however slow the server.
const TOLD_EVERY: Duration = Duration::from_secs(10);

pub(crate) struct Laps {
    began: Instant,
    last: Instant,
    longest: (&'static str, Duration),
    told: Option<Instant>,
}

impl Default for Laps {
    fn default() -> Self {
        let now = Instant::now();
        Self { began: now, last: now, longest: ("", Duration::ZERO), told: None }
    }
}

impl Laps {
    /// A pass of the loop begins.
    pub fn begin(&mut self) {
        (self.began, self.longest) = (Instant::now(), ("", Duration::ZERO));
        self.last = self.began;
    }

    /// What was done since the last mark (or the beginning) was `part`.
    pub fn mark(&mut self, part: &'static str) {
        let now = Instant::now();
        self.lap(part, now);
    }

    fn lap(&mut self, part: &'static str, now: Instant) {
        let took = now.saturating_duration_since(self.last);
        self.last = now;
        if took > self.longest.1 {
            self.longest = (part, took);
        }
    }

    /// The pass ends: what to say of it, if it was slow and nothing was said lately.
    pub fn end(&mut self) -> Option<String> {
        self.ended(Instant::now())
    }

    fn ended(&mut self, now: Instant) -> Option<String> {
        let took = now.saturating_duration_since(self.began);
        if took < SLOW || self.told.is_some_and(|at| now.saturating_duration_since(at) < TOLD_EVERY) {
            return None;
        }
        self.told = Some(now);
        let (part, longest) = self.longest;
        Some(format!("a tick took {} ms, {} of them on {part}", took.as_millis(), longest.as_millis()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slow_tick_names_its_longest_part_and_is_told_of_once_in_a_while() {
        let mut laps = Laps::default();
        let start = laps.began;
        let ms = |ms: u64| start + Duration::from_millis(ms);
        laps.lap("messages", ms(20));
        laps.lap("villagers", ms(320));
        laps.lap("streaming", ms(330));
        assert_eq!(laps.ended(ms(331)).as_deref(), Some("a tick took 331 ms, 300 of them on villagers"));
        assert_eq!(laps.ended(ms(400)), None, "just said");
        assert!(laps.ended(ms(331) + TOLD_EVERY).is_some());
        let mut quick = Laps::default();
        let start = quick.began;
        quick.lap("messages", start + Duration::from_millis(30));
        assert_eq!(quick.ended(start + Duration::from_millis(49)), None, "a tick in time");
    }
}
