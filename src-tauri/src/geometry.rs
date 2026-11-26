//! Pure edge-snapping math in physical pixels. No window calls, so it is testable.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub fn center(&self) -> (i32, i32) {
        (self.x + self.width / 2, self.y + self.height / 2)
    }

    /// Squared distance from a point to this rectangle; zero when inside.
    fn distance_squared(&self, (px, py): (i32, i32)) -> i64 {
        let dx = (self.x - px).max(px - (self.x + self.width - 1)).max(0) as i64;
        let dy = (self.y - py).max(py - (self.y + self.height - 1)).max(0) as i64;
        dx * dx + dy * dy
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

/// Index of the area containing `point`, or else the closest one.
pub fn closest_area(areas: &[Rect], point: (i32, i32)) -> Option<usize> {
    (0..areas.len()).min_by_key(|&i| areas[i].distance_squared(point))
}

pub fn nearest_edge(window: Rect, area: Rect) -> Edge {
    let (cx, cy) = window.center();
    [
        (cx - area.x, Edge::Left),
        (area.x + area.width - cx, Edge::Right),
        (cy - area.y, Edge::Top),
        (area.y + area.height - cy, Edge::Bottom),
    ]
    .into_iter()
    .min_by_key(|(distance, _)| *distance)
    .map(|(_, edge)| edge)
    .unwrap_or(Edge::Right)
}

/// Start and length of the track the window can slide along on `edge`.
fn track(size: (i32, i32), area: Rect, edge: Edge, inset: i32) -> (i32, i32) {
    let (start, length, own) = match edge {
        Edge::Left | Edge::Right => (area.y, area.height, size.1),
        Edge::Top | Edge::Bottom => (area.x, area.width, size.0),
    };
    (start + inset, (length - own - 2 * inset).max(0))
}

/// Position along `edge` as a 0..=1 ratio, so it survives resolution changes.
pub fn ratio_along(window: Rect, area: Rect, edge: Edge, inset: i32) -> f64 {
    let (start, length) = track((window.width, window.height), area, edge, inset);
    if length == 0 {
        return 0.0;
    }
    let position = match edge {
        Edge::Left | Edge::Right => window.y,
        Edge::Top | Edge::Bottom => window.x,
    };
    (f64::from(position - start) / f64::from(length)).clamp(0.0, 1.0)
}

/// Top-left corner of a window docked `inset` pixels inside `edge`.
pub fn docked(size: (i32, i32), area: Rect, edge: Edge, ratio: f64, inset: i32) -> (i32, i32) {
    let (start, length) = track(size, area, edge, inset);
    let along = start + (ratio.clamp(0.0, 1.0) * f64::from(length)).round() as i32;
    match edge {
        Edge::Left => (area.x + inset, along),
        Edge::Right => (area.x + area.width - size.0 - inset, along),
        Edge::Top => (along, area.y + inset),
        Edge::Bottom => (along, area.y + area.height - size.1 - inset),
    }
}

/// Like [`docked`], but with the window's centre on the edge, so half is outside.
pub fn tucked(size: (i32, i32), area: Rect, edge: Edge, ratio: f64, inset: i32) -> (i32, i32) {
    let (x, y) = docked(size, area, edge, ratio, inset);
    match edge {
        Edge::Left => (area.x - size.0 / 2, y),
        Edge::Right => (area.x + area.width - size.0 / 2, y),
        Edge::Top => (x, area.y - size.1 / 2),
        Edge::Bottom => (x, area.y + area.height - size.1 / 2),
    }
}

/// The part of `window` inside `area`, relative to the window's top-left corner.
pub fn visible_part(window: Rect, area: Rect) -> Rect {
    let left = (area.x - window.x).clamp(0, window.width);
    let top = (area.y - window.y).clamp(0, window.height);
    let right = (area.x + area.width - window.x).clamp(0, window.width);
    let bottom = (area.y + area.height - window.y).clamp(0, window.height);
    Rect {
        x: left,
        y: top,
        width: right - left,
        height: bottom - top,
    }
}

pub fn ease_out_cubic(t: f64) -> f64 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Rect = Rect {
        x: 0,
        y: 0,
        width: 1920,
        height: 1032,
    };

    fn window(x: i32, y: i32) -> Rect {
        Rect {
            x,
            y,
            width: 48,
            height: 48,
        }
    }

    #[test]
    fn picks_each_nearest_edge() {
        assert_eq!(nearest_edge(window(10, 500), AREA), Edge::Left);
        assert_eq!(nearest_edge(window(1850, 500), AREA), Edge::Right);
        assert_eq!(nearest_edge(window(900, 5), AREA), Edge::Top);
        assert_eq!(nearest_edge(window(900, 960), AREA), Edge::Bottom);
    }

    #[test]
    fn docks_inside_the_inset() {
        assert_eq!(docked((48, 48), AREA, Edge::Left, 0.0, 6), (6, 6));
        assert_eq!(docked((48, 48), AREA, Edge::Right, 1.0, 6), (1866, 978));
        assert_eq!(docked((48, 48), AREA, Edge::Bottom, 0.0, 6), (6, 978));
    }

    #[test]
    fn ratio_round_trips_on_a_monitor_with_negative_origin() {
        let left_monitor = Rect {
            x: -2560,
            y: -200,
            width: 2560,
            height: 1400,
        };
        let (x, y) = docked((72, 72), left_monitor, Edge::Top, 0.25, 9);
        let ratio = ratio_along(
            Rect {
                x,
                y,
                width: 72,
                height: 72,
            },
            left_monitor,
            Edge::Top,
            9,
        );
        assert!((ratio - 0.25).abs() < 0.001);
    }

    #[test]
    fn clamps_windows_dragged_past_a_corner() {
        assert_eq!(ratio_along(window(-30, -30), AREA, Edge::Left, 6), 0.0);
        assert_eq!(ratio_along(window(0, 5000), AREA, Edge::Left, 6), 1.0);
    }

    #[test]
    fn tucks_half_outside_each_edge_and_clips_that_half() {
        for edge in [Edge::Left, Edge::Right, Edge::Top, Edge::Bottom] {
            let (x, y) = tucked((48, 48), AREA, edge, 0.5, 6);
            let visible = visible_part(window(x, y), AREA);
            assert_eq!(visible.width * visible.height, 48 * 24, "{edge:?}");
        }
        let docked_window = window(6, 6);
        assert_eq!(
            visible_part(docked_window, AREA),
            Rect {
                x: 0,
                y: 0,
                width: 48,
                height: 48
            }
        );
    }

    #[test]
    fn finds_the_containing_or_closest_monitor() {
        let second = Rect {
            x: 1920,
            y: 0,
            width: 1280,
            height: 720,
        };
        assert_eq!(closest_area(&[AREA, second], (2000, 100)), Some(1));
        assert_eq!(closest_area(&[AREA, second], (2500, 900)), Some(1));
        assert_eq!(closest_area(&[AREA, second], (-500, 100)), Some(0));
        assert_eq!(closest_area(&[], (0, 0)), None);
    }
}
