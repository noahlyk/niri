//! A short ring where the compositor put the pointer (`cursor { warp-ring }`).
//!
//! One shader quad, in the focused window border's colors unless set, only while visible.

use std::time::Duration;

use niri_config::misc::WarpRing;
use niri_config::{Config, CornerRadius, Gradient, GradientInterpolation};
use smithay::utils::{Logical, Point, Rectangle, Size};

use crate::render_helpers::border::BorderRenderElement;
use crate::utils::get_monotonic_time;

/// Warps shorter than this are not worth pointing out.
const MIN_DISTANCE: f64 = 8.;

#[derive(Debug, Default)]
pub struct WarpFlash {
    start: Option<Flash>,
}

#[derive(Debug, Clone, Copy)]
struct Flash {
    pos: Point<f64, Logical>,
    at: Duration,
    /// Full strength, then fading out.
    hold: Duration,
    fade: Duration,
}

impl WarpFlash {
    /// The pointer was warped between these two global positions.
    pub fn warped(&mut self, ring: &WarpRing, from: Point<f64, Logical>, to: Point<f64, Logical>) {
        let delta = to - from;
        if !ring.off && delta.x.hypot(delta.y) >= MIN_DISTANCE {
            self.start = Some(Flash {
                pos: to,
                at: get_monotonic_time(),
                hold: Duration::from_millis(ring.hold_ms.into()),
                fade: Duration::from_millis(ring.fade_ms.into()),
            });
        }
    }

    pub fn is_ongoing(&self) -> bool {
        self.alpha(get_monotonic_time()).is_some()
    }

    fn alpha(&self, now: Duration) -> Option<f32> {
        let flash = self.start?;
        let elapsed = now.saturating_sub(flash.at);
        if elapsed >= flash.hold + flash.fade {
            return None;
        }
        if elapsed <= flash.hold {
            return Some(1.);
        }
        Some(1. - (elapsed - flash.hold).as_secs_f32() / flash.fade.as_secs_f32())
    }

    /// The ring on an output at `output_geo` (global coordinates), if visible there.
    pub fn render(
        &self,
        config: &Config,
        output_geo: Rectangle<f64, Logical>,
        scale: f64,
    ) -> Option<BorderRenderElement> {
        let alpha = self.alpha(get_monotonic_time())?;
        let pos = self.start?.pos;
        if !output_geo.contains(pos) {
            return None;
        }

        let ring = &config.cursor.warp_ring;
        let border = &config.layout.border;
        let border_gradient = ring.color.is_none().then_some(border.active_gradient);
        let color = ring.color.unwrap_or(border.active_color);
        let gradient = border_gradient.flatten().unwrap_or(Gradient {
            from: color,
            to: color,
            angle: 180,
            relative_to: Default::default(),
            in_: GradientInterpolation::default(),
        });

        let radius = ring.radius;
        let size = Size::from((radius * 2., radius * 2.));
        let area = Rectangle::from_size(size);
        let location = pos - output_geo.loc - Point::from((radius, radius));
        Some(
            BorderRenderElement::new(
                size,
                area,
                gradient.in_,
                gradient.from,
                gradient.to,
                ((gradient.angle as f32) - 90.).to_radians(),
                area,
                ring.width.min(radius) as f32,
                CornerRadius::from(radius as f32),
                scale as f32,
                alpha,
            )
            .with_location(location),
        )
    }
}
