//! A short ring where `warp-mouse-to-focus` put the pointer.
//!
//! One shader quad in the colors of the focused window border, only while it is visible.

use std::time::Duration;

use niri_config::{Config, CornerRadius, Gradient, GradientInterpolation};
use smithay::utils::{Logical, Point, Rectangle, Size};

use crate::render_helpers::border::BorderRenderElement;
use crate::utils::get_monotonic_time;

/// Outer radius and thickness, logical pixels.
const RADIUS: f64 = 30.;
const WIDTH: f32 = 7.;
/// Full strength, then fading out.
const HOLD: Duration = Duration::from_millis(150);
const FADE: Duration = Duration::from_millis(250);
/// Warps shorter than this are not worth pointing out.
const MIN_DISTANCE: f64 = 8.;

#[derive(Debug, Default)]
pub struct WarpFlash {
    start: Option<(Point<f64, Logical>, Duration)>,
}

impl WarpFlash {
    /// The pointer was warped between these two global positions.
    pub fn warped(&mut self, from: Point<f64, Logical>, to: Point<f64, Logical>) {
        let delta = to - from;
        if delta.x.hypot(delta.y) >= MIN_DISTANCE {
            self.start = Some((to, get_monotonic_time()));
        }
    }

    pub fn is_ongoing(&self) -> bool {
        self.alpha(get_monotonic_time()).is_some()
    }

    fn alpha(&self, now: Duration) -> Option<f32> {
        let (_, start) = self.start?;
        let elapsed = now.saturating_sub(start);
        if elapsed >= HOLD + FADE {
            return None;
        }
        let fading = elapsed.saturating_sub(HOLD).as_secs_f32() / FADE.as_secs_f32();
        Some(1. - fading)
    }

    /// The ring on an output at `output_geo` (global coordinates), if visible there.
    pub fn render(
        &self,
        config: &Config,
        output_geo: Rectangle<f64, Logical>,
        scale: f64,
    ) -> Option<BorderRenderElement> {
        let alpha = self.alpha(get_monotonic_time())?;
        let (pos, _) = self.start?;
        if !output_geo.contains(pos) {
            return None;
        }

        let border = &config.layout.border;
        let gradient = border.active_gradient.unwrap_or(Gradient {
            from: border.active_color,
            to: border.active_color,
            angle: 180,
            relative_to: Default::default(),
            in_: GradientInterpolation::default(),
        });

        let size = Size::from((RADIUS * 2., RADIUS * 2.));
        let area = Rectangle::from_size(size);
        let location = pos - output_geo.loc - Point::from((RADIUS, RADIUS));
        Some(
            BorderRenderElement::new(
                size,
                area,
                gradient.in_,
                gradient.from,
                gradient.to,
                ((gradient.angle as f32) - 90.).to_radians(),
                area,
                WIDTH,
                CornerRadius::from(RADIUS as f32),
                scale as f32,
                alpha,
            )
            .with_location(location),
        )
    }
}
