//! The button's behaviour as a state machine: hidden, bump, pull, out, stuck to
//! an edge (where it can open the menu), absorb.
//!
//! It takes events and a clock and returns [`Effect`]s to carry out, so every
//! rule is testable without a window. Positions are physical screen pixels;
//! anything sent to the renderer is in logical pixels relative to the centre of
//! the overlay window.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::edge::{self, CORNER, Edge, EdgeModes, Hit, Monitor, Point, Rect};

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
/// How long the menu takes to fade before its area stops taking clicks.
const MENU_FADE: Duration = Duration::from_millis(130);
/// Room the open menu needs beyond the button's centre (logical px): the widest
/// ring, then a label beside its outermost item.
const MENU_REACH: f64 = 270.0;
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
    /// Keep out of the way of fullscreen apps and games.
    #[serde(default = "yes")]
    pub hide_in_fullscreen: bool,
    #[serde(default)]
    pub reduce_motion: bool,
}

fn yes() -> bool {
    true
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
            hide_in_fullscreen: true,
            reduce_motion: false,
        }
    }
}

impl Config {
    /// The furthest the button's centre can sit from the window's centre. It is
    /// the room for pulling the button out while the window stays put.
    fn reach(&self) -> f64 {
        self.pull_threshold + 1.25 * self.size
    }

    /// Side of the square overlay window in logical pixels. The menu fits around
    /// the button wherever it sits, so opening it never moves the window.
    pub fn canvas(&self) -> f64 {
        2.0 * (self.reach() + MENU_REACH)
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
    /// Open the menu around the button. `bounds` is the usable screen area as
    /// left, top, right and bottom, relative to the button's centre.
    #[serde(rename = "menu-open")]
    MenuOpen {
        edge: Edge,
        dx: f64,
        dy: f64,
        bounds: [f64; 4],
        /// Opened without the mouse, so an item should start selected.
        keyboard: bool,
    },
    #[serde(rename = "menu-close")]
    MenuClose,
    /// A recording began or ended. Sent even while the button is out of sight,
    /// so that the time shown on it later is right.
    #[serde(rename = "recording-clock")]
    RecordingClock {
        running: bool,
    },
    /// Draw, or stop drawing, the recording indicator on the button.
    Recording {
        active: bool,
        dx: f64,
        dy: f64,
    },
    Clear,
}

/// A clickable piece of the menu: logical pixels from the window's centre.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct MenuShape {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// An ellipse rather than a rectangle.
    pub round: bool,
}

/// A clickable area of the window, in physical window coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Part {
    pub rect: Rect,
    pub round: bool,
}

/// Which part of the overlay window receives the mouse.
#[derive(Debug, Clone, PartialEq)]
pub enum Interaction {
    /// Every click goes to whatever is behind.
    PassThrough,
    /// The whole window, used only while a button is held on it.
    Capture,
    /// An ellipse in window coordinates (physical px); the rest passes through.
    Ellipse { center: Point, radius: (i32, i32) },
    /// Several areas, for the button and its open menu.
    Parts(Vec<Part>),
}

/// Whether the overlay has the keyboard.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Focus {
    Take,
    /// `restore` hands the keyboard back to the app that had it.
    Release {
        restore: bool,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// Move the overlay: top-left corner and side, in physical pixels.
    Frame {
        origin: Point,
        side: i32,
    },
    Interaction(Interaction),
    Focus(Focus),
    Scene(Scene),
    Show,
    Hide,
    /// The user asked to end the screen recording.
    StopRecording,
    /// The user did something that closes the music panel.
    ClosePanel,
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
    /// The open menu's clickable areas, or `None` while it is closed.
    menu: Option<Vec<Part>>,
    /// Set to open the menu once the button is at rest; true for keyboard use.
    menu_wanted: Option<bool>,
    /// When a closed menu's areas stop taking clicks.
    menu_fading: Option<Instant>,
    /// While the screen is being recorded the button stays out and shows it,
    /// and a click stops the recording.
    recording: bool,
    /// While the music panel is open the button stays out, and using the button
    /// closes the panel.
    panel: bool,
    /// While set, there is no bump, button or shortcut until this moment.
    paused_until: Option<Instant>,
    /// A fullscreen app is in front.
    fullscreen: bool,
    /// Top-left corner of the overlay window.
    window_origin: Point,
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
            menu: None,
            menu_wanted: None,
            menu_fading: None,
            recording: false,
            panel: false,
            paused_until: None,
            fullscreen: false,
            window_origin: (0, 0),
            offset: (0.0, 0.0),
            next_id: 0,
        }
    }

    /// Applies changed settings at once. If the button's size or where it may
    /// go changed, a resting one is redrawn and settles where it now belongs. A
    /// bump or a button still on its way is put away.
    pub fn reconfigure(&mut self, config: Config, now: Instant) -> Vec<Effect> {
        let mut effects = Vec::new();
        let was_tucked = self.is_tucked();
        let reshaped = config.size != self.config.size
            || config.pull_threshold != self.config.pull_threshold
            || config.edges != self.config.edges;
        self.config = config;
        // So that a new delay counts from now.
        self.absorb_at = None;
        if reshaped {
            self.arming = None;
            match self.state {
                State::Hidden => {}
                State::Out { center, .. } | State::Snapping { center, .. } => {
                    if self.panel {
                        effects.push(Effect::ClosePanel);
                    }
                    self.menu_wanted = None;
                    self.close_menu(false, now, &mut effects);
                    let center = self.resting_place(center).unwrap_or(center);
                    // Draws it afresh; the window then follows its new size.
                    effects.push(Effect::Scene(Scene::Free {
                        dx: self.offset.0,
                        dy: self.offset.1,
                    }));
                    self.rest(center, &mut effects);
                }
                _ => self.hide(&mut effects),
            }
        }
        self.follow_tucked(was_tucked, now, &mut effects);
        self.update_absorb_timer(now);
        effects
    }

    /// A fullscreen app came to the front, or left it.
    pub fn set_fullscreen(&mut self, fullscreen: bool, now: Instant) -> Vec<Effect> {
        let mut effects = Vec::new();
        let was_tucked = self.is_tucked();
        self.fullscreen = fullscreen;
        self.follow_tucked(was_tucked, now, &mut effects);
        self.update_absorb_timer(now);
        effects
    }

    /// Whether fullscreen apps are to be left undisturbed.
    pub fn hides_in_fullscreen(&self) -> bool {
        self.config.hide_in_fullscreen
    }

    /// Whether the button is keeping out of a fullscreen app's way. It then only
    /// comes out when asked to, and nothing holds it there.
    fn is_tucked(&self) -> bool {
        self.fullscreen && self.config.hide_in_fullscreen
    }

    fn follow_tucked(&mut self, was_tucked: bool, now: Instant, effects: &mut Vec<Effect>) {
        let tucked = self.is_tucked();
        if tucked && !was_tucked {
            self.put_away(now, effects);
        } else if !tucked && was_tucked {
            let wanted = self.recording || !self.holds.is_empty();
            if wanted && !self.is_paused() && !self.is_shown() {
                self.pop_out(false, now, effects);
            }
        }
    }

    /// Takes everything off the screen at once. A recording carries on.
    fn put_away(&mut self, now: Instant, effects: &mut Vec<Effect>) {
        self.arming = None;
        if matches!(self.state, State::Hidden) {
            return;
        }
        if self.panel {
            effects.push(Effect::ClosePanel);
        }
        self.menu_wanted = None;
        // Whatever is now in front has the keyboard.
        self.close_menu(false, now, effects);
        self.hide(effects);
    }

    /// The button's diameter in logical pixels.
    pub fn button_size(&self) -> f64 {
        self.config.size
    }

    /// False while idle, when only movements at a screen edge matter.
    pub fn is_watching(&self) -> bool {
        self.arming.is_some() || !matches!(self.state, State::Hidden)
    }

    /// The button's centre while it is out.
    pub fn button_center(&self) -> Option<Point> {
        match self.state {
            State::Out { center, .. } | State::Snapping { center, .. } => Some(center),
            _ => None,
        }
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
        state
            .into_iter()
            .chain(arming)
            .chain(self.menu_fading)
            .chain(self.paused_until)
            .min()
    }

    /// `unwelcome` is asked only when a bump is about to appear: true while a
    /// mouse button is held or a fullscreen app is in front.
    pub fn tick(&mut self, now: Instant, unwelcome: impl FnOnce() -> bool) -> Vec<Effect> {
        let mut effects = Vec::new();
        if self.pause_is_over(now) {
            effects.extend(self.resume(now));
        }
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
        if self.menu_fading.is_some_and(|at| at <= now) {
            self.menu_fading = None;
            if let State::Out {
                center,
                press: None,
            } = self.state
            {
                self.show_button_region(center, &mut effects);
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
                let was_still = !press.moved;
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
                    // A drag is not a click: the menu or panel goes away.
                    if was_still && self.panel {
                        effects.push(Effect::ClosePanel);
                    }
                    self.menu_wanted = None;
                    self.close_menu(true, now, &mut effects);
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
        if self.menu.is_some() && !self.is_over_menu(point) {
            // Focus belongs to whatever was clicked.
            self.close_menu(false, now, &mut effects);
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
                if !press.moved {
                    self.toggle_menu_on_click(now, &mut effects);
                }
                // A click also snaps, in case it interrupted an earlier snap.
                self.snap(center, now, &mut effects);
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
                // Other parts of an open menu are not the button.
                if !self.is_near_button(start, center) {
                    return effects;
                }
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
                    self.toggle_menu_on_click(now, &mut effects);
                    self.snap(center, now, &mut effects);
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

    /// The global shortcut. A hidden button pops out of the edge nearest the
    /// cursor with its menu open; one that is already out toggles its menu.
    pub fn summon(&mut self, now: Instant) -> Vec<Effect> {
        if self.recording {
            return vec![Effect::StopRecording];
        }
        if self.is_paused() {
            return Vec::new();
        }
        if self.panel {
            return vec![Effect::ClosePanel];
        }
        let mut effects = Vec::new();
        match self.state {
            State::Hidden | State::Leaving { .. } | State::Bump(_) => {}
            State::Out {
                center,
                press: None,
            } => {
                if self.menu.is_some() {
                    self.close_menu(true, now, &mut effects);
                } else {
                    self.open_menu(center, true, &mut effects);
                }
                self.update_absorb_timer(now);
                return effects;
            }
            State::Snapping { .. } => {
                self.menu_wanted = Some(true);
                return effects;
            }
            _ => return effects,
        }
        self.pop_out(true, now, &mut effects);
        effects
    }

    /// Brings a hidden button out of the edge nearest the cursor.
    fn pop_out(&mut self, open_menu: bool, now: Instant, effects: &mut Vec<Effect>) {
        let cursor = self.cursor;
        let Some((index, edge)) = edge::nearest_edge(&self.monitors, self.config.edges, cursor)
        else {
            return;
        };
        let monitor = &self.monitors[index];
        let (start, end) = edge.span(monitor.bounds, monitor.px(CORNER));
        let along = edge.along(cursor).clamp(start, end);
        let anchor = edge.point(monitor.bounds, along, 0);
        let center = edge.point(monitor.bounds, along, self.pop_out_depth(index));
        self.arming = None;
        self.menu_wanted = open_menu.then_some(true);
        self.anchor_window(index, anchor, effects);
        effects.push(Effect::Interaction(Interaction::PassThrough));
        effects.push(Effect::Show);
        self.begin_detach(anchor, center, edge, false, now, effects);
    }

    /// Starts or ends the recording state. A hidden button comes out, so there
    /// is always something to show the recording and to stop it with.
    pub fn set_recording(&mut self, active: bool, now: Instant) -> Vec<Effect> {
        let mut effects = Vec::new();
        if active == self.recording {
            return effects;
        }
        self.recording = active;
        effects.push(Effect::Scene(Scene::RecordingClock { running: active }));
        if active {
            // A recording is never out of sight because of a pause.
            self.paused_until = None;
            if self.panel {
                effects.push(Effect::ClosePanel);
            }
            self.menu_wanted = None;
            self.close_menu(true, now, &mut effects);
        }
        match self.state {
            _ if active && self.is_tucked() => self.put_away(now, &mut effects),
            State::Hidden | State::Leaving { .. } | State::Bump(_) if active => {
                self.pop_out(false, now, &mut effects);
            }
            // Otherwise the indicator appears once the button is at rest.
            State::Out { .. } => effects.push(self.indicator()),
            _ => {}
        }
        self.update_absorb_timer(now);
        effects
    }

    /// The music panel opened or closed.
    pub fn set_panel(&mut self, open: bool, now: Instant) -> Vec<Effect> {
        let mut effects = Vec::new();
        self.panel = open;
        if open && self.is_paused() {
            // It was asked for just before the pause.
            effects.push(Effect::ClosePanel);
        } else if open {
            self.menu_wanted = None;
            self.close_menu(false, now, &mut effects);
        }
        self.update_absorb_timer(now);
        effects
    }

    /// A lasting state, such as a muted microphone, began or ended. While any is
    /// on the button stays out. A hidden one comes out to show a state that has
    /// just begun, so a button hidden on request stays hidden until then.
    /// Clicking still opens the menu.
    pub fn set_live(&mut self, reason: &str, active: bool, now: Instant) -> Vec<Effect> {
        let begins = active && !self.holds.contains(reason);
        let mut effects = self.set_hold(reason, active, now);
        if begins
            && !self.is_paused()
            && !self.is_tucked()
            && matches!(
                self.state,
                State::Hidden | State::Leaving { .. } | State::Bump(_)
            )
        {
            self.pop_out(false, now, &mut effects);
        }
        effects
    }

    /// Whether the button is out, or on its way out.
    pub fn is_shown(&self) -> bool {
        !matches!(
            self.state,
            State::Hidden | State::Bump(_) | State::Leaving { .. }
        )
    }

    pub fn is_paused(&self) -> bool {
        self.paused_until.is_some()
    }

    pub fn is_recording(&self) -> bool {
        self.recording
    }

    pub fn pause_is_over(&self, now: Instant) -> bool {
        self.paused_until.is_some_and(|until| until <= now)
    }

    /// Brings a hidden button out, without its menu.
    pub fn show(&mut self, now: Instant) -> Vec<Effect> {
        let mut effects = Vec::new();
        if !self.is_paused() && !self.is_shown() {
            self.pop_out(false, now, &mut effects);
        }
        self.update_absorb_timer(now);
        effects
    }

    /// Puts the button away now, even if something was keeping it out. A
    /// recording is never hidden this way.
    pub fn hide_on_request(&mut self, now: Instant) -> Vec<Effect> {
        let mut effects = Vec::new();
        if self.recording {
            return effects;
        }
        self.arming = None;
        self.menu_wanted = None;
        if self.panel {
            effects.push(Effect::ClosePanel);
        }
        // Whatever asked for this has the keyboard now.
        self.close_menu(false, now, &mut effects);
        match self.state {
            State::Hidden | State::Leaving { .. } => {}
            State::Bump(_) => self.retract(now, &mut effects),
            State::Out { center, .. } | State::Snapping { center, .. } => {
                self.start_absorb(center, now, &mut effects);
            }
            State::Pulling { .. } | State::Detaching { .. } => self.hide(&mut effects),
        }
        self.update_absorb_timer(now);
        effects
    }

    /// Hides the button and ignores edges and the shortcut for `length`. Not
    /// possible during a recording.
    pub fn pause(&mut self, length: Duration, now: Instant) -> Vec<Effect> {
        if self.recording {
            return Vec::new();
        }
        self.paused_until = Some(now + length);
        self.hide_on_request(now)
    }

    /// Ends a pause. The button comes out if something should be keeping it out.
    pub fn resume(&mut self, now: Instant) -> Vec<Effect> {
        let mut effects = Vec::new();
        if self.paused_until.take().is_none() {
            return effects;
        }
        self.blocked = false;
        if !self.holds.is_empty() && !self.is_shown() && !self.is_tucked() {
            self.pop_out(false, now, &mut effects);
        }
        self.update_absorb_timer(now);
        effects
    }

    fn indicator(&self) -> Effect {
        Effect::Scene(Scene::Recording {
            active: self.recording,
            dx: self.offset.0,
            dy: self.offset.1,
        })
    }

    /// The UI has laid out the open menu; these areas should take clicks.
    pub fn set_menu_shapes(&mut self, shapes: &[MenuShape]) -> Vec<Effect> {
        let State::Out { center, .. } = self.state else {
            return Vec::new();
        };
        if self.menu.is_none() {
            return Vec::new();
        }
        let scale = self.scale_at(center);
        let half = (self.config.canvas() * scale).round() as i32 / 2;
        let px = |logical: f64| (logical * scale).round() as i32;
        let parts: Vec<Part> = shapes
            .iter()
            .map(|shape| Part {
                rect: Rect {
                    x: half + px(shape.x),
                    y: half + px(shape.y),
                    width: px(shape.width),
                    height: px(shape.height),
                },
                round: shape.round,
            })
            .collect();
        let button = self.button_part(center);
        let all = std::iter::once(button)
            .chain(parts.iter().copied())
            .collect();
        self.menu = Some(parts);
        vec![Effect::Interaction(Interaction::Parts(all))]
    }

    /// Closes the menu: Escape, or an action was chosen. `restore` hands the
    /// keyboard back to the app that had it.
    pub fn dismiss_menu(&mut self, restore: bool, now: Instant) -> Vec<Effect> {
        let mut effects = Vec::new();
        self.menu_wanted = None;
        self.close_menu(restore, now, &mut effects);
        self.update_absorb_timer(now);
        effects
    }

    pub fn set_monitors(&mut self, monitors: Vec<Monitor>, now: Instant) -> Vec<Effect> {
        let mut effects = Vec::new();
        if monitors == self.monitors {
            return effects;
        }
        self.monitors = monitors;
        self.arming = None;
        if self.panel {
            effects.push(Effect::ClosePanel);
        }
        self.menu_wanted = None;
        self.close_menu(false, now, &mut effects);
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
        if self.is_paused() {
            self.arming = None;
            return;
        }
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
    fn anchor_window(&mut self, monitor: usize, anchor: Point, effects: &mut Vec<Effect>) {
        let side = self.monitors[monitor].px(self.config.canvas());
        self.frame((anchor.0 - side / 2, anchor.1 - side / 2), side, effects);
    }

    fn frame(&mut self, origin: Point, side: i32, effects: &mut Vec<Effect>) {
        self.window_origin = origin;
        effects.push(Effect::Frame { origin, side });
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
        self.menu_wanted = None;
        self.menu_fading = None;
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

    fn clamp_to_canvas(&self, (dx, dy): (f64, f64)) -> (f64, f64) {
        let reach = self.config.reach();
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
    fn place_free(&mut self, center: Point, effects: &mut Vec<Effect>) {
        let scale = self.scale_at(center);
        let side = (self.config.canvas() * scale).round() as i32;
        let origin = (
            center.0 - side / 2 - (self.offset.0 * scale).round() as i32,
            center.1 - side / 2 - (self.offset.1 * scale).round() as i32,
        );
        self.frame(origin, side, effects);
    }

    /// The button's centre and clickable radius in window coordinates.
    fn button_circle(&self, center: Point) -> (Point, i32) {
        let scale = self.scale_at(center);
        let side = (self.config.canvas() * scale).round() as i32;
        let radius = ((self.config.size / 2.0 + BUTTON_MARGIN) * scale).round() as i32;
        let position = (
            side / 2 + (self.offset.0 * scale).round() as i32,
            side / 2 + (self.offset.1 * scale).round() as i32,
        );
        (position, radius)
    }

    fn button_part(&self, center: Point) -> Part {
        let ((x, y), radius) = self.button_circle(center);
        Part {
            rect: Rect {
                x: x - radius,
                y: y - radius,
                width: 2 * radius,
                height: 2 * radius,
            },
            round: true,
        }
    }

    fn show_button_region(&self, center: Point, effects: &mut Vec<Effect>) {
        let (position, radius) = self.button_circle(center);
        effects.push(Effect::Interaction(Interaction::Ellipse {
            center: position,
            radius: (radius, radius),
        }));
    }

    /// Like [`is_over_button`](Self::is_over_button), including the clickable rim.
    fn is_near_button(&self, point: Point, center: Point) -> bool {
        let radius = (self.config.size / 2.0 + BUTTON_MARGIN) * self.scale_at(center);
        f64::from(point.0 - center.0).hypot(f64::from(point.1 - center.1)) <= radius
    }

    fn is_over_menu(&self, point: Point) -> bool {
        if let State::Out { center, .. } = self.state
            && self.is_near_button(point, center)
        {
            return true;
        }
        let local = (
            point.0 - self.window_origin.0,
            point.1 - self.window_origin.1,
        );
        self.menu
            .iter()
            .flatten()
            .any(|part| part.rect.contains(local))
    }

    fn toggle_menu_on_click(&mut self, now: Instant, effects: &mut Vec<Effect>) {
        if self.recording {
            effects.push(Effect::StopRecording);
        } else if self.panel {
            effects.push(Effect::ClosePanel);
        } else if self.menu.is_some() {
            self.close_menu(true, now, effects);
        } else {
            // Opened once the button is at rest.
            self.menu_wanted = Some(false);
        }
    }

    fn open_menu(&mut self, center: Point, keyboard: bool, effects: &mut Vec<Effect>) {
        let Some(index) = edge::monitor_at(&self.monitors, center) else {
            return;
        };
        let monitor = &self.monitors[index];
        // The edge the button rests against is the closest one.
        let edge = Edge::ALL
            .into_iter()
            .min_by_key(|edge| edge.depth(monitor.bounds, center))
            .unwrap_or(Edge::Left);
        // Keep clear of the taskbar, unless the button itself is on it.
        let area = if monitor.work_area.contains(center) {
            monitor.work_area
        } else {
            monitor.bounds
        };
        let relative = |value: i32| f64::from(value) / monitor.scale;
        let bounds = [
            relative(area.x - center.0),
            relative(area.y - center.1),
            relative(area.x + area.width - center.0),
            relative(area.y + area.height - center.1),
        ];
        self.menu = Some(Vec::new());
        self.menu_fading = None;
        effects.push(Effect::Focus(Focus::Take));
        effects.push(Effect::Scene(Scene::MenuOpen {
            edge,
            dx: self.offset.0,
            dy: self.offset.1,
            bounds,
            keyboard,
        }));
    }

    fn close_menu(&mut self, restore: bool, now: Instant, effects: &mut Vec<Effect>) {
        if self.menu.take().is_none() {
            return;
        }
        self.menu_fading = Some(now + MENU_FADE);
        effects.push(Effect::Scene(Scene::MenuClose));
        effects.push(Effect::Focus(Focus::Release { restore }));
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
            } => {
                // Over a fullscreen app, only what the user is doing keeps it.
                let held = self.recording || !self.holds.is_empty();
                (self.is_tucked() || !held)
                    && !self.panel
                    && self.menu.is_none()
                    && !self.is_over_button(center)
            }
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
        if self.recording {
            effects.push(self.indicator());
        }
        // An open menu keeps its own, larger, clickable area.
        if self.menu.is_none() {
            self.show_button_region(center, effects);
        }
        if let Some(keyboard) = self.menu_wanted.take()
            && self.menu.is_none()
        {
            self.open_menu(center, keyboard, effects);
        }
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

        /// Clicks the resting button without moving it.
        fn click(&mut self) -> Vec<Effect> {
            let center = self.center();
            self.to(center);
            let mut effects = self.controller.button_down(center, self.now);
            effects.extend(self.controller.press(self.now));
            effects.extend(self.controller.button_up(center, self.now));
            effects
        }

        fn menu_is_open(&self) -> bool {
            self.controller.menu.is_some()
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
                origin: (-370, 600 - 370),
                side: 740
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
            origin: (45 - 370 - 45, 505 - 370 - 5),
            side: 740
        }));
        // Dragging continues in the same gesture.
        let effects = sim.to((900, 400));
        assert_eq!(
            effects,
            vec![Effect::Frame {
                origin: (900 - 370 - 45, 400 - 370 - 5),
                side: 740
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
        sim.controller.button_up((29, 500), sim.now);
        assert!(sim.menu_is_open());
        assert_eq!(sim.center(), (24, 500));
        sim.click();

        sim.controller.button_down((26, 500), sim.now);
        sim.controller.press(sim.now);
        sim.to((300, 500));
        sim.controller.button_up((300, 500), sim.now);
        sim.wait(210);
        assert!(!sim.menu_is_open());
    }

    fn opens(effects: &[Effect]) -> Option<Scene> {
        scenes(effects)
            .into_iter()
            .find(|scene| matches!(scene, Scene::MenuOpen { .. }))
    }

    /// A ring item 76px to the right of the button, as the UI would report it.
    fn item() -> MenuShape {
        MenuShape {
            // This button is drawn 60px from the window centre.
            x: 60.0 + 76.0 - 20.0,
            y: -20.0,
            width: 40.0,
            height: 40.0,
            round: true,
        }
    }

    #[test]
    fn clicking_the_button_opens_the_menu_and_clicking_again_closes_it() {
        let mut sim = Sim::new();
        sim.pull_out();
        let effects = sim.click();
        assert!(effects.contains(&Effect::Focus(Focus::Take)));
        let Some(Scene::MenuOpen {
            edge,
            bounds,
            keyboard,
            ..
        }) = opens(&effects)
        else {
            panic!("no menu: {effects:?}");
        };
        assert_eq!((edge, keyboard), (Edge::Left, false));
        assert_eq!(bounds, [-24.0, -500.0, 1896.0, 580.0]);

        let effects = sim.click();
        assert!(!sim.menu_is_open());
        assert!(effects.contains(&Effect::Focus(Focus::Release { restore: true })));
        assert!(opens(&effects).is_none());
    }

    #[test]
    fn the_open_menu_keeps_the_button_out() {
        let mut sim = Sim::new();
        sim.pull_out();
        sim.click();
        sim.to((600, 600));
        assert!(sim.wait(60_000).is_empty());
        let effects = sim.controller.dismiss_menu(true, sim.now);
        assert!(scenes(&effects).contains(&Scene::MenuClose));
        // First its area is released, then three seconds later the button goes.
        assert!(matches!(
            sim.wait(130)[..],
            [Effect::Interaction(Interaction::Ellipse { .. })]
        ));
        assert!(sim.wait(2869).is_empty());
        assert!(!sim.wait(1).is_empty());
    }

    #[test]
    fn menu_items_take_clicks_and_clicking_elsewhere_closes_it() {
        let mut sim = Sim::new();
        sim.pull_out();
        sim.click();
        let effects = sim.controller.set_menu_shapes(&[item()]);
        assert!(matches!(
            &effects[..],
            [Effect::Interaction(Interaction::Parts(parts))] if parts.len() == 2
        ));
        // On the item: the menu stays, and the press is not the button's.
        sim.controller.button_down((100, 500), sim.now);
        assert!(sim.menu_is_open());
        assert!(sim.controller.press(sim.now).is_empty());
        sim.controller.button_up((100, 500), sim.now);
        assert!(sim.menu_is_open());

        let effects = sim.controller.button_down((900, 900), sim.now);
        assert!(!sim.menu_is_open());
        assert!(effects.contains(&Effect::Focus(Focus::Release { restore: false })));
    }

    #[test]
    fn dragging_the_button_closes_the_menu() {
        let mut sim = Sim::new();
        sim.pull_out();
        sim.click();
        sim.drag((24, 500), (500, 400));
        sim.wait(500);
        assert!(!sim.menu_is_open());
    }

    #[test]
    fn the_shortcut_pops_out_with_the_menu_open_and_then_toggles_it() {
        let mut sim = Sim::new();
        sim.to((300, 500));
        let effects = sim.controller.summon(sim.now);
        let id = scene_id(&effects);
        let mut effects = sim.controller.scene_done(id, sim.now);
        effects.extend(sim.wait(210));
        assert!(matches!(
            opens(&effects),
            Some(Scene::MenuOpen { keyboard: true, .. })
        ));
        assert_eq!(sim.center(), (24, 500));
        sim.controller.summon(sim.now);
        assert!(!sim.menu_is_open());
        sim.controller.summon(sim.now);
        assert!(sim.menu_is_open());
    }

    fn indicator_on(effects: &[Effect]) -> Option<bool> {
        scenes(effects).into_iter().find_map(|scene| match scene {
            Scene::Recording { active, .. } => Some(active),
            _ => None,
        })
    }

    #[test]
    fn recording_keeps_the_button_out_and_a_click_stops_it() {
        let mut sim = Sim::new();
        sim.pull_out();
        sim.click();
        let effects = sim.controller.set_recording(true, sim.now);
        assert_eq!(indicator_on(&effects), Some(true));
        assert!(!sim.menu_is_open());
        sim.to((600, 600));
        sim.wait(130);
        assert!(sim.wait(600_000).is_empty());

        let effects = sim.click();
        assert!(effects.contains(&Effect::StopRecording));
        assert!(!sim.menu_is_open());
        let effects = sim.controller.set_recording(false, sim.now);
        assert_eq!(indicator_on(&effects), Some(false));
        sim.to((600, 600));
        assert!(!sim.wait(3000).is_empty());
    }

    #[test]
    fn dragging_during_a_recording_does_not_stop_it() {
        let mut sim = Sim::new();
        sim.pull_out();
        sim.controller.set_recording(true, sim.now);
        sim.to((24, 500));
        sim.controller.button_down((24, 500), sim.now);
        sim.controller.press(sim.now);
        sim.to((900, 300));
        let mut effects = sim.controller.button_up((900, 300), sim.now);
        effects.extend(sim.wait(210));
        assert!(!effects.contains(&Effect::StopRecording));
        // The indicator is redrawn where the button comes to rest.
        assert_eq!(indicator_on(&effects), Some(true));
        assert_eq!(sim.center(), (900, 24));
    }

    #[test]
    fn the_open_panel_keeps_the_button_out_and_the_button_closes_it() {
        let mut sim = Sim::new();
        sim.pull_out();
        sim.click();
        sim.controller.set_panel(true, sim.now);
        assert!(!sim.menu_is_open());
        sim.to((600, 600));
        sim.wait(130);
        assert!(sim.wait(600_000).is_empty());

        let effects = sim.click();
        assert!(effects.contains(&Effect::ClosePanel));
        assert!(!sim.menu_is_open());
        assert_eq!(sim.controller.summon(sim.now), vec![Effect::ClosePanel]);

        sim.controller.set_panel(false, sim.now);
        sim.to((600, 600));
        assert!(!sim.wait(3000).is_empty());
    }

    #[test]
    fn dragging_the_button_closes_the_panel_once() {
        let mut sim = Sim::new();
        sim.pull_out();
        sim.controller.set_panel(true, sim.now);
        sim.to((24, 500));
        sim.controller.button_down((24, 500), sim.now);
        sim.controller.press(sim.now);
        let mut effects = sim.to((300, 500));
        effects.extend(sim.to((500, 400)));
        let closes = effects.iter().filter(|&e| *e == Effect::ClosePanel).count();
        assert_eq!(closes, 1);
    }

    #[test]
    fn a_live_state_keeps_the_button_out_and_the_menu_usable() {
        let mut sim = Sim::new();
        sim.pull_out();
        sim.to((600, 600));
        sim.controller.set_live("mic", true, sim.now);
        assert!(sim.wait(600_000).is_empty());
        sim.click();
        assert!(sim.menu_is_open());
        sim.controller.dismiss_menu(true, sim.now);
        sim.controller.set_live("mic", false, sim.now);
        sim.to((600, 600));
        sim.wait(130);
        assert!(sim.wait(2869).is_empty());
        assert!(!sim.wait(1).is_empty());
    }

    #[test]
    fn a_live_state_brings_a_hidden_button_out_without_the_menu() {
        let mut sim = Sim::new();
        sim.to((300, 500));
        let effects = sim.controller.set_live("mic", true, sim.now);
        assert!(effects.contains(&Effect::Show));
        let id = scene_id(&effects);
        sim.controller.scene_done(id, sim.now);
        sim.wait(210);
        assert!(!sim.menu_is_open());
        assert!(sim.wait(600_000).is_empty());
        // Ending a state never brings the button out.
        let mut idle = Sim::new();
        assert!(idle.controller.set_live("mic", false, idle.now).is_empty());
    }

    #[test]
    fn the_recording_clock_starts_and_stops_with_the_recording() {
        let mut sim = Sim::new();
        let clock = |effects: &[Effect]| {
            scenes(effects).into_iter().find_map(|scene| match scene {
                Scene::RecordingClock { running } => Some(running),
                _ => None,
            })
        };
        let started = sim.controller.set_recording(true, sim.now);
        assert_eq!(clock(&started), Some(true));
        sim.wait(2000);
        let ended = sim.controller.set_recording(false, sim.now);
        assert_eq!(clock(&ended), Some(false));
        // Being told again changes nothing.
        assert!(sim.controller.set_recording(false, sim.now).is_empty());
    }

    #[test]
    fn the_shortcut_stops_a_recording() {
        let mut sim = Sim::new();
        sim.pull_out();
        sim.controller.set_recording(true, sim.now);
        assert_eq!(sim.controller.summon(sim.now), vec![Effect::StopRecording]);
    }

    #[test]
    fn recording_brings_a_hidden_button_out_without_the_menu() {
        let mut sim = Sim::new();
        sim.to((300, 500));
        let effects = sim.controller.set_recording(true, sim.now);
        assert!(effects.contains(&Effect::Show));
        let id = scene_id(&effects);
        let mut effects = sim.controller.scene_done(id, sim.now);
        effects.extend(sim.wait(210));
        assert_eq!(indicator_on(&effects), Some(true));
        assert!(!sim.menu_is_open());
    }

    #[test]
    fn a_monitor_change_closes_the_menu() {
        let mut sim = Sim::new();
        sim.pull_out();
        sim.click();
        sim.controller
            .set_monitors(vec![monitor(0, 0, 1280, 720)], sim.now);
        assert!(!sim.menu_is_open());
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

    const HOUR: Duration = Duration::from_secs(3600);

    impl Sim {
        fn pause(&mut self) -> Vec<Effect> {
            self.controller.pause(HOUR, self.now)
        }

        /// Lets the renderer finish leaving.
        fn settle(&mut self) {
            self.wait(2000);
        }
    }

    #[test]
    fn show_brings_the_button_out_and_hide_puts_it_away() {
        let mut sim = Sim::new();
        sim.to((900, 500));
        assert!(!sim.controller.is_shown());
        let effects = sim.controller.show(sim.now);
        assert!(effects.contains(&Effect::Show));
        assert!(sim.controller.is_shown());
        assert!(!sim.menu_is_open());
        // Showing a button that is out changes nothing.
        assert!(sim.controller.show(sim.now).is_empty());
        let effects = sim.controller.hide_on_request(sim.now);
        assert!(!sim.controller.is_shown());
        assert!(!effects.is_empty());
        sim.settle();
        assert!(matches!(sim.controller.state, State::Hidden));
        assert_eq!(sim.controller.deadline(), None);
    }

    #[test]
    fn hiding_beats_a_live_state_until_a_new_one_begins() {
        let mut sim = Sim::new();
        sim.controller.set_live("mic", true, sim.now);
        sim.wait(2000);
        sim.controller.hide_on_request(sim.now);
        sim.settle();
        // Being told again about the same state does not bring it back.
        sim.controller.set_live("mic", true, sim.now);
        assert!(!sim.controller.is_shown());
        sim.controller.set_live("timer", true, sim.now);
        assert!(sim.controller.is_shown());
    }

    #[test]
    fn hiding_closes_the_menu_and_the_panel() {
        let mut sim = Sim::new();
        sim.pull_out();
        sim.click();
        assert!(sim.menu_is_open());
        sim.controller.hide_on_request(sim.now);
        assert!(!sim.menu_is_open());
        sim.settle();
        sim.controller.show(sim.now);
        sim.wait(1000);
        sim.controller.set_panel(true, sim.now);
        let effects = sim.controller.hide_on_request(sim.now);
        assert!(effects.contains(&Effect::ClosePanel));
    }

    #[test]
    fn a_pause_ignores_edges_and_the_shortcut_for_an_hour() {
        let mut sim = Sim::new();
        sim.pull_out();
        sim.pause();
        sim.settle();
        assert!(sim.controller.is_paused() && !sim.controller.is_shown());
        sim.to((900, 500));
        sim.to((1, 500));
        assert!(!sim.wait(2000).contains(&Effect::Show));
        assert!(sim.controller.summon(sim.now).is_empty());
        assert!(sim.controller.show(sim.now).is_empty());
        sim.wait(3_590_000);
        assert!(sim.controller.is_paused());
        sim.wait(10_000);
        assert!(!sim.controller.is_paused());
        // Nothing is left to wake up for, and the edges work again.
        assert_eq!(sim.controller.deadline(), None);
        sim.to((900, 500));
        sim.bump();
    }

    #[test]
    fn a_live_state_waits_for_the_pause_to_end() {
        let mut sim = Sim::new();
        sim.controller.set_live("mic", true, sim.now);
        sim.wait(2000);
        sim.pause();
        sim.settle();
        sim.controller.set_live("timer", true, sim.now);
        assert!(!sim.controller.is_shown());
        let effects = sim.controller.resume(sim.now);
        assert!(effects.contains(&Effect::Show));
        // Resuming twice does nothing more.
        assert!(sim.controller.resume(sim.now).is_empty());
    }

    #[test]
    fn a_recording_cannot_be_hidden_or_paused_and_ends_a_pause() {
        let mut sim = Sim::new();
        sim.controller.set_recording(true, sim.now);
        sim.wait(2000);
        assert!(sim.controller.hide_on_request(sim.now).is_empty());
        assert!(sim.pause().is_empty());
        assert!(sim.controller.is_shown() && !sim.controller.is_paused());
        sim.controller.set_recording(false, sim.now);
        sim.settle();
        sim.pause();
        sim.settle();
        // A recording that was already on its way still appears.
        let effects = sim.controller.set_recording(true, sim.now);
        assert!(effects.contains(&Effect::Show));
        assert!(!sim.controller.is_paused());
    }

    #[test]
    fn a_new_delay_counts_from_when_it_is_set() {
        let mut sim = Sim::new();
        sim.pull_out();
        sim.to((900, 500));
        sim.wait(2000);
        let longer = Config {
            absorb_delay_ms: 10_000,
            ..Config::default()
        };
        assert!(sim.controller.reconfigure(longer, sim.now).is_empty());
        sim.wait(9000);
        assert!(sim.controller.is_shown());
        sim.wait(2000);
        assert!(!sim.controller.is_shown());
    }

    fn sized(size: f64) -> Config {
        Config {
            size,
            ..Config::default()
        }
    }

    #[test]
    fn a_resting_button_takes_a_new_size_where_it_is() {
        let mut sim = Sim::new();
        sim.pull_out();
        sim.click();
        let effects = sim.controller.reconfigure(sized(64.0), sim.now);
        assert!(!effects.contains(&Effect::Hide));
        assert!(!sim.menu_is_open());
        // Redrawn, and flush against the edge at its new radius.
        assert!(
            scenes(&effects)
                .iter()
                .any(|s| matches!(s, Scene::Free { .. }))
        );
        assert_eq!(sim.center(), (32, 500));
        assert_eq!(sim.controller.button_size(), 64.0);
    }

    #[test]
    fn a_new_size_does_not_interrupt_a_recording() {
        let mut sim = Sim::new();
        sim.controller.set_recording(true, sim.now);
        sim.wait(2000);
        let effects = sim.controller.reconfigure(sized(40.0), sim.now);
        // Clearing the drawing would restart the clock on the button.
        assert!(!scenes(&effects).contains(&Scene::Clear));
        assert_eq!(indicator_on(&effects), Some(true));
    }

    #[test]
    fn a_new_size_puts_a_bump_away_and_leaves_a_hidden_button_alone() {
        let mut sim = Sim::new();
        sim.bump();
        let effects = sim.controller.reconfigure(sized(64.0), sim.now);
        assert!(effects.contains(&Effect::Hide));
        assert!(sim.controller.reconfigure(sized(48.0), sim.now).is_empty());
    }

    #[test]
    fn a_fullscreen_app_puts_the_button_away_at_once() {
        let mut sim = Sim::new();
        sim.pull_out();
        sim.click();
        let effects = sim.controller.set_fullscreen(true, sim.now);
        assert!(effects.contains(&Effect::Hide));
        assert!(!sim.controller.is_shown() && !sim.menu_is_open());
        // Nothing was keeping it out, so nothing brings it back.
        let effects = sim.controller.set_fullscreen(false, sim.now);
        assert!(!effects.contains(&Effect::Show));
    }

    #[test]
    fn a_live_state_waits_for_the_fullscreen_app_to_leave() {
        let mut sim = Sim::new();
        sim.controller.set_live("mic", true, sim.now);
        sim.wait(2000);
        sim.controller.set_fullscreen(true, sim.now);
        assert!(!sim.controller.is_shown());
        sim.controller.set_live("timer", true, sim.now);
        assert!(!sim.controller.is_shown());
        let effects = sim.controller.set_fullscreen(false, sim.now);
        assert!(effects.contains(&Effect::Show));
    }

    #[test]
    fn the_shortcut_still_works_over_a_fullscreen_app_and_the_button_leaves_again() {
        let mut sim = Sim::new();
        sim.controller.set_live("mic", true, sim.now);
        sim.wait(2000);
        sim.controller.set_fullscreen(true, sim.now);
        sim.to((900, 500));
        let effects = sim.controller.summon(sim.now);
        assert!(effects.contains(&Effect::Show));
        sim.wait(2000);
        assert!(sim.menu_is_open());
        sim.controller.dismiss_menu(true, sim.now);
        // A muted microphone does not keep it over the app.
        sim.wait(6000);
        assert!(!sim.controller.is_shown());
    }

    #[test]
    fn a_recording_goes_on_unseen_behind_a_fullscreen_app() {
        let mut sim = Sim::new();
        sim.controller.set_recording(true, sim.now);
        sim.wait(2000);
        let effects = sim.controller.set_fullscreen(true, sim.now);
        assert!(effects.contains(&Effect::Hide));
        assert!(sim.controller.is_recording() && !sim.controller.is_shown());
        // The shortcut still stops it.
        assert_eq!(sim.controller.summon(sim.now), [Effect::StopRecording]);
        let effects = sim.controller.set_fullscreen(false, sim.now);
        assert!(effects.contains(&Effect::Show));
    }

    #[test]
    fn a_recording_started_over_a_fullscreen_app_stays_out_of_sight() {
        let mut sim = Sim::new();
        sim.controller.set_fullscreen(true, sim.now);
        let effects = sim.controller.set_recording(true, sim.now);
        assert!(!effects.contains(&Effect::Show));
        assert!(!sim.controller.is_shown());
    }

    #[test]
    fn with_the_setting_off_fullscreen_apps_change_nothing() {
        let mut sim = Sim::new();
        let stays = Config {
            hide_in_fullscreen: false,
            ..Config::default()
        };
        sim.controller.reconfigure(stays, sim.now);
        sim.controller.set_live("mic", true, sim.now);
        sim.wait(2000);
        assert!(sim.controller.set_fullscreen(true, sim.now).is_empty());
        assert!(sim.controller.is_shown());
        // Turning the setting on while one is in front takes effect at once.
        let effects = sim.controller.reconfigure(Config::default(), sim.now);
        assert!(effects.contains(&Effect::Hide));
        let effects = sim.controller.reconfigure(stays, sim.now);
        assert!(effects.contains(&Effect::Show));
    }

    #[test]
    fn a_pause_still_wins_after_a_fullscreen_app_leaves() {
        let mut sim = Sim::new();
        sim.controller.set_live("mic", true, sim.now);
        sim.wait(2000);
        sim.controller.set_fullscreen(true, sim.now);
        sim.pause();
        let effects = sim.controller.set_fullscreen(false, sim.now);
        assert!(!effects.contains(&Effect::Show));
    }

    #[test]
    fn a_panel_that_opens_during_a_pause_is_closed() {
        let mut sim = Sim::new();
        sim.pause();
        let effects = sim.controller.set_panel(true, sim.now);
        assert!(effects.contains(&Effect::ClosePanel));
    }
}
