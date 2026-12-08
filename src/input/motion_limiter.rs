//! Delivers pointer motion at most so often, for windows with `max-pointer-rate`.
//!
//! Nothing is dropped: motion arriving inside the interval is added up and delivered as one.

use std::time::Duration;

use smithay::backend::input::InputTime;
use smithay::utils::{Logical, Point};

#[derive(Debug, Clone, Copy)]
pub struct Motion {
    pub delta: Point<f64, Logical>,
    pub delta_unaccel: Point<f64, Logical>,
    /// Time of the latest event that went into this motion.
    pub time: InputTime,
}

#[derive(Debug, Default)]
pub struct MotionLimiter {
    pending: Option<Motion>,
    delivered_at: Option<Duration>,
}

impl MotionLimiter {
    /// Adds `motion` and returns what should be delivered now, if anything.
    pub fn push(
        &mut self,
        mut motion: Motion,
        now: Duration,
        interval: Option<Duration>,
    ) -> Option<Motion> {
        if let Some(held) = self.pending.take() {
            motion.delta += held.delta;
            motion.delta_unaccel += held.delta_unaccel;
        }
        if self.wait(now, interval).is_zero() {
            self.delivered_at = interval.map(|_| now);
            Some(motion)
        } else {
            self.pending = Some(motion);
            None
        }
    }

    /// How long until the next delivery is allowed.
    pub fn wait(&self, now: Duration, interval: Option<Duration>) -> Duration {
        match (self.delivered_at, interval) {
            (Some(last), Some(interval)) => interval.saturating_sub(now.saturating_sub(last)),
            _ => Duration::ZERO,
        }
    }

    /// Takes whatever is being held back, to deliver it right away.
    pub fn flush(&mut self, now: Duration) -> Option<Motion> {
        let motion = self.pending.take()?;
        self.delivered_at = Some(now);
        Some(motion)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn motion(x: f64) -> Motion {
        Motion {
            delta: Point::from((x, -x)),
            delta_unaccel: Point::from((x * 2., 0.)),
            time: InputTime::now(),
        }
    }

    #[test]
    fn nothing_is_lost_when_limited() {
        let ms = Duration::from_millis;
        let interval = Some(ms(1));
        let mut limiter = MotionLimiter::default();
        let mut total = Point::<f64, Logical>::default();
        let mut deliveries = 0;

        // Sixteen events 125 µs apart: an 8 kHz mouse for 2 ms.
        for i in 0..16 {
            let now = ms(100) + Duration::from_micros(125 * i);
            if let Some(m) = limiter.push(motion(0.25), now, interval) {
                total += m.delta;
                deliveries += 1;
            }
        }
        if let Some(m) = limiter.flush(ms(103)) {
            total += m.delta;
            deliveries += 1;
        }

        assert_eq!(total, Point::from((4., -4.)));
        assert_eq!(deliveries, 3);
    }

    #[test]
    fn unlimited_passes_every_event_through() {
        let mut limiter = MotionLimiter::default();
        for _ in 0..3 {
            let m = limiter.push(motion(1.), Duration::from_secs(1), None);
            assert_eq!(m.unwrap().delta, Point::from((1., -1.)));
        }
        assert!(limiter.flush(Duration::from_secs(1)).is_none());
    }
}
