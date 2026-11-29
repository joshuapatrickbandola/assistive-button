//! Connects the [`Controller`] to the real world: feeds it mouse events and time
//! on its own thread, and carries out its effects on the overlay window.

use std::cell::Cell;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, RwLock};
use std::thread;
use std::time::{Duration, Instant};

use tauri::{Emitter, Manager, PhysicalPosition, PhysicalSize, State, WebviewWindow};

use crate::controller::{Config, Controller, Effect, Focus, MenuShape};
use crate::cursor::{self, CursorEvent};
use crate::edge::{self, EdgeModes, Monitor, Point, Rect};
use crate::report::log_error;
use crate::{memory, shape, system};

/// Windows reports one display change as a burst of messages while it settles.
const DISPLAY_SETTLE: Duration = Duration::from_millis(500);

enum Message {
    Configure(Config),
    Cursor(CursorEvent),
    Press,
    SceneDone(u64),
    Hold(String, bool),
    Summon,
    Recording(bool),
    Panel(bool),
    Live(String, bool),
    MenuShapes(Vec<MenuShape>),
    DismissMenu(bool),
    FocusLost,
    Monitors(Vec<Monitor>),
    Show,
    Hide,
    Pause(Duration),
    Resume,
    Fullscreen(bool),
}

/// What others, such as the tray menu, need to know about the button.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct Status {
    pub shown: bool,
    pub paused: bool,
    pub recording: bool,
}

/// What the mouse hook needs to decide whether an event matters.
#[derive(Default)]
struct HookView {
    layout: RwLock<(Vec<Monitor>, EdgeModes)>,
    /// True while the controller needs every movement, not only those at edges.
    watching: AtomicBool,
    /// Where the button is while it is out.
    button: Mutex<Option<Point>>,
    /// Its diameter in logical pixels, once the settings have arrived.
    size: AtomicU32,
}

pub struct Stage {
    sender: Sender<Message>,
    view: Arc<HookView>,
}

impl Stage {
    fn send(&self, message: Message) {
        // Fails only if the controller thread is gone, as the app is quitting.
        let _ = self.sender.send(message);
    }

    /// The button's centre in screen pixels, if it is out.
    pub fn button_center(&self) -> Option<Point> {
        *self.view.button.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The button's diameter in logical pixels.
    pub fn button_size(&self) -> f64 {
        match self.view.size.load(Ordering::Relaxed) {
            0 => Config::default().size,
            size => f64::from(size),
        }
    }

    /// The overlay reported losing the keyboard.
    pub fn focus_lost(&self) {
        self.send(Message::FocusLost);
    }

    /// Pops the button out near the cursor with its menu open, or toggles the
    /// menu of a button that is already out.
    pub fn summon(&self) {
        self.send(Message::Summon);
    }

    /// Brings the button out, without its menu.
    pub fn show(&self) {
        self.send(Message::Show);
    }

    /// Puts the button away, even if something was keeping it out.
    pub fn hide(&self) {
        self.send(Message::Hide);
    }

    /// No button, bump or shortcut for `length`.
    pub fn pause(&self, length: Duration) {
        self.send(Message::Pause(length));
    }

    pub fn resume(&self) {
        self.send(Message::Resume);
    }

    /// A fullscreen app came to the front, or left it.
    pub fn set_fullscreen(&self, fullscreen: bool) {
        self.send(Message::Fullscreen(fullscreen));
    }

    /// Tells the button that a screen recording started or ended.
    pub fn set_recording(&self, active: bool) {
        self.send(Message::Recording(active));
    }

    /// Tells the button that the music panel opened or closed.
    pub fn set_panel(&self, open: bool) {
        self.send(Message::Panel(open));
    }

    /// A lasting state began or ended; the button stays out to show it.
    pub fn set_live(&self, reason: &str, active: bool) {
        self.send(Message::Live(reason.to_owned(), active));
    }

    /// Keeps the button out while `active`, for the given reason.
    pub fn hold(&self, reason: &str, active: bool) {
        self.send(Message::Hold(reason.to_owned(), active));
    }

    /// Re-reads the monitors once a display change has settled.
    pub fn displays_changed(&self, window: &WebviewWindow) {
        let sender = self.sender.clone();
        let window = window.clone();
        thread::spawn(move || {
            thread::sleep(DISPLAY_SETTLE);
            let _ = sender.send(Message::Monitors(monitors(&window)));
        });
    }
}

/// `on_status` is called, on the controller's thread, whenever [`Status`] changes.
pub fn start(window: WebviewWindow, on_status: impl Fn(Status) + Send + 'static) -> Stage {
    let (sender, receiver) = mpsc::channel();
    let view = Arc::new(HookView::default());

    let events = sender.clone();
    let hook_view = view.clone();
    let mut was_at_edge = false;
    cursor::watch(move |event| {
        // While hidden, only movements at (or just leaving) an edge are passed
        // on, so ordinary mouse use does not wake the controller.
        if let CursorEvent::Move(point) = event {
            let at_edge = hook_view
                .layout
                .try_read()
                .is_ok_and(|layout| edge::detect(&layout.0, layout.1, point).is_some());
            let relevant = at_edge || was_at_edge || hook_view.watching.load(Ordering::Relaxed);
            was_at_edge = at_edge;
            if !relevant {
                return;
            }
        }
        let _ = events.send(Message::Cursor(event));
    });

    let published = view.clone();
    thread::spawn(move || run(window, receiver, view, on_status));
    Stage {
        sender,
        view: published,
    }
}

fn monitors(window: &WebviewWindow) -> Vec<Monitor> {
    window
        .available_monitors()
        .unwrap_or_default()
        .iter()
        .map(|monitor| {
            let bounds = Rect {
                x: monitor.position().x,
                y: monitor.position().y,
                width: monitor.size().width as i32,
                height: monitor.size().height as i32,
            };
            let area = monitor.work_area();
            let work_area = Rect {
                x: area.position.x,
                y: area.position.y,
                width: area.size.width as i32,
                height: area.size.height as i32,
            };
            Monitor {
                bounds,
                work_area,
                scale: monitor.scale_factor(),
                taskbar: system::taskbar_edges(bounds, work_area),
            }
        })
        .collect()
}

/// Sleeps until a message arrives or the controller's next deadline. With
/// nothing pending it blocks, using no CPU.
fn run(
    window: WebviewWindow,
    receiver: Receiver<Message>,
    view: Arc<HookView>,
    on_status: impl Fn(Status),
) {
    // Nothing happens until the UI has sent the settings.
    let mut controller: Option<Controller> = None;
    let mut reported = Status::default();
    loop {
        let deadline = controller.as_ref().and_then(Controller::deadline);
        let message = match deadline {
            Some(at) => match receiver.recv_timeout(at.saturating_duration_since(Instant::now())) {
                Ok(message) => Some(message),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return,
            },
            None => match receiver.recv() {
                Ok(message) => Some(message),
                Err(_) => return,
            },
        };
        let now = Instant::now();

        let mut configured = Vec::new();
        if let Some(Message::Configure(config)) = message {
            // The page has loaded, and the button starts out hidden.
            if controller.is_none() {
                let hidden = window.clone();
                let _ = window.run_on_main_thread(move || memory::set_low(&hidden, true));
            }
            let list = monitors(&window);
            if let Ok(mut layout) = view.layout.write() {
                *layout = (list.clone(), config.edges);
            }
            match controller.as_mut() {
                Some(controller) => configured = controller.reconfigure(config, now),
                None => {
                    let mut new = Controller::new(config, list);
                    // One may already be in front as the app starts.
                    if system::fullscreen_app_active() == Some(true) {
                        configured = new.set_fullscreen(true, now);
                    }
                    controller = Some(new);
                }
            }
        }
        let Some(controller) = controller.as_mut() else {
            continue;
        };

        // The hook skips most movements while hidden, so ask where the cursor
        // is before bringing the button out near it.
        let wants_cursor = matches!(
            message,
            Some(Message::Summon | Message::Show | Message::Resume)
        ) || controller.pause_is_over(now);
        let mut before = Vec::new();
        if wants_cursor && let Ok(cursor) = window.cursor_position() {
            before = controller.cursor_moved((cursor.x as i32, cursor.y as i32), now);
        }

        let mut effects = match message {
            None => Vec::new(),
            Some(Message::Configure(_)) => configured,
            Some(Message::Cursor(CursorEvent::Move(point))) => controller.cursor_moved(point, now),
            Some(Message::Cursor(CursorEvent::Down(point))) => controller.button_down(point, now),
            Some(Message::Cursor(CursorEvent::Up(point))) => controller.button_up(point, now),
            Some(Message::Press) => controller.press(now),
            Some(Message::SceneDone(id)) => controller.scene_done(id, now),
            Some(Message::Hold(reason, active)) => controller.set_hold(&reason, active, now),
            Some(Message::Summon) => controller.summon(now),
            Some(Message::Show) => controller.show(now),
            Some(Message::Hide) => controller.hide_on_request(now),
            Some(Message::Pause(length)) => controller.pause(length, now),
            Some(Message::Resume) => controller.resume(now),
            Some(Message::Fullscreen(fullscreen)) => controller.set_fullscreen(fullscreen, now),
            Some(Message::Recording(active)) => controller.set_recording(active, now),
            Some(Message::Panel(open)) => controller.set_panel(open, now),
            Some(Message::Live(reason, active)) => controller.set_live(&reason, active, now),
            Some(Message::MenuShapes(shapes)) => controller.set_menu_shapes(&shapes),
            Some(Message::DismissMenu(restore)) => controller.dismiss_menu(restore, now),
            // Focus also moves between the window and its web view, so check
            // that another app really took over, for example with Alt+Tab.
            Some(Message::FocusLost) => match window.hwnd() {
                Ok(own) if system::foreground_window() != own.0 as isize => {
                    controller.dismiss_menu(false, now)
                }
                _ => Vec::new(),
            },
            Some(Message::Monitors(list)) => {
                if let Ok(mut layout) = view.layout.write() {
                    layout.0 = list.clone();
                }
                controller.set_monitors(list, now)
            }
        };
        before.append(&mut effects);
        let mut effects = before;
        // Also run due timers after messages, so a busy mouse cannot delay them.
        let hides = controller.hides_in_fullscreen();
        effects.extend(controller.tick(Instant::now(), || {
            system::mouse_button_held() || (hides && system::fullscreen_app_active() == Some(true))
        }));
        view.watching
            .store(controller.is_watching(), Ordering::Relaxed);
        *view.button.lock().unwrap_or_else(|e| e.into_inner()) = controller.button_center();
        view.size
            .store(controller.button_size().round() as u32, Ordering::Relaxed);
        apply(&window, effects);
        let status = Status {
            shown: controller.is_shown(),
            paused: controller.is_paused(),
            recording: controller.is_recording(),
        };
        if status != reported {
            reported = status;
            on_status(status);
        }
    }
}

fn apply(window: &WebviewWindow, effects: Vec<Effect>) {
    if effects.is_empty() {
        return;
    }
    let target = window.clone();
    // One closure per batch, run in order on the window's thread.
    let queued = window.run_on_main_thread(move || {
        for effect in effects {
            if let Err(error) = perform(&target, effect) {
                log_error!("could not update the overlay: {error}");
            }
        }
    });
    if let Err(error) = queued {
        log_error!("could not reach the overlay: {error}");
    }
}

fn perform(window: &WebviewWindow, effect: Effect) -> tauri::Result<()> {
    match effect {
        Effect::Frame { origin, side } => {
            let size = PhysicalSize::new(side as u32, side as u32);
            window.set_position(PhysicalPosition::new(origin.0, origin.1))?;
            // Checked after moving: changing monitor can change the size.
            if window.inner_size()? != size {
                window.set_size(size)?;
            }
            Ok(())
        }
        Effect::Interaction(interaction) => shape::apply(window, interaction),
        Effect::Focus(focus) => apply_focus(window, focus),
        Effect::ClosePanel => {
            crate::panel::close(window.app_handle(), true);
            Ok(())
        }
        Effect::StopRecording => {
            crate::capture::stop_recording(window.app_handle());
            Ok(())
        }
        Effect::Scene(scene) => window.emit("scene", scene),
        Effect::Show => {
            // Before showing, so that drawing is never held back.
            memory::set_low(window, false);
            window.show()
        }
        Effect::Hide => {
            window.hide()?;
            memory::set_low(window, true);
            Ok(())
        }
    }
}

thread_local! {
    /// The window that had the keyboard before the menu took it. Only used on the
    /// window's thread, where every effect runs.
    static PREVIOUS_FOCUS: Cell<isize> = const { Cell::new(0) };
}

/// The overlay never takes the keyboard, except while its menu is open.
fn apply_focus(window: &WebviewWindow, focus: Focus) -> tauri::Result<()> {
    match focus {
        Focus::Take => {
            let own = window.hwnd()?.0 as isize;
            let previous = system::foreground_window();
            if previous != own {
                PREVIOUS_FOCUS.set(previous);
            }
            window.set_focusable(true)?;
            window.set_focus()
        }
        Focus::Release { restore } => {
            // While we still hold the foreground, we may hand it on.
            if restore {
                system::activate_window(PREVIOUS_FOCUS.get());
            }
            window.set_focusable(false)
        }
    }
}

#[tauri::command]
pub fn stage_menu_shapes(stage: State<'_, Stage>, shapes: Vec<MenuShape>) {
    stage.send(Message::MenuShapes(shapes));
}

/// Closes the menu, for Escape or a chosen action.
#[tauri::command]
pub fn stage_menu_close(stage: State<'_, Stage>, restore: bool) {
    stage.send(Message::DismissMenu(restore));
}

/// Applies the settings from the UI. Called at startup and when they change.
#[tauri::command]
pub fn stage_init(stage: State<'_, Stage>, config: Config) {
    stage.send(Message::Configure(config));
}

/// The overlay was pressed on the bump or the button.
#[tauri::command]
pub fn stage_press(stage: State<'_, Stage>) {
    stage.send(Message::Press);
}

#[tauri::command]
pub fn stage_done(stage: State<'_, Stage>, id: u64) {
    stage.send(Message::SceneDone(id));
}

/// Keeps the button out while `active`: an open menu, a recording and so on.
#[tauri::command]
pub fn stage_hold(stage: State<'_, Stage>, reason: String, active: bool) {
    stage.send(Message::Hold(reason, active));
}
