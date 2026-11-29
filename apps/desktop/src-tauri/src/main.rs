#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod s0_ipc;

use tauri::{Manager, WebviewWindowBuilder, webview::NewWindowResponse};

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let app_data_dir = app.path().app_data_dir().map_err(|_| {
                std::io::Error::other("The application data directory is unavailable.")
            })?;

            app.manage(s0_ipc::S0State::new(app_data_dir));

            let window_config = app
                .config()
                .app
                .windows
                .iter()
                .find(|window| window.label == "main")
                .ok_or_else(|| std::io::Error::other("Main window configuration is missing."))?;

            WebviewWindowBuilder::from_config(app, window_config)?
                .on_navigation(|url| {
                    let origin = url.origin().ascii_serialization();

                    if cfg!(dev) {
                        origin == "http://localhost:1420"
                    } else {
                        origin == "http://tauri.localhost"
                    }
                })
                .on_new_window(|_, _| NewWindowResponse::Deny)
                .build()?;

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![s0_ipc::s0_commit, s0_ipc::s0_load])
        .run(tauri::generate_context!())
        .expect("failed to run the Encounter Forge desktop shell");
}
