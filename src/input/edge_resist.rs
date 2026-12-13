//! Keeps the pointer on its monitor unless it is speeding up towards the edge it would cross,
//! for `cursor { edge-resist { min-accel } }`.
//!
//! Velocity towards that edge is measured over two back-to-back windows ending at the latest
//! motion; the change between them, per second, is the acceleration. The pointer may cross when
//! that is at least `min-accel` (px/s²). Positive means speeding up towards the edge, negative
//! means slowing down, so `-500` lets it cross unless it is losing more than 500 px/s each second.

use std::collections::VecDeque;

/// Length of each of the two windows velocity is compared over.
const WINDOW_US: i64 = 40_000;
const WINDOW_SECS: f64 = 0.04;

#[derive(Debug, Default)]
pub struct EdgeResist {
    /// `(time in microseconds, dx, dy)` for recent motion, oldest first.
    samples: VecDeque<(i64, f64, f64)>,
}

impl EdgeResist {
    /// Records pointer motion of `(dx, dy)` logical pixels at `time_us`.
    pub fn push(&mut self, time_us: u64, dx: f64, dy: f64) {
        let time_us = i64::try_from(time_us).unwrap_or(i64::MAX);
        self.samples.push_back((time_us, dx, dy));
        while let Some(&(t, ..)) = self.samples.front() {
            if time_us - t > 2 * WINDOW_US {
                self.samples.pop_front();
            } else {
                break;
            }
        }
    }

    /// Pixels per second towards `toward` over the `WINDOW_US` ending `back_us` before the newest
    /// sample.
    fn velocity(&self, toward: (f64, f64), back_us: i64) -> f64 {
        let Some(&(now, ..)) = self.samples.back() else {
            return 0.;
        };
        let end = now - back_us;
        let start = end - WINDOW_US;
        let sum: f64 = self
            .samples
            .iter()
            .filter(|&&(t, ..)| t > start && t <= end)
            .map(|&(_, dx, dy)| dx.mul_add(toward.0, dy * toward.1))
            .sum();
        sum / WINDOW_SECS
    }

    /// Acceleration towards `toward` (a unit vector pointing at the edge), in px/s².
    #[must_use]
    pub fn acceleration(&self, toward: (f64, f64)) -> f64 {
        (self.velocity(toward, 0) - self.velocity(toward, WINDOW_US)) / WINDOW_SECS
    }

    /// Whether the pointer may leave its monitor through the edge in direction `toward`.
    #[must_use]
    pub fn may_cross(&self, toward: (f64, f64), min_accel: f64) -> bool {
        self.acceleration(toward) >= min_accel
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RIGHT: (f64, f64) = (1., 0.);
    const LEFT: (f64, f64) = (-1., 0.);

    /// One event per millisecond moving `dx` pixels along x each.
    fn run(dx_per_ms: &[f64]) -> EdgeResist {
        let mut r = EdgeResist::default();
        for (i, dx) in dx_per_ms.iter().enumerate() {
            r.push(i as u64 * 1000, *dx, 0.);
        }
        r
    }

    fn ramp(from: f64, to: f64, ms: usize) -> Vec<f64> {
        (0..ms)
            .map(|i| from + (to - from) * i as f64 / (ms - 1) as f64)
            .collect()
    }

    #[test]
    fn speeding_up_towards_the_edge_has_positive_acceleration() {
        // 0.5 px/ms to 3 px/ms over 80 ms: about 31000 px/s².
        let r = run(&ramp(0.5, 3., 80));
        assert!(r.acceleration(RIGHT) > 10_000.);
        assert!(r.may_cross(RIGHT, 0.));
    }

    #[test]
    fn slowing_down_towards_the_edge_is_held() {
        let r = run(&ramp(3., 0.5, 80));
        assert!(r.acceleration(RIGHT) < -10_000.);
        assert!(!r.may_cross(RIGHT, 0.));
        assert!(!r.may_cross(RIGHT, -500.));
    }

    #[test]
    fn steady_speed_is_zero_and_crosses_at_zero() {
        let r = run(&vec![1.5; 80]);
        assert!(r.acceleration(RIGHT).abs() < 1.);
        assert!(r.may_cross(RIGHT, 0.));
        assert!(r.may_cross(RIGHT, -500.));
        assert!(!r.may_cross(RIGHT, 500.));
    }

    #[test]
    fn a_negative_limit_allows_a_gentle_slowdown() {
        // 2 px/ms to 1.6 px/ms over 80 ms: about -5000 px/s².
        let r = run(&ramp(2., 1.6, 80));
        let a = r.acceleration(RIGHT);
        assert!(a < -3_000. && a > -8_000.);
        assert!(r.may_cross(RIGHT, -10_000.));
        assert!(!r.may_cross(RIGHT, -1_000.));
    }

    #[test]
    fn direction_flips_the_sign() {
        // Speeding up to the right is slowing down for the left edge.
        let r = run(&ramp(0.5, 3., 80));
        assert!(r.acceleration(LEFT) < -10_000.);
        assert!(!r.may_cross(LEFT, 0.));
        // Speeding up to the left crosses the left edge.
        let left: Vec<f64> = ramp(0.5, 3., 80).iter().map(|d| -d).collect();
        assert!(run(&left).may_cross(LEFT, 0.));
    }

    #[test]
    fn only_motion_towards_the_edge_counts() {
        // Speeding up along y while drifting steadily right: x acceleration is about zero.
        let mut r = EdgeResist::default();
        for i in 0..80u64 {
            r.push(i * 1000, 1., 0.5 + i as f64 * 0.03);
        }
        assert!(r.acceleration(RIGHT).abs() < 1.);
        assert!(r.acceleration((0., 1.)) > 10_000.);
    }

    #[test]
    fn nothing_recorded_is_zero() {
        assert_eq!(EdgeResist::default().acceleration(RIGHT), 0.);
    }
}
