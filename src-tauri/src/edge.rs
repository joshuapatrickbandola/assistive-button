//! Screen-edge rules in physical pixels: where a bump may appear. No window
//! calls, so all of it is testable.

use serde::{Deserialize, Serialize};

/// How close to the edge the cursor must be, in logical pixels.
const ZONE: f64 = 2.0;
/// Excluded length at each end of an edge, in logical pixels, which leaves hot
/// corners, Start and close buttons alone.
pub const CORNER: f64 = 40.0;

pub type Point = (i32, i32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub fn contains(&self, (x, y): Point) -> bool {
        x >= self.x && x < self.x + self.width && y >= self.y && y < self.y + self.height
    }

    /// The closest point inside this rectangle.
    pub fn clamp(&self, (x, y): Point) -> Point {
        (
            x.clamp(self.x, self.x + self.width - 1),
            y.clamp(self.y, self.y + self.height - 1),
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Edge {
    Left,
    Right,
    Top,
    Bottom,
}

impl Edge {
    pub const ALL: [Edge; 4] = [Edge::Left, Edge::Right, Edge::Top, Edge::Bottom];

    /// Unit vector pointing from this edge into the screen.
    pub fn inward(self) -> (i32, i32) {
        match self {
            Edge::Left => (1, 0),
            Edge::Right => (-1, 0),
            Edge::Top => (0, 1),
            Edge::Bottom => (0, -1),
        }
    }

    fn is_vertical(self) -> bool {
        matches!(self, Edge::Left | Edge::Right)
    }

    /// The coordinate of `point` that runs along this edge.
    pub fn along(self, point: Point) -> i32 {
        if self.is_vertical() { point.1 } else { point.0 }
    }

    /// Distance of `point` from this edge of `bounds`, positive inwards.
    pub fn depth(self, bounds: Rect, (x, y): Point) -> i32 {
        match self {
            Edge::Left => x - bounds.x,
            Edge::Right => bounds.x + bounds.width - x,
            Edge::Top => y - bounds.y,
            Edge::Bottom => bounds.y + bounds.height - y,
        }
    }

    /// The point `depth` pixels in from this edge, at `along`.
    pub fn point(self, bounds: Rect, along: i32, depth: i32) -> Point {
        match self {
            Edge::Left => (bounds.x + depth, along),
            Edge::Right => (bounds.x + bounds.width - depth, along),
            Edge::Top => (along, bounds.y + depth),
            Edge::Bottom => (along, bounds.y + bounds.height - depth),
        }
    }

    /// First and last allowed positions along this edge, `margin` from each end.
    pub fn span(self, bounds: Rect, margin: i32) -> (i32, i32) {
        let (start, length) = if self.is_vertical() {
            (bounds.y, bounds.height)
        } else {
            (bounds.x, bounds.width)
        };
        let margin = margin.min((length - 1) / 2);
        (start + margin, start + length - 1 - margin)
    }
}

/// `Auto` is enabled unless the taskbar is on that edge. `AbsorbOnly` never
/// shows a bump, but the button can still go into that edge.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EdgeMode {
    #[default]
    Auto,
    On,
    #[serde(rename = "absorb-only")]
    AbsorbOnly,
    Off,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
pub struct EdgeModes {
    pub left: EdgeMode,
    pub right: EdgeMode,
    pub top: EdgeMode,
    pub bottom: EdgeMode,
}

impl EdgeModes {
    fn get(&self, edge: Edge) -> EdgeMode {
        match edge {
            Edge::Left => self.left,
            Edge::Right => self.right,
            Edge::Top => self.top,
            Edge::Bottom => self.bottom,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Monitor {
    pub bounds: Rect,
    /// The part not reserved by the taskbar.
    pub work_area: Rect,
    pub scale: f64,
    /// Edges that hold a taskbar, including an auto-hidden one.
    pub taskbar: Vec<Edge>,
}

impl Monitor {
    /// A logical length in this monitor's physical pixels.
    pub fn px(&self, logical: f64) -> i32 {
        (logical * self.scale).round() as i32
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hit {
    pub monitor: usize,
    pub edge: Edge,
    /// Screen coordinate along the edge.
    pub along: i32,
}

/// The monitor containing `point`, or else the closest one.
pub fn monitor_at(monitors: &[Monitor], point: Point) -> Option<usize> {
    (0..monitors.len()).min_by_key(|&index| {
        let (x, y) = monitors[index].bounds.clamp(point);
        i64::from(x - point.0).pow(2) + i64::from(y - point.1).pow(2)
    })
}

/// True where another monitor lies just past the edge, so the cursor can cross.
fn is_shared(monitors: &[Monitor], index: usize, edge: Edge, along: i32) -> bool {
    // `point` puts the right and bottom edges one past the last pixel.
    let outside = match edge {
        Edge::Left | Edge::Top => -1,
        Edge::Right | Edge::Bottom => 0,
    };
    let beyond = edge.point(monitors[index].bounds, along, outside);
    monitors
        .iter()
        .enumerate()
        .any(|(other, monitor)| other != index && monitor.bounds.contains(beyond))
}

/// Whether the button may come out of, or go into, this spot.
pub fn is_usable(
    monitors: &[Monitor],
    modes: EdgeModes,
    index: usize,
    edge: Edge,
    along: i32,
) -> bool {
    let enabled = match modes.get(edge) {
        EdgeMode::On | EdgeMode::AbsorbOnly => true,
        EdgeMode::Off => false,
        EdgeMode::Auto => !monitors[index].taskbar.contains(&edge),
    };
    enabled && !is_shared(monitors, index, edge, along)
}

/// Whether a bump may grow out of this edge.
fn has_bump(modes: EdgeModes, edge: Edge) -> bool {
    modes.get(edge) != EdgeMode::AbsorbOnly
}

/// The edge zone under the cursor, if a bump may appear there.
pub fn detect(monitors: &[Monitor], modes: EdgeModes, cursor: Point) -> Option<Hit> {
    let index = monitor_at(monitors, cursor)?;
    let monitor = &monitors[index];
    // A mouse hook can report positions just past the screen when pushing on it.
    let cursor = monitor.bounds.clamp(cursor);
    let zone = monitor.px(ZONE).max(1);
    Edge::ALL.into_iter().find_map(|edge| {
        // The last pixel row is at depth 1 on the right and bottom edges.
        let first = match edge {
            Edge::Left | Edge::Top => 0,
            Edge::Right | Edge::Bottom => 1,
        };
        let along = edge.along(cursor);
        let (start, end) = edge.span(monitor.bounds, monitor.px(CORNER));
        let inside = edge.depth(monitor.bounds, cursor) - first < zone
            && (start..=end).contains(&along)
            && has_bump(modes, edge)
            && is_usable(monitors, modes, index, edge, along);
        inside.then_some(Hit {
            monitor: index,
            edge,
            along,
        })
    })
}

/// The closest usable edge to `point` on its monitor.
pub fn nearest_edge(monitors: &[Monitor], modes: EdgeModes, point: Point) -> Option<(usize, Edge)> {
    let index = monitor_at(monitors, point)?;
    let bounds = monitors[index].bounds;
    Edge::ALL
        .into_iter()
        .filter(|&edge| is_usable(monitors, modes, index, edge, edge.along(point)))
        .min_by_key(|edge| edge.depth(bounds, point))
        .map(|edge| (index, edge))
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn monitor(x: i32, y: i32, width: i32, height: i32) -> Monitor {
        let bounds = Rect {
            x,
            y,
            width,
            height,
        };
        Monitor {
            bounds,
            work_area: bounds,
            scale: 1.0,
            taskbar: vec![],
        }
    }

    fn primary() -> Monitor {
        Monitor {
            taskbar: vec![Edge::Bottom],
            ..monitor(0, 0, 1920, 1080)
        }
    }

    fn edge_at(monitors: &[Monitor], point: Point) -> Option<Edge> {
        detect(monitors, EdgeModes::default(), point).map(|hit| hit.edge)
    }

    #[test]
    fn detects_the_outermost_pixels_only() {
        let m = [monitor(0, 0, 1920, 1080)];
        assert_eq!(edge_at(&m, (0, 500)), Some(Edge::Left));
        assert_eq!(edge_at(&m, (1, 500)), Some(Edge::Left));
        assert_eq!(edge_at(&m, (2, 500)), None);
        assert_eq!(edge_at(&m, (1919, 500)), Some(Edge::Right));
        assert_eq!(edge_at(&m, (1918, 500)), Some(Edge::Right));
        assert_eq!(edge_at(&m, (1917, 500)), None);
        assert_eq!(edge_at(&m, (900, 0)), Some(Edge::Top));
        assert_eq!(edge_at(&m, (900, 1079)), Some(Edge::Bottom));
        // Reported past the screen while pushing against it.
        assert_eq!(edge_at(&m, (-7, 500)), Some(Edge::Left));
    }

    #[test]
    fn ignores_corners() {
        let m = [monitor(0, 0, 1920, 1080)];
        for corner in [
            (0, 0),
            (0, 39),
            (39, 0),
            (1919, 0),
            (1919, 1079),
            (1880, 1079),
        ] {
            assert_eq!(edge_at(&m, corner), None, "{corner:?}");
        }
        assert_eq!(edge_at(&m, (0, 40)), Some(Edge::Left));
    }

    #[test]
    fn taskbar_edge_is_off_unless_forced_on() {
        let m = [primary()];
        assert_eq!(edge_at(&m, (900, 1079)), None);
        let on = EdgeModes {
            bottom: EdgeMode::On,
            ..EdgeModes::default()
        };
        assert!(detect(&m, on, (900, 1079)).is_some());
        let off = EdgeModes {
            left: EdgeMode::Off,
            ..EdgeModes::default()
        };
        assert!(detect(&m, off, (0, 500)).is_none());
    }

    #[test]
    fn absorb_only_edge_takes_the_button_but_shows_no_bump() {
        let m = [monitor(0, 0, 1920, 1080)];
        let modes = EdgeModes {
            right: EdgeMode::AbsorbOnly,
            ..EdgeModes::default()
        };
        assert!(detect(&m, modes, (1919, 500)).is_none());
        assert!(detect(&m, modes, (0, 500)).is_some());
        assert_eq!(nearest_edge(&m, modes, (1850, 500)), Some((0, Edge::Right)));
    }

    #[test]
    fn shared_edges_are_skipped_only_where_monitors_meet() {
        // The second monitor is shorter and offset, to the right of the first.
        let m = [monitor(0, 0, 1920, 1080), monitor(1920, 200, 1280, 600)];
        assert_eq!(edge_at(&m, (1919, 500)), None);
        assert_eq!(edge_at(&m, (1920, 500)), None);
        assert_eq!(edge_at(&m, (1919, 100)), Some(Edge::Right));
        assert_eq!(edge_at(&m, (1919, 900)), Some(Edge::Right));
        assert_eq!(edge_at(&m, (3199, 500)), Some(Edge::Right));
    }

    #[test]
    fn zones_and_corners_scale_with_dpi() {
        let m = [Monitor {
            scale: 1.5,
            ..monitor(-2560, 0, 2560, 1440)
        }];
        assert_eq!(edge_at(&m, (-2558, 500)), Some(Edge::Left));
        assert_eq!(edge_at(&m, (-2557, 500)), None);
        assert_eq!(edge_at(&m, (-2560, 59)), None);
        assert_eq!(edge_at(&m, (-2560, 60)), Some(Edge::Left));
    }

    #[test]
    fn nearest_edge_skips_unusable_ones() {
        let m = [primary()];
        let near_bottom = (400, 1000);
        assert_eq!(
            nearest_edge(&m, EdgeModes::default(), near_bottom),
            Some((0, Edge::Left))
        );
    }
}
