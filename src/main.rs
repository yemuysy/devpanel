#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod project_commands;
#[cfg(target_os = "macos")]
mod settings_menu;
mod versions;

use devpanel::probe::Lane;
use std::sync::LazyLock;

static TASKS: LazyLock<[Lane; 6]> = LazyLock::new(Default::default);
fn lane(name: &str) -> &'static Lane {
    &TASKS[match name {
        "inventory" => 0,
        "distributions" => 1,
        "summary" => 2,
        "detail" => 3,
        "cloud" => 4,
        _ => 5,
    }]
}

#[tauri::command]
fn cancel_read(name: String, ticket: u64) {
    lane(&name).cancel(ticket);
}

use devpanel::{Distro, Snapshot};
#[tauri::command]
async fn inventory(kind: String, name: String, ticket: u64) -> Result<Snapshot, &'static str> {
    tauri::async_runtime::spawn_blocking(move || {
        devpanel::inventory(&lane("inventory").begin(ticket), &kind, &name)
    })
    .await
    .map_err(|_| "unavailable")?
}
#[tauri::command]
async fn distributions(ticket: u64) -> Result<Vec<Distro>, &'static str> {
    tauri::async_runtime::spawn_blocking(move || {
        devpanel::distributions(&lane("distributions").begin(ticket))
    })
    .await
    .map_err(|_| "unavailable")?
}
#[tauri::command]
async fn terminal(name: String) -> Result<(), &'static str> {
    tauri::async_runtime::spawn_blocking(move || devpanel::open_terminal(&name))
        .await
        .map_err(|_| "unavailable")?
}
#[tauri::command]
async fn operate(
    kind: String,
    name: String,
    section: String,
    item: String,
    action: String,
) -> Result<(), &'static str> {
    tauri::async_runtime::spawn_blocking(move || {
        devpanel::operate(&kind, &name, &section, &item, &action)
    })
    .await
    .map_err(|_| "unavailable")?
}
fn main() {
    tauri::Builder::default()
        .setup(|_app| {
            #[cfg(target_os = "macos")]
            settings_menu::install(_app)?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main" && matches!(event, tauri::WindowEvent::Destroyed) {
                for lane in TASKS.iter() {
                    lane.cancel(u64::MAX);
                }
                devpanel::probe::drain();
                #[cfg(target_os = "macos")]
                {
                    use tauri::Manager;
                    if let Some(pref) = window.get_webview_window("settings") {
                        let _ = pref.destroy();
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            #[cfg(target_os = "macos")]
            settings_menu::settings_language,
            #[cfg(target_os = "macos")]
            settings_menu::dismiss_settings,
            cancel_read,
            versions::release_info,
            versions::release_task,
            project_commands::project_action,
            operate,
            inventory,
            distributions,
            terminal
        ])
        .run(tauri::generate_context!())
        .expect("DevPanel failed to start / DevPanel 无法启动");
}
