mod button;
mod config;
mod geometry;
mod hook;
mod shape;

use tauri::{Manager, WindowEvent};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(button::Button::default())
        .invoke_handler(tauri::generate_handler![
            button::button_init,
            button::drag_start,
            button::drag_move,
            button::drag_end,
            button::set_tucked,
        ])
        .setup(|app| {
            let window = app
                .get_webview_window("main")
                .ok_or("main window is missing")?;
            let docked = window.clone();
            hook::install(&window, move || button::on_display_changed(&docked))?;
            if let Some(placement) = config::load_placement(app.handle()) {
                app.state::<button::Button>().restore(placement);
            }
            // The size changes with the settings and the monitor's DPI, so the
            // clip has to follow every resize.
            let target = window.clone();
            window.on_window_event(move |event| {
                if matches!(event, WindowEvent::Resized(_)) {
                    let _ = button::refresh_shape(&target);
                }
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
