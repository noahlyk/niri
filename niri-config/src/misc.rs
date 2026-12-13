use crate::appearance::{Color, WorkspaceShadow, WorkspaceShadowPart, DEFAULT_BACKDROP_COLOR};
use crate::utils::{Flag, MergeWith};
use crate::FloatOrInt;

#[derive(knuffel::Decode, Debug, Clone, PartialEq, Eq)]
pub struct SpawnAtStartup {
    #[knuffel(arguments)]
    pub command: Vec<String>,
}

#[derive(knuffel::Decode, Debug, Clone, PartialEq, Eq)]
pub struct SpawnShAtStartup {
    #[knuffel(argument)]
    pub command: String,
}

#[derive(Debug, PartialEq)]
pub struct Cursor {
    pub xcursor_theme: String,
    pub xcursor_size: u8,
    pub hide_when_typing: bool,
    pub hide_after_inactive_ms: Option<u32>,
    /// The ring drawn where the compositor moves the pointer.
    pub warp_ring: WarpRing,
    /// Holds the pointer on its monitor unless it is moving fast enough to leave.
    pub edge_resist: EdgeResist,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EdgeResist {
    pub on: bool,
    /// Acceleration towards the edge, in px/s²; at least this crosses to another monitor.
    /// Negative allows some slowing down.
    pub min_accel: f64,
}

impl Default for EdgeResist {
    fn default() -> Self {
        Self {
            on: false,
            min_accel: 0.,
        }
    }
}

#[derive(knuffel::Decode, Debug, PartialEq)]
pub struct EdgeResistPart {
    #[knuffel(child)]
    pub off: bool,
    #[knuffel(child, unwrap(argument))]
    pub min_accel: Option<FloatOrInt<-10000000, 10000000>>,
}

impl MergeWith<EdgeResistPart> for EdgeResist {
    fn merge_with(&mut self, part: &EdgeResistPart) {
        // Writing the block turns it on, unless it says `off`.
        self.on = !part.off;
        if let Some(min_accel) = part.min_accel {
            self.min_accel = min_accel.0;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WarpRing {
    pub off: bool,
    /// Defaults to the focused window border's color or gradient.
    pub color: Option<Color>,
    pub radius: f64,
    pub width: f64,
    pub hold_ms: u32,
    pub fade_ms: u32,
    /// Shorter jumps than this get no ring.
    pub min_distance: f64,
}

impl Default for WarpRing {
    fn default() -> Self {
        Self {
            off: false,
            color: None,
            radius: 30.,
            width: 7.,
            hold_ms: 150,
            fade_ms: 250,
            min_distance: 8.,
        }
    }
}

#[derive(knuffel::Decode, Debug, PartialEq)]
pub struct WarpRingPart {
    #[knuffel(child)]
    pub off: bool,
    #[knuffel(child)]
    pub color: Option<Color>,
    #[knuffel(child, unwrap(argument))]
    pub radius: Option<FloatOrInt<1, 1000>>,
    #[knuffel(child, unwrap(argument))]
    pub width: Option<FloatOrInt<1, 1000>>,
    #[knuffel(child, unwrap(argument))]
    pub hold_ms: Option<u32>,
    #[knuffel(child, unwrap(argument))]
    pub fade_ms: Option<u32>,
    #[knuffel(child, unwrap(argument))]
    pub min_distance: Option<FloatOrInt<0, 100000>>,
}

impl MergeWith<WarpRingPart> for WarpRing {
    fn merge_with(&mut self, part: &WarpRingPart) {
        // A later block without `off` turns the ring back on, like other sections.
        self.off = part.off;
        if let Some(color) = part.color {
            self.color = Some(color);
        }
        if let Some(radius) = part.radius {
            self.radius = radius.0;
        }
        if let Some(width) = part.width {
            self.width = width.0;
        }
        if let Some(min_distance) = part.min_distance {
            self.min_distance = min_distance.0;
        }
        merge_clone!((self, part), hold_ms, fade_ms);
    }
}

impl Default for Cursor {
    fn default() -> Self {
        Self {
            xcursor_theme: String::from("default"),
            xcursor_size: 24,
            hide_when_typing: false,
            hide_after_inactive_ms: None,
            warp_ring: WarpRing::default(),
            edge_resist: EdgeResist::default(),
        }
    }
}

#[derive(knuffel::Decode, Debug, PartialEq)]
pub struct CursorPart {
    #[knuffel(child, unwrap(argument))]
    pub xcursor_theme: Option<String>,
    #[knuffel(child, unwrap(argument))]
    pub xcursor_size: Option<u8>,
    #[knuffel(child)]
    pub hide_when_typing: Option<Flag>,
    #[knuffel(child, unwrap(argument))]
    pub hide_after_inactive_ms: Option<u32>,
    #[knuffel(child)]
    pub warp_ring: Option<WarpRingPart>,
    #[knuffel(child)]
    pub edge_resist: Option<EdgeResistPart>,
}

impl MergeWith<CursorPart> for Cursor {
    fn merge_with(&mut self, part: &CursorPart) {
        merge_clone!((self, part), xcursor_theme, xcursor_size);
        merge!((self, part), hide_when_typing, warp_ring, edge_resist);
        merge_clone_opt!((self, part), hide_after_inactive_ms);
    }
}

#[derive(knuffel::Decode, Debug, Clone, PartialEq)]
pub struct ScreenshotPath(#[knuffel(argument)] pub Option<String>);

impl Default for ScreenshotPath {
    fn default() -> Self {
        Self(Some(String::from(
            "~/Pictures/Screenshots/Screenshot from %Y-%m-%d %H-%M-%S.png",
        )))
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct HotkeyOverlay {
    pub skip_at_startup: bool,
    pub hide_not_bound: bool,
}

#[derive(knuffel::Decode, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct HotkeyOverlayPart {
    #[knuffel(child)]
    pub skip_at_startup: Option<Flag>,
    #[knuffel(child)]
    pub hide_not_bound: Option<Flag>,
}

impl MergeWith<HotkeyOverlayPart> for HotkeyOverlay {
    fn merge_with(&mut self, part: &HotkeyOverlayPart) {
        merge!((self, part), skip_at_startup, hide_not_bound);
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ConfigNotification {
    pub disable_failed: bool,
}

#[derive(knuffel::Decode, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ConfigNotificationPart {
    #[knuffel(child)]
    pub disable_failed: Option<Flag>,
}

impl MergeWith<ConfigNotificationPart> for ConfigNotification {
    fn merge_with(&mut self, part: &ConfigNotificationPart) {
        merge!((self, part), disable_failed);
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Clipboard {
    pub disable_primary: bool,
}

#[derive(knuffel::Decode, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ClipboardPart {
    #[knuffel(child)]
    pub disable_primary: Option<Flag>,
}

impl MergeWith<ClipboardPart> for Clipboard {
    fn merge_with(&mut self, part: &ClipboardPart) {
        merge!((self, part), disable_primary);
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Overview {
    pub zoom: f64,
    pub backdrop_color: Color,
    pub workspace_shadow: WorkspaceShadow,
    /// Keep the overview open when a new window takes the focus.
    pub stay_open_on_window_open: bool,
}

impl Default for Overview {
    fn default() -> Self {
        Self {
            zoom: 0.5,
            backdrop_color: DEFAULT_BACKDROP_COLOR,
            workspace_shadow: WorkspaceShadow::default(),
            stay_open_on_window_open: false,
        }
    }
}

#[derive(knuffel::Decode, Debug, Clone, Copy, PartialEq)]
pub struct OverviewPart {
    #[knuffel(child, unwrap(argument))]
    pub zoom: Option<FloatOrInt<0, 1>>,
    #[knuffel(child)]
    pub backdrop_color: Option<Color>,
    #[knuffel(child)]
    pub workspace_shadow: Option<WorkspaceShadowPart>,
    #[knuffel(child)]
    pub stay_open_on_window_open: Option<Flag>,
}

impl MergeWith<OverviewPart> for Overview {
    fn merge_with(&mut self, part: &OverviewPart) {
        merge!(
            (self, part),
            zoom,
            workspace_shadow,
            stay_open_on_window_open
        );
        merge_clone!((self, part), backdrop_color);
    }
}

#[derive(knuffel::Decode, Debug, Default, Clone, PartialEq, Eq)]
pub struct Environment(#[knuffel(children)] pub Vec<EnvironmentVariable>);

#[derive(knuffel::Decode, Debug, Clone, PartialEq, Eq)]
pub struct EnvironmentVariable {
    #[knuffel(node_name)]
    pub name: String,
    #[knuffel(argument)]
    pub value: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XwaylandSatellite {
    pub off: bool,
    pub path: String,
}

impl Default for XwaylandSatellite {
    fn default() -> Self {
        Self {
            off: false,
            path: String::from("xwayland-satellite"),
        }
    }
}

#[derive(knuffel::Decode, Debug, Clone, PartialEq, Eq)]
pub struct XwaylandSatellitePart {
    #[knuffel(child)]
    pub off: bool,
    #[knuffel(child)]
    pub on: bool,
    #[knuffel(child, unwrap(argument))]
    pub path: Option<String>,
}

impl MergeWith<XwaylandSatellitePart> for XwaylandSatellite {
    fn merge_with(&mut self, part: &XwaylandSatellitePart) {
        self.off |= part.off;
        if part.on {
            self.off = false;
        }

        merge_clone!((self, part), path);
    }
}
