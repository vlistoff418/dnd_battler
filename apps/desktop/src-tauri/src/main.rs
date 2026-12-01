#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use encounter_forge_desktop::{combat_ipc, s0_ipc};
use tauri::{Manager, WebviewWindowBuilder, webview::NewWindowResponse};

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let app_data_dir = app.path().app_data_dir().map_err(|_| {
                std::io::Error::other("The application data directory is unavailable.")
            })?;

            app.manage(s0_ipc::S0State::new(app_data_dir.clone()));
            app.manage(combat_ipc::CombatState::new(app_data_dir));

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
        .invoke_handler(tauri::generate_handler![
            s0_ipc::s0_commit,
            s0_ipc::s0_load,
            combat_ipc::combat_definitions,
            combat_ipc::combat_demo_map,
            combat_ipc::combat_demo_participant,
            combat_ipc::combat_create_encounter,
            combat_ipc::combat_list_encounters,
            combat_ipc::combat_snapshot,
            combat_ipc::combat_events,
            combat_ipc::combat_legal_actions,
            combat_ipc::combat_reachable_cells,
            combat_ipc::combat_preview_move,
            combat_ipc::combat_estimate_cover,
            combat_ipc::combat_valid_targets,
            combat_ipc::combat_preview_attack,
            combat_ipc::combat_submit,
        ])
        .run(tauri::generate_context!())
        .expect("failed to run the Encounter Forge desktop shell");
}
