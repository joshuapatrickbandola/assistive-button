mod autostart;
mod brightness;
mod capture;
mod clipboard;
mod controller;
mod cursor;
mod edge;
#[cfg(windows)]
mod frame;
mod fullscreen;
mod hook;
mod launch;
mod live;
mod media;
mod memory;
mod mic;
mod note;
mod panel;
mod picker;
mod popup;
mod power;
mod preferences;
mod report;
mod shape;
mod shortcut;
mod stage;
mod store;
mod system;
mod timer;
mod tray;

use tauri::{Manager, WindowEvent};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    report::watch_for_crashes();
    tauri::Builder::default()
        // First, so that a second copy leaves before it sets anything up.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            // Opening the app again means wanting to see it.
            if let Some(stage) = app.try_state::<stage::Stage>() {
                stage.resume();
                stage.show();
            }
        }))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            stage::stage_init,
            stage::stage_press,
            stage::stage_done,
            stage::stage_hold,
            preferences::appearance_set,
            shortcut::set_shortcut,
            shortcut::shortcut_current,
            stage::stage_menu_shapes,
            stage::stage_menu_close,
            power::keep_awake_get,
            power::keep_awake_set,
            power::lock_screen,
            power::show_desktop,
            power::dark_mode_get,
            power::dark_mode_set,
            launch::launch_folder,
            launch::launch_open,
            brightness::brightness_get,
            brightness::brightness_set,
            live::live_status,
            mic::mic_available,
            mic::mic_muted_get,
            mic::mic_set_muted,
            timer::timer_active,
            timer::timer_toggle,
            note::note_load,
            note::note_update,
            clipboard::clipboard_set_enabled,
            clipboard::clipboard_enabled,
            clipboard::clipboard_items,
            clipboard::clipboard_thumbnail,
            clipboard::clipboard_copy,
            clipboard::clipboard_clear,
            store::settings_load,
            store::settings_save,
            store::settings_report,
            picker::pick_path,
            autostart::autostart_status,
            autostart::autostart_apply,
            report::report_last_crash,
            report::report_problem,
            report::log_problem,
            panel::panel_open,
            panel::panel_close,
            media::media_watch_ring,
            media::media_state,
            media::media_art,
            media::media_command,
            media::media_set_volume,
            media::media_set_muted,
            capture::capture_screenshot,
            capture::record_start,
            capture::selector_image,
            capture::selector_purpose,
            capture::capture_tool,
            capture::ocr_available,
            capture::ocr_languages,
            capture::selector_done,
            popup::popup_ready,
            capture::toast_content,
            capture::toast_action,
            capture::toast_close,
        ])
        .manage(capture::Captures::default())
        .manage(media::Media::default())
        .manage(panel::Panel::default())
        .manage(live::Live::default())
        .manage(mic::Mic::default())
        .manage(timer::Timer::default())
        .manage(note::Note::default())
        .manage(clipboard::Clipboard::default())
        .manage(store::Store::default())
        .manage(shortcut::Current::default())
        .setup(|app| {
            report::init(app.handle());
            // Created hidden at startup, then reused for every appearance.
            let window = app
                .get_webview_window("main")
                .ok_or("main window is missing")?;
            // Before the stage, which reports to it.
            tray::create(app.handle())?;
            let handle = app.handle().clone();
            app.manage(stage::start(window.clone(), move |status| {
                tray::update(&handle, status);
            }));
            let handle = app.handle().clone();
            let overlay = window.clone();
            let copies = clipboard::start(app.handle().clone());
            let screens = fullscreen::start(app.handle().clone(), &window);
            hook::install(&window, move |event| match event {
                hook::Event::Display => {
                    handle.state::<stage::Stage>().displays_changed(&overlay);
                }
                // The worker only ends with the app.
                hook::Event::Clipboard => {
                    let _ = copies.send(());
                }
                hook::Event::Fullscreen => {
                    let _ = screens.send(());
                }
            })?;
            let handle = app.handle().clone();
            window.on_window_event(move |event| {
                if matches!(event, WindowEvent::Focused(false)) {
                    handle.state::<stage::Stage>().focus_lost();
                }
            });
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                fullscreen::stop(app);
            }
        });
}
