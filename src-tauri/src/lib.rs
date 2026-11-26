mod config;
mod geometry;
mod hook;
mod shape;

use tauri::{LogicalSize, Manager, WindowEvent};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let window = app
                .get_webview_window("main")
                .ok_or("main window is missing")?;
            hook::install(&window)?;
            window.set_size(LogicalSize::new(48.0, 48.0))?;
            shape::apply_circle(&window)?;
            // The size changes with the monitor's DPI, so the clip has to follow.
            let target = window.clone();
            window.on_window_event(move |event| {
                if matches!(event, WindowEvent::Resized(_)) {
                    let _ = shape::apply_circle(&target);
                }
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
