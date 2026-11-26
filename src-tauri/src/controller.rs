//! The button's behaviour as a state machine: hidden, bump, pull, out, stuck to
//! an edge, absorb.
//!
//! It takes events and a clock and returns [`Effect`]s to carry out, so every
//! rule is testable without a window. Positions are physical screen pixels;
//! anything sent to the renderer is in logical pixels relative to the centre of
//! the overlay window.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::edge::{self, CORNER, Edge, EdgeModes, Hit, Monitor, Point};

/// The bump follows the cursor until it is this far from the edge (logical px).
const BUMP_KEEP_DEPTH: f64 = 40.0;
/// Clickable half-width and depth of the bump (logical px). The renderer draws
/// the bump inside this half-ellipse.
pub const BUMP_HALF_WIDTH: f64 = 42.0;
pub const BUMP_DEPTH: f64 = 24.0;
/// Room around the button so the pop-out wobble is not clipped (logical px).
const BUTTON_MARGIN: f64 = 3.0;
/// How long a released button takes to reach its edge.
const SNAP: Duration = Duration::from_millis(200);
const FRAME: Duration = Duration::from_millis(15);
/// How long to wait for the renderer before carrying on without it.
const SCENE_TIMEOUT: Duration = Duration::from_millis(1500);

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    /// Button diameter in logical pixels.
    pub size: f64,
    /// Pointer travel that turns a click on the button into a drag.
    pub drag_threshold: f64,
    /// How far the bump must be pulled before the button detaches.
    pub pull_threshold: f64,
    pub hover_delay_ms: u64,
    pub absorb_delay_ms: u64,
    pub edges: EdgeModes,
    #[serde(default)]
    pub reduce_motion: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            size: 48.0,
            drag_threshold: 5.0,
            pull_threshold: 40.0,
            hover_delay_ms: 400,
            absorb_delay_ms: 3000,
            edges: EdgeModes::default(),
            reduce_motion: false,
        }
    }
}

impl Config {
    /// Side of the square overlay window in logical pixels. It leaves room to
    /// pull the button out while the window stays put.
    pub fn canvas(&self) -> f64 {
        2.0 * (self.pull_threshold + 2.0 * self.size)
    }
}

/// What the renderer should show. `dx`/`dy` locate the button's centre.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Scene {
    /// A bump on the edge that runs through the canvas centre.
    Bump {
        id: u64,
        edge: Edge,
    },
    /// The bump being stretched towards (`dx`, `dy`).
    Pull {
        edge: Edge,
        dx: f64,
        dy: f64,
    },
    /// The neck snaps. Reply with `id` when only the button is left.
    Detach {
        id: u64,
    },
    /// Just the button, with no edge in view.
    Free {
        dx: f64,
        dy: f64,
    },
    /// The bump sinks back. Reply with `id` when nothing is left.
    Retract {
        id: u64,
    },
    /// The button merges into an edge `distance` away. Reply with `id`.
    Absorb {
        id: u64,
        edge: Edge,
        dx: f64,
        dy: f64,
        distance: f64,
    },
    Click,
    Clear,
}

/// Which part of the overlay window receives the mouse.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Interaction {
    /// Every click goes to whatever is behind.
    PassThrough,
    /// The whole window, used only while a button is held on it.
    Capture,
    /// An ellipse in window coordinates (physical px); the rest passes through.
    Ellipse { center: Point, radius: (i32, i32) },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Effect {
    /// Move the overlay: top-left corner and side, in physical pixels.
    Frame {
        origin: Point,
        side: i32,
    },
    Interaction(Interaction),
    Scene(Scene),
    Show,
    Hide,
}

#[derive(Debug, Clone, Copy)]
struct Press {
    start: Point,
    /// Cursor offset from the button's centre.
    grab: Point,
    moved: bool,
}

#[derive(Debug)]
enum State {
    Hidden,
    Bump(Hit),
    Pulling {
        hit: Hit,
        anchor: Point,
    },
    /// Pinching off. The window is still anchored on the edge.
    Detaching {
        id: u64,
        anchor: Point,
        center: Point,
        until: Instant,
        pressed: bool,
    },
    /// Being dragged while `press` is set; otherwise resting against an edge.
    Out {
        center: Point,
        press: Option<Press>,
    },
    /// Sliding to the nearest edge after being let go.
    Snapping {
        from: Point,
        to: Point,
        center: Point,
        started: Instant,
        next: Instant,
    },
    /// The renderer is finishing a retract or absorb.
    Leaving {
        id: u64,
        until: Instant,
    },
}

#[derive(Debug, Clone, Copy)]
struct Arming {
    hit: Hit,
    due: Instant,
}

pub struct Controller {
    config: Config,
    monitors: Vec<Monitor>,
    state: State,
    arming: Option<Arming>,
    /// Set after a drag or a refusal: the cursor must leave the edge first.
    blocked: bool,
    cursor: Point,
    pressed_at: Point,
    button_down: bool,
    /// Reasons from the app to keep the button out, such as an open menu.
    holds: BTreeSet<String>,
    absorb_at: Option<Instant>,
    /// Button centre relative to the window centre, in logical pixels.
    offset: (f64, f64),
    next_id: u64,
}

impl Controller {
    pub fn new(config: Config, monitors: Vec<Monitor>) -> Self {
        Self {
            config,
            monitors,
            state: State::Hidden,
            arming: None,
            blocked: false,
            cursor: (0, 0),
            pressed_at: (0, 0),
            button_down: false,
            holds: BTreeSet::new(),
            absorb_at: None,
            offset: (0.0, 0.0),
            next_id: 0,
        }
    }

    /// Takes effect from the next event.
    pub fn set_config(&mut self, config: Config) {
        self.config = config;
    }

    /// False while idle, when only movements at a screen edge matter.
    pub fn is_watching(&self) -> bool {
        self.arming.is_some() || !matches!(self.state, State::Hidden)
    }

    /// When [`tick`](Self::tick) next needs calling. `None` while nothing is
    /// pending, so an idle app never wakes up.
    pub fn deadline(&self) -> Option<Instant> {
        let state = match self.state {
            State::Detaching { until, .. } | State::Leaving { until, .. } => Some(until),
            State::Snapping { next, .. } => Some(next),
            State::Out { .. } => self.absorb_at,
            _ => None,
        };
        let arming = self.arming.map(|arming| arming.due);
        state.into_iter().chain(arming).min()
    }

    /// `unwelcome` is asked only when a bump is about to appear: true while a
    /// mouse button is held or a fullscreen app is in front.
    pub fn tick(&mut self, now: Instant, unwelcome: impl FnOnce() -> bool) -> Vec<Effect> {
        let mut effects = Vec::new();
        if self.arming.is_some_and(|arming| arming.due <= now) {
            let hit = self.arming.take().map(|arming| arming.hit);
            if let Some(hit) = hit {
                if unwelcome() {
                    self.blocked = true;
                } else {
                    self.show_bump(hit, &mut effects);
                }
            }
        }
        match self.state {
            State::Detaching {
                until,
                center,
                pressed,
                ..
            } if until <= now => self.free(center, pressed, now, &mut effects),
            State::Leaving { until, .. } if until <= now => self.hide(&mut effects),
            State::Snapping { next, .. } if next <= now => self.advance_snap(now, &mut effects),
            State::Out { center, .. } if self.absorb_at.is_some_and(|at| at <= now) => {
                self.start_absorb(center, now, &mut effects);
            }
            _ => {}
        }
        self.update_absorb_timer(now);
        effects
    }

    pub fn cursor_moved(&mut self, point: Point, now: Instant) -> Vec<Effect> {
        let mut effects = Vec::new();
        self.cursor = point;
        match self.state {
            State::Hidden | State::Leaving { .. } => self.update_arming(now),
            State::Bump(hit) => self.follow_bump(hit, now, &mut effects),
            State::Pulling { hit, anchor } => self.pull(hit, anchor, now, &mut effects),
            State::Detaching {
                pressed: true,
                anchor,
                ..
            } => self.stretch(anchor, now, &mut effects),
            State::Out {
                ref mut center,
                press: Some(ref mut press),
            } => {
                if !press.moved {
                    let monitor = edge::monitor_at(&self.monitors, point);
                    let threshold =
                        monitor.map_or(0, |i| self.monitors[i].px(self.config.drag_threshold));
                    let travel = f64::from(point.0 - press.start.0)
                        .hypot(f64::from(point.1 - press.start.1));
                    press.moved = travel > f64::from(threshold);
                }
                if press.moved {
                    *center = (point.0 - press.grab.0, point.1 - press.grab.1);
                    let center = *center;
                    self.place_free(center, &mut effects);
                }
            }
            _ => {}
        }
        self.update_absorb_timer(now);
        effects
    }

    pub fn button_down(&mut self, point: Point, now: Instant) -> Vec<Effect> {
        let mut effects = Vec::new();
        self.button_down = true;
        self.pressed_at = point;
        self.cursor = point;
        self.arming = None;
        if edge::detect(&self.monitors, self.config.edges, point).is_some() {
            self.blocked = true;
        }
        // A click elsewhere dismisses the bump.
        if let State::Bump(hit) = self.state
            && !self.is_over_bump(hit, point)
        {
            self.retract(now, &mut effects);
        }
        effects
    }

    pub fn button_up(&mut self, point: Point, now: Instant) -> Vec<Effect> {
        let mut effects = Vec::new();
        self.button_down = false;
        self.cursor = point;
        // After a drag to the edge (window snapping), wait for the cursor to leave.
        if edge::detect(&self.monitors, self.config.edges, point).is_some() {
            self.blocked = true;
        }
        match self.state {
            State::Pulling { .. } => self.retract(now, &mut effects),
            State::Detaching { center, .. } => self.free(center, false, now, &mut effects),
            State::Out {
                center,
                press: Some(press),
            } => {
                // A click also snaps, in case it interrupted an earlier snap.
                self.snap(center, now, &mut effects);
                if !press.moved {
                    effects.push(Effect::Scene(Scene::Click));
                }
            }
            _ => {}
        }
        self.update_absorb_timer(now);
        effects
    }

    /// The overlay itself received a press, so it landed on the bump or button.
    pub fn press(&mut self, now: Instant) -> Vec<Effect> {
        let mut effects = Vec::new();
        let start = self.pressed_at;
        match self.state {
            State::Bump(hit) => {
                if !self.button_down {
                    // Already released: a plain click on the bump.
                    self.retract(now, &mut effects);
                } else if let Some(monitor) = self.monitors.get(hit.monitor) {
                    let anchor = hit.edge.point(monitor.bounds, hit.along, 0);
                    self.state = State::Pulling { hit, anchor };
                    effects.push(Effect::Interaction(Interaction::Capture));
                    self.pull(hit, anchor, now, &mut effects);
                }
            }
            State::Out { center, .. } | State::Snapping { center, .. } => {
                if self.button_down {
                    self.state = State::Out {
                        center,
                        press: Some(Press {
                            start,
                            grab: (start.0 - center.0, start.1 - center.1),
                            moved: false,
                        }),
                    };
                    effects.push(Effect::Interaction(Interaction::Capture));
                } else {
                    self.snap(center, now, &mut effects);
                    effects.push(Effect::Scene(Scene::Click));
                }
            }
            _ => {}
        }
        self.update_absorb_timer(now);
        effects
    }

    /// The renderer finished the scene with this id. Stale ids are ignored.
    pub fn scene_done(&mut self, done: u64, now: Instant) -> Vec<Effect> {
        let mut effects = Vec::new();
        match self.state {
            State::Detaching {
                id,
                center,
                pressed,
                ..
            } if id == done => self.free(center, pressed, now, &mut effects),
            State::Leaving { id, .. } if id == done => self.hide(&mut effects),
            _ => {}
        }
        self.update_absorb_timer(now);
        effects
    }

    /// Keeps the button out while `active`, for example during a recording.
    pub fn set_hold(&mut self, reason: &str, active: bool, now: Instant) -> Vec<Effect> {
        if active {
            self.holds.insert(reason.to_owned());
        } else {
            self.holds.remove(reason);
        }
        self.update_absorb_timer(now);
        Vec::new()
    }

    /// Pops the button out of the edge nearest the cursor, for the global shortcut.
    pub fn summon(&mut self, now: Instant) -> Vec<Effect> {
        let mut effects = Vec::new();
        if !matches!(self.state, State::Hidden | State::Leaving { .. }) {
            return effects;
        }
        let cursor = self.cursor;
        let Some((index, edge)) = edge::nearest_edge(&self.monitors, self.config.edges, cursor)
        else {
            return effects;
        };
        let monitor = &self.monitors[index];
        let (start, end) = edge.span(monitor.bounds, monitor.px(CORNER));
        let along = edge.along(cursor).clamp(start, end);
        let anchor = edge.point(monitor.bounds, along, 0);
        let center = edge.point(monitor.bounds, along, self.pop_out_depth(index));
        self.arming = None;
        self.anchor_window(index, anchor, &mut effects);
        effects.push(Effect::Interaction(Interaction::PassThrough));
        effects.push(Effect::Show);
        self.begin_detach(anchor, center, edge, false, now, &mut effects);
        effects
    }

    pub fn set_monitors(&mut self, monitors: Vec<Monitor>, now: Instant) -> Vec<Effect> {
        let mut effects = Vec::new();
        if monitors == self.monitors {
            return effects;
        }
        self.monitors = monitors;
        self.arming = None;
        match self.state {
            // A button that is out moves to an edge of a monitor that still exists.
            State::Out { center, .. } | State::Snapping { center, .. } => {
                if let Some(index) = edge::monitor_at(&self.monitors, center) {
                    let center = self.monitors[index].bounds.clamp(center);
                    self.place_free(center, &mut effects);
                    self.snap(center, now, &mut effects);
                }
            }
            State::Hidden => {}
            _ => self.hide(&mut effects),
        }
        self.update_absorb_timer(now);
        effects
    }

    fn id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    fn update_arming(&mut self, now: Instant) {
        let hit = edge::detect(&self.monitors, self.config.edges, self.cursor);
        let Some(hit) = hit else {
            self.arming = None;
            self.blocked = false;
            return;
        };
        if self.button_down {
            self.blocked = true;
        }
        if self.blocked {
            self.arming = None;
            return;
        }
        match &mut self.arming {
            // Sliding along the same edge keeps the original timer.
            Some(arming) if arming.hit.monitor == hit.monitor && arming.hit.edge == hit.edge => {
                arming.hit = hit;
            }
            _ => {
                self.arming = Some(Arming {
                    hit,
                    due: now + Duration::from_millis(self.config.hover_delay_ms),
                });
            }
        }
    }

    /// Centres the window on a point of the screen edge.
    fn anchor_window(&self, monitor: usize, anchor: Point, effects: &mut Vec<Effect>) {
        let side = self.monitors[monitor].px(self.config.canvas());
        effects.push(Effect::Frame {
            origin: (anchor.0 - side / 2, anchor.1 - side / 2),
            side,
        });
    }

    fn bump_region(&self, hit: Hit) -> Interaction {
        let monitor = &self.monitors[hit.monitor];
        let half = monitor.px(self.config.canvas()) / 2;
        let width = monitor.px(BUMP_HALF_WIDTH);
        let depth = monitor.px(BUMP_DEPTH);
        let radius = match hit.edge {
            Edge::Left | Edge::Right => (depth, width),
            Edge::Top | Edge::Bottom => (width, depth),
        };
        Interaction::Ellipse {
            center: (half, half),
            radius,
        }
    }

    fn show_bump(&mut self, hit: Hit, effects: &mut Vec<Effect>) {
        let Some(monitor) = self.monitors.get(hit.monitor) else {
            return;
        };
        let anchor = hit.edge.point(monitor.bounds, hit.along, 0);
        self.state = State::Bump(hit);
        self.anchor_window(hit.monitor, anchor, effects);
        effects.push(Effect::Interaction(self.bump_region(hit)));
        let id = self.id();
        effects.push(Effect::Scene(Scene::Bump { id, edge: hit.edge }));
        effects.push(Effect::Show);
    }

    fn follow_bump(&mut self, hit: Hit, now: Instant, effects: &mut Vec<Effect>) {
        // While a button is held, wait to see whether the bump was pressed.
        if self.button_down {
            return;
        }
        let monitor = &self.monitors[hit.monitor];
        let along = hit.edge.along(self.cursor);
        let (start, end) = hit.edge.span(monitor.bounds, monitor.px(CORNER));
        let depth = hit
            .edge
            .depth(monitor.bounds, monitor.bounds.clamp(self.cursor));
        let keep = edge::monitor_at(&self.monitors, self.cursor) == Some(hit.monitor)
            && depth <= monitor.px(BUMP_KEEP_DEPTH)
            && (start..=end).contains(&along)
            && edge::is_usable(
                &self.monitors,
                self.config.edges,
                hit.monitor,
                hit.edge,
                along,
            );
        // Reaching another edge near a corner hands over to that edge.
        let other = edge::detect(&self.monitors, self.config.edges, self.cursor)
            .is_some_and(|new| new.edge != hit.edge || new.monitor != hit.monitor);
        if !keep || other {
            self.retract(now, effects);
            self.update_arming(now);
        } else if along != hit.along {
            let anchor = hit.edge.point(monitor.bounds, along, 0);
            let hit = Hit { along, ..hit };
            self.state = State::Bump(hit);
            self.anchor_window(hit.monitor, anchor, effects);
        }
    }

    fn is_over_bump(&self, hit: Hit, point: Point) -> bool {
        let monitor = &self.monitors[hit.monitor];
        let t =
            f64::from(hit.edge.along(point) - hit.along) / f64::from(monitor.px(BUMP_HALF_WIDTH));
        let depth = hit.edge.depth(monitor.bounds, monitor.bounds.clamp(point));
        let d = f64::from(depth.max(0)) / f64::from(monitor.px(BUMP_DEPTH));
        t * t + d * d <= 1.0
    }

    fn retract(&mut self, now: Instant, effects: &mut Vec<Effect>) {
        let id = self.id();
        self.state = State::Leaving {
            id,
            until: now + SCENE_TIMEOUT,
        };
        effects.push(Effect::Interaction(Interaction::PassThrough));
        effects.push(Effect::Scene(Scene::Retract { id }));
    }

    fn hide(&mut self, effects: &mut Vec<Effect>) {
        self.state = State::Hidden;
        effects.push(Effect::Scene(Scene::Clear));
        effects.push(Effect::Hide);
    }

    /// `point` relative to `anchor` in the logical pixels of its monitor.
    fn logical(&self, anchor: Point, point: Point) -> (f64, f64) {
        let scale = edge::monitor_at(&self.monitors, anchor)
            .map_or(1.0, |index| self.monitors[index].scale);
        (
            f64::from(point.0 - anchor.0) / scale,
            f64::from(point.1 - anchor.1) / scale,
        )
    }

    fn pull(&mut self, hit: Hit, anchor: Point, now: Instant, effects: &mut Vec<Effect>) {
        let (dx, dy) = self.logical(anchor, self.cursor);
        let inward = hit.edge.inward();
        let outward = dx * f64::from(inward.0) + dy * f64::from(inward.1);
        if outward >= self.config.pull_threshold {
            self.begin_detach(anchor, self.cursor, hit.edge, true, now, effects);
        } else {
            let (dx, dy) = self.clamp_to_canvas((dx, dy));
            effects.push(Effect::Scene(Scene::Pull {
                edge: hit.edge,
                dx,
                dy,
            }));
        }
    }

    /// The furthest the button's centre can sit from the window's centre.
    fn reach(&self) -> f64 {
        self.config.canvas() / 2.0 - self.config.size * 0.75
    }

    fn clamp_to_canvas(&self, (dx, dy): (f64, f64)) -> (f64, f64) {
        let reach = self.reach();
        (dx.clamp(-reach, reach), dy.clamp(-reach, reach))
    }

    fn begin_detach(
        &mut self,
        anchor: Point,
        center: Point,
        edge: Edge,
        pressed: bool,
        now: Instant,
        effects: &mut Vec<Effect>,
    ) {
        let (dx, dy) = self.clamp_to_canvas(self.logical(anchor, center));
        self.offset = (dx, dy);
        let id = self.id();
        self.state = State::Detaching {
            id,
            anchor,
            center,
            until: now + SCENE_TIMEOUT,
            pressed,
        };
        effects.push(Effect::Scene(Scene::Pull { edge, dx, dy }));
        effects.push(Effect::Scene(Scene::Detach { id }));
    }

    /// Follows the cursor while the neck is still snapping.
    fn stretch(&mut self, anchor: Point, now: Instant, effects: &mut Vec<Effect>) {
        let wanted = self.logical(anchor, self.cursor);
        let (dx, dy) = self.clamp_to_canvas(wanted);
        self.offset = (dx, dy);
        if let State::Detaching { center, .. } = &mut self.state {
            *center = self.cursor;
        }
        if (dx, dy) == wanted {
            effects.push(Effect::Scene(Scene::Free { dx, dy }));
        } else {
            // Dragged past what the window can show: let go of the edge now.
            self.free(self.cursor, true, now, effects);
        }
    }

    /// The button is fully out. The drawing is frozen where it is on the canvas,
    /// and from here the window moves instead, so nothing jumps.
    fn free(&mut self, center: Point, pressed: bool, now: Instant, effects: &mut Vec<Effect>) {
        effects.push(Effect::Scene(Scene::Free {
            dx: self.offset.0,
            dy: self.offset.1,
        }));
        self.place_free(center, effects);
        if pressed {
            let press = Press {
                start: self.cursor,
                grab: (self.cursor.0 - center.0, self.cursor.1 - center.1),
                moved: true,
            };
            self.state = State::Out {
                center,
                press: Some(press),
            };
            effects.push(Effect::Interaction(Interaction::Capture));
        } else {
            self.snap(center, now, effects);
        }
    }

    fn scale_at(&self, point: Point) -> f64 {
        edge::monitor_at(&self.monitors, point).map_or(1.0, |index| self.monitors[index].scale)
    }

    /// Moves the window so the frozen drawing lands on `center`.
    fn place_free(&self, center: Point, effects: &mut Vec<Effect>) {
        let scale = self.scale_at(center);
        let side = (self.config.canvas() * scale).round() as i32;
        effects.push(Effect::Frame {
            origin: (
                center.0 - side / 2 - (self.offset.0 * scale).round() as i32,
                center.1 - side / 2 - (self.offset.1 * scale).round() as i32,
            ),
            side,
        });
    }

    fn show_button_region(&self, center: Point, effects: &mut Vec<Effect>) {
        let scale = self.scale_at(center);
        let side = (self.config.canvas() * scale).round() as i32;
        let radius = ((self.config.size / 2.0 + BUTTON_MARGIN) * scale).round() as i32;
        effects.push(Effect::Interaction(Interaction::Ellipse {
            center: (
                side / 2 + (self.offset.0 * scale).round() as i32,
                side / 2 + (self.offset.1 * scale).round() as i32,
            ),
            radius: (radius, radius),
        }));
    }

    fn is_over_button(&self, center: Point) -> bool {
        let radius = self.config.size / 2.0 * self.scale_at(center);
        f64::from(self.cursor.0 - center.0).hypot(f64::from(self.cursor.1 - center.1)) <= radius
    }

    /// The timer runs only while nothing is keeping the button out; anything
    /// that does restarts it from the beginning.
    fn update_absorb_timer(&mut self, now: Instant) {
        let idle = match self.state {
            State::Out {
                center,
                press: None,
            } => self.holds.is_empty() && !self.is_over_button(center),
            _ => false,
        };
        if !idle {
            self.absorb_at = None;
        } else if self.absorb_at.is_none() {
            self.absorb_at = Some(now + Duration::from_millis(self.config.absorb_delay_ms));
        }
    }

    /// Distance from the edge at which a summoned button appears.
    fn pop_out_depth(&self, monitor: usize) -> i32 {
        self.monitors[monitor].px(self.config.pull_threshold.max(self.config.size / 2.0 + 8.0))
    }

    /// Where a button released at `center` comes to rest: flush against the
    /// nearest edge, and clear of the corners.
    fn resting_place(&self, center: Point) -> Option<Point> {
        let (index, edge) = edge::nearest_edge(&self.monitors, self.config.edges, center)?;
        let monitor = &self.monitors[index];
        let radius = self.config.size / 2.0;
        let (start, end) = edge.span(monitor.bounds, monitor.px(CORNER + radius));
        let along = edge.along(center).clamp(start, end);
        Some(edge.point(monitor.bounds, along, monitor.px(radius)))
    }

    /// Sends a released button to the nearest edge. With every edge disabled it
    /// stays where it is.
    fn snap(&mut self, center: Point, now: Instant, effects: &mut Vec<Effect>) {
        let to = self.resting_place(center).unwrap_or(center);
        if to == center || self.config.reduce_motion {
            self.rest(to, effects);
        } else {
            self.state = State::Snapping {
                from: center,
                to,
                center,
                started: now,
                next: now + FRAME,
            };
            // The button can be caught again on the way.
            self.show_button_region(center, effects);
        }
    }

    fn rest(&mut self, center: Point, effects: &mut Vec<Effect>) {
        self.state = State::Out {
            center,
            press: None,
        };
        self.place_free(center, effects);
        self.show_button_region(center, effects);
    }

    fn advance_snap(&mut self, now: Instant, effects: &mut Vec<Effect>) {
        let State::Snapping {
            from,
            to,
            ref mut center,
            started,
            ref mut next,
        } = self.state
        else {
            return;
        };
        let t = (now.duration_since(started).as_secs_f64() / SNAP.as_secs_f64()).min(1.0);
        // Ease out: quick to leave, gentle to arrive.
        let eased = 1.0 - (1.0 - t).powi(3);
        let mix = |a: i32, b: i32| a + (f64::from(b - a) * eased).round() as i32;
        *center = (mix(from.0, to.0), mix(from.1, to.1));
        *next = now + FRAME;
        let center = *center;
        if t >= 1.0 {
            self.rest(center, effects);
        } else {
            self.place_free(center, effects);
        }
    }

    fn start_absorb(&mut self, center: Point, now: Instant, effects: &mut Vec<Effect>) {
        self.absorb_at = None;
        match edge::nearest_edge(&self.monitors, self.config.edges, center) {
            Some((index, edge)) => self.merge(index, edge, center, now, effects),
            // Every edge is disabled: leave without one.
            None => self.hide(effects),
        }
    }

    fn merge(
        &mut self,
        monitor: usize,
        edge: Edge,
        center: Point,
        now: Instant,
        effects: &mut Vec<Effect>,
    ) {
        let scale = self.monitors[monitor].scale;
        let distance = f64::from(edge.depth(self.monitors[monitor].bounds, center)) / scale;
        let id = self.id();
        self.state = State::Leaving {
            id,
            until: now + SCENE_TIMEOUT,
        };
        effects.push(Effect::Interaction(Interaction::PassThrough));
        effects.push(Effect::Scene(Scene::Absorb {
            id,
            edge,
            dx: self.offset.0,
            dy: self.offset.1,
            distance,
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edge::EdgeMode;
    use crate::edge::tests::monitor;

    /// A controller on one 1920x1080 monitor, with a clock the test moves.
    struct Sim {
        controller: Controller,
        now: Instant,
    }

    impl Sim {
        fn new() -> Self {
            Self {
                controller: Controller::new(Config::default(), vec![monitor(0, 0, 1920, 1080)]),
                now: Instant::now(),
            }
        }

        /// Advances time, firing deadlines as the real loop would.
        fn wait(&mut self, ms: u64) -> Vec<Effect> {
            let end = self.now + Duration::from_millis(ms);
            let mut effects = Vec::new();
            while let Some(due) = self.controller.deadline().filter(|&due| due <= end) {
                self.now = due.max(self.now);
                effects.extend(self.controller.tick(self.now, || false));
            }
            self.now = end;
            effects
        }

        fn to(&mut self, point: Point) -> Vec<Effect> {
            self.controller.cursor_moved(point, self.now)
        }

        fn bump(&mut self) {
            self.to((1, 500));
            let effects = self.wait(400);
            assert!(effects.contains(&Effect::Show), "{effects:?}");
        }

        /// Pulls the button out and releases it at (60, 500), from where it
        /// slides to rest against the left edge, centred on (24, 500).
        fn pull_out(&mut self) {
            self.bump();
            self.controller.button_down((5, 500), self.now);
            self.controller.press(self.now);
            let effects = self.to((60, 500));
            let id = scene_id(&effects);
            self.controller.scene_done(id, self.now);
            self.controller.button_up((60, 500), self.now);
            self.wait(210);
        }

        /// Drags the resting button from `from` and lets go at `to`.
        fn drag(&mut self, from: Point, to: Point) {
            self.to(from);
            self.controller.button_down(from, self.now);
            self.controller.press(self.now);
            self.to(to);
            self.controller.button_up(to, self.now);
        }

        fn center(&self) -> Point {
            match self.controller.state {
                State::Out { center, .. } | State::Snapping { center, .. } => center,
                ref other => panic!("the button is not out: {other:?}"),
            }
        }

        fn is_hidden(&self) -> bool {
            matches!(self.controller.state, State::Hidden)
        }
    }

    fn scenes(effects: &[Effect]) -> Vec<Scene> {
        effects
            .iter()
            .filter_map(|effect| match effect {
                Effect::Scene(scene) => Some(*scene),
                _ => None,
            })
            .collect()
    }

    /// The id the renderer is asked to report back.
    fn scene_id(effects: &[Effect]) -> u64 {
        scenes(effects)
            .into_iter()
            .find_map(|scene| match scene {
                Scene::Detach { id } | Scene::Retract { id } | Scene::Absorb { id, .. } => Some(id),
                _ => None,
            })
            .expect("a scene awaiting a reply")
    }

    #[test]
    fn idle_has_no_deadline() {
        let mut sim = Sim::new();
        sim.to((900, 500));
        assert_eq!(sim.controller.deadline(), None);
    }

    #[test]
    fn bump_waits_for_the_hover_delay() {
        let mut sim = Sim::new();
        sim.to((0, 500));
        assert!(sim.wait(399).is_empty());
        assert!(sim.wait(1).contains(&Effect::Show));
    }

    #[test]
    fn leaving_early_cancels_the_bump() {
        let mut sim = Sim::new();
        sim.to((0, 500));
        sim.wait(100);
        sim.to((30, 500));
        assert!(sim.wait(500).is_empty());
    }

    #[test]
    fn no_bump_while_dragging_or_until_the_cursor_leaves_afterwards() {
        let mut sim = Sim::new();
        sim.controller.button_down((900, 500), sim.now);
        sim.to((0, 500));
        assert!(sim.wait(1000).is_empty());
        sim.controller.button_up((0, 500), sim.now);
        sim.to((0, 510));
        assert!(sim.wait(1000).is_empty());
        sim.to((100, 510));
        sim.to((0, 510));
        assert!(sim.wait(400).contains(&Effect::Show));
    }

    #[test]
    fn no_bump_when_unwelcome() {
        let mut sim = Sim::new();
        sim.to((0, 500));
        let at = sim.now + Duration::from_millis(400);
        assert!(sim.controller.tick(at, || true).is_empty());
        assert!(sim.is_hidden());
        sim.to((0, 501));
        assert_eq!(sim.controller.deadline(), None);
    }

    #[test]
    fn bump_follows_the_cursor_and_sinks_when_it_leaves() {
        let mut sim = Sim::new();
        sim.bump();
        let moved = sim.to((10, 600));
        assert_eq!(
            moved,
            vec![Effect::Frame {
                origin: (-136, 600 - 136),
                side: 272
            }]
        );
        let left = sim.to((60, 600));
        let id = scene_id(&left);
        sim.controller.scene_done(id, sim.now);
        assert!(sim.is_hidden());
    }

    #[test]
    fn bump_sinks_at_a_corner() {
        let mut sim = Sim::new();
        sim.bump();
        let effects = sim.to((1, 20));
        assert!(matches!(scenes(&effects)[..], [Scene::Retract { .. }]));
    }

    #[test]
    fn releasing_before_the_threshold_snaps_back() {
        let mut sim = Sim::new();
        sim.bump();
        sim.controller.button_down((5, 500), sim.now);
        sim.controller.press(sim.now);
        sim.to((35, 500));
        let effects = sim.controller.button_up((35, 500), sim.now);
        assert!(matches!(scenes(&effects)[..], [Scene::Retract { .. }]));
        sim.wait(2000);
        assert!(sim.is_hidden());
    }

    #[test]
    fn clicking_elsewhere_dismisses_the_bump() {
        let mut sim = Sim::new();
        sim.bump();
        let effects = sim.controller.button_down((5, 600), sim.now);
        assert!(matches!(scenes(&effects)[..], [Scene::Retract { .. }]));
    }

    #[test]
    fn pulling_past_the_threshold_detaches_without_a_jump() {
        let mut sim = Sim::new();
        sim.bump();
        sim.controller.button_down((5, 500), sim.now);
        sim.controller.press(sim.now);
        let effects = sim.to((45, 505));
        let id = scene_id(&effects);
        let effects = sim.controller.scene_done(id, sim.now);
        // The drawing keeps its place on the canvas, and so does the button
        // on screen: window origin + canvas centre + offset == cursor.
        assert!(effects.contains(&Effect::Frame {
            origin: (45 - 136 - 45, 505 - 136 - 5),
            side: 272
        }));
        // Dragging continues in the same gesture.
        let effects = sim.to((900, 400));
        assert_eq!(
            effects,
            vec![Effect::Frame {
                origin: (900 - 136 - 45, 400 - 136 - 5),
                side: 272
            }]
        );
        sim.controller.button_up((900, 400), sim.now);
        sim.wait(210);
        assert_eq!(sim.center(), (900, 24));
    }

    #[test]
    fn click_and_drag_are_told_apart() {
        let mut sim = Sim::new();
        sim.pull_out();
        sim.controller.button_down((26, 500), sim.now);
        sim.controller.press(sim.now);
        sim.to((29, 500));
        let effects = sim.controller.button_up((29, 500), sim.now);
        assert!(scenes(&effects).contains(&Scene::Click));
        assert_eq!(sim.center(), (24, 500));

        sim.controller.button_down((26, 500), sim.now);
        sim.controller.press(sim.now);
        sim.to((300, 500));
        let effects = sim.controller.button_up((300, 500), sim.now);
        assert!(!scenes(&effects).contains(&Scene::Click));
    }

    #[test]
    fn a_dragged_button_sticks_to_the_nearest_edge() {
        let mut sim = Sim::new();
        sim.controller.config.edges.right = EdgeMode::AbsorbOnly;
        sim.pull_out();
        assert_eq!(sim.center(), (24, 500));
        // (drop point, where it comes to rest)
        let cases = [
            ((900, 200), (900, 24)),
            ((900, 900), (900, 1056)),
            ((1700, 600), (1896, 600)),
            // Near a corner it keeps clear of the corner zone.
            ((1900, 5), (1855, 24)),
        ];
        for (drop, rest) in cases {
            let from = sim.center();
            sim.drag(from, drop);
            sim.to((960, 540));
            sim.wait(210);
            assert_eq!(sim.center(), rest, "dropped at {drop:?}");
        }
    }

    #[test]
    fn the_slide_to_the_edge_is_gradual_and_can_be_caught() {
        let mut sim = Sim::new();
        sim.pull_out();
        sim.drag((24, 500), (400, 500));
        sim.wait(60);
        let midway = sim.center();
        assert!(midway.0 > 24 && midway.0 < 400, "{midway:?}");
        sim.to(midway);
        sim.controller.button_down(midway, sim.now);
        sim.controller.press(sim.now);
        sim.wait(5000);
        assert_eq!(sim.center(), midway, "a held button stays put");
        sim.controller.button_up(midway, sim.now);
        sim.wait(210);
        assert_eq!(sim.center(), (24, 500));
    }

    #[test]
    fn releasing_while_pinching_off_still_sticks() {
        let mut sim = Sim::new();
        sim.bump();
        sim.controller.button_down((5, 500), sim.now);
        sim.controller.press(sim.now);
        sim.to((60, 500));
        // Let go before the renderer has finished the detach.
        sim.controller.button_up((60, 500), sim.now);
        sim.wait(210);
        assert_eq!(sim.center(), (24, 500));
    }

    #[test]
    fn untouched_button_is_absorbed_into_the_nearest_edge() {
        let mut sim = Sim::new();
        sim.pull_out();
        sim.to((600, 600));
        assert!(sim.wait(2999).is_empty());
        let effects = sim.wait(1);
        let absorb = scenes(&effects)
            .into_iter()
            .find(|scene| matches!(scene, Scene::Absorb { .. }))
            .expect("absorb scene");
        let Scene::Absorb {
            id, edge, distance, ..
        } = absorb
        else {
            unreachable!()
        };
        assert_eq!((edge, distance), (Edge::Left, 24.0));
        let effects = sim.controller.scene_done(id, sim.now);
        assert!(effects.contains(&Effect::Hide));
        assert_eq!(sim.controller.deadline(), None);
    }

    #[test]
    fn hovering_pauses_and_resets_the_timer() {
        let mut sim = Sim::new();
        sim.pull_out();
        sim.to((24, 500));
        assert!(sim.wait(10_000).is_empty());
        sim.to((600, 600));
        sim.wait(2000);
        sim.to((24, 500));
        sim.wait(5000);
        sim.to((600, 600));
        assert!(sim.wait(2999).is_empty());
        assert!(!sim.wait(1).is_empty());
    }

    #[test]
    fn holds_keep_the_button_out_until_all_are_released() {
        let mut sim = Sim::new();
        sim.pull_out();
        sim.to((600, 600));
        sim.controller.set_hold("menu", true, sim.now);
        sim.controller.set_hold("recording", true, sim.now);
        assert!(sim.wait(60_000).is_empty());
        sim.controller.set_hold("menu", false, sim.now);
        assert!(sim.wait(60_000).is_empty());
        sim.controller.set_hold("recording", false, sim.now);
        assert!(sim.wait(2999).is_empty());
        assert!(!sim.wait(1).is_empty());
    }

    #[test]
    fn reduced_motion_jumps_to_the_edge_and_still_absorbs() {
        let mut sim = Sim::new();
        sim.controller.config.reduce_motion = true;
        sim.pull_out();
        sim.drag((24, 500), (300, 500));
        assert_eq!(sim.center(), (24, 500));
        sim.to((600, 600));
        let effects = sim.wait(3000);
        assert!(
            scenes(&effects)
                .iter()
                .any(|scene| matches!(scene, Scene::Absorb { .. }))
        );
    }

    #[test]
    fn a_silent_renderer_cannot_leave_the_window_stuck() {
        let mut sim = Sim::new();
        sim.bump();
        sim.to((500, 500));
        assert!(sim.wait(1500).contains(&Effect::Hide));
    }

    #[test]
    fn summon_pops_out_of_the_nearest_edge() {
        let mut sim = Sim::new();
        sim.to((1800, 500));
        let effects = sim.controller.summon(sim.now);
        let id = scene_id(&effects);
        sim.controller.scene_done(id, sim.now);
        sim.wait(210);
        assert_eq!(sim.center(), (1896, 500));
    }
}
